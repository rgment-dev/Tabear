use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::catalogue::Listed;
use super::links::Links;
use super::program::Program;
use super::reach::{Click, LinkKind, Reach, fits};
use crate::store::{guarded, save_atomically};
use crate::{ConfigError, Store, StoreError};

/// What the person chose, in the folder of the other settings.
pub const FILE: &str = "intercept.json";
/// A file that could not be read whole, kept as it was before the first change over it.
pub const UNREAD: &str = "intercept.unread.json";
pub(super) const SCHEMA: u32 = 1;
const BYTES_AT_MOST: u64 = 1024 * 1024;

/// What the person turned on. The catalogue never writes here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    pub schema_version: u32,
    #[serde(default)]
    pub on: bool,
    /// Each listed app that is on, by its id, with the reach the person said yes to.
    #[serde(default, deserialize_with = "each_accepted")]
    pub apps: BTreeMap<String, Reach>,
    #[serde(default, deserialize_with = "each_custom")]
    pub customs: Vec<Custom>,
}

impl Default for Chosen {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA,
            on: false,
            apps: BTreeMap::new(),
            customs: Vec::new(),
        }
    }
}

/// An app the person added, which the catalogue does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Custom {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub on: bool,
    pub program: Program,
    /// Read off the app's own window when it was added; without one it is not watched.
    #[serde(default)]
    pub ui_origins: Vec<String>,
    #[serde(default)]
    pub links: Links,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Off,
    On,
    /// On, but a newer catalogue asks for more than was accepted: it waits for another yes.
    Paused,
}

impl Chosen {
    /// The main switch aside, how one listed app stands.
    #[must_use]
    pub fn standing(&self, listed: &Listed) -> Standing {
        match self.apps.get(&listed.id) {
            None => Standing::Off,
            Some(accepted) if listed.reach.within(accepted) => Standing::On,
            Some(_) => Standing::Paused,
        }
    }

    fn read(raw: &[u8]) -> Option<Self> {
        let raw = std::str::from_utf8(raw).ok()?;
        serde_json::from_str::<Self>(crate::unmarked(raw))
            .ok()
            .filter(|chosen| chosen.schema_version <= SCHEMA)
    }

    /// Whether a file is read with nothing left out, so that saving over it loses nothing.
    fn is_whole(&self, raw: &[u8]) -> bool {
        let raw = raw.strip_prefix("\u{feff}".as_bytes()).unwrap_or(raw);
        serde_json::from_slice::<serde_json::Value>(raw).is_ok_and(|said| {
            let apps = said["apps"].as_object().map_or(0, serde_json::Map::len);
            let customs = said["customs"].as_array().map_or(0, Vec::len);
            apps == self.apps.len() && customs == self.customs.len()
        })
    }
}

impl Custom {
    /// Nothing when a file edited by hand left it unusable.
    pub(super) fn reach(&self) -> Option<Reach> {
        let reach = Reach {
            program: self.program.clone(),
            click: Click {
                link: LinkKind::AccessibleLinkValue,
                ui_origins: self.ui_origins.clone(),
                stays_in_app: Vec::new(),
            },
        };
        (fits(&self.id) && fits(&self.name) && reach.flaw().is_none()).then_some(reach)
    }
}

/// One entry edited by hand and left unreadable costs that entry, not the others.
fn each_accepted<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, Reach>, D::Error> {
    let raw = BTreeMap::<String, serde_json::Value>::deserialize(from)?;
    Ok(raw
        .into_iter()
        .filter_map(|(id, reach)| Some((id, serde_json::from_value(reach).ok()?)))
        .collect())
}

fn each_custom<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Custom>, D::Error> {
    let raw = Vec::<serde_json::Value>::deserialize(from)?;
    Ok(raw
        .into_iter()
        .filter_map(|custom| serde_json::from_value(custom).ok())
        .collect())
}

impl Store {
    /// A file that is missing, broken or from a later version reads as everything off: a click
    /// left alone is the safe answer.
    #[must_use]
    pub fn intercepted(&self) -> Chosen {
        crate::gecko::read_capped(&self.dir().join(FILE), BYTES_AT_MOST)
            .and_then(|raw| Chosen::read(&raw))
            .unwrap_or_default()
    }

    /// Reads, edits and saves under one guard; answers whether anything was written.
    pub fn edit_intercepted(
        &self,
        edit: impl FnOnce(&mut Chosen) -> bool,
    ) -> Result<bool, StoreError> {
        let path = self.dir().join(FILE);
        guarded(&path, || {
            let raw = match std::fs::read(&path) {
                Ok(raw) => Some(raw),
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
                Err(source) => {
                    return Err(StoreError::Read {
                        path: path.clone(),
                        source,
                    });
                }
            };
            // From these same bytes: a second read that failed would save the defaults over them.
            let read = raw
                .as_deref()
                .filter(|raw| raw.len() as u64 <= BYTES_AT_MOST)
                .and_then(Chosen::read);
            let whole = match (&raw, &read) {
                (None, _) => true,
                (Some(raw), Some(read)) => read.is_whole(raw),
                (Some(_), None) => false,
            };
            let mut chosen = read.unwrap_or_default();
            if !edit(&mut chosen) {
                return Ok(false);
            }
            let body =
                serde_json::to_string_pretty(&chosen).map_err(|source| StoreError::Content {
                    path: path.clone(),
                    source: ConfigError::Malformed(source),
                })?;
            if !whole {
                let _ = std::fs::copy(&path, self.dir().join(UNREAD));
            }
            save_atomically(&path, &body).map(|()| true)
        })
    }

    /// Back to everything off, with no copy left of what was chosen.
    pub fn forget_intercepted(&self) -> Result<(), StoreError> {
        let path = self.dir().join(FILE);
        guarded(&path, || {
            for path in [&path, &self.dir().join(UNREAD)] {
                match std::fs::remove_file(path) {
                    Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                        return Err(StoreError::Write {
                            path: path.clone(),
                            source,
                        });
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}

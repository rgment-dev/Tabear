use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::catalogue::Listed;
use super::program::Program;
use super::reach::{Click, LinkKind, Reach, fits};
use crate::Store;

pub const FILE: &str = "intercept.json";
const SCHEMA: u32 = 1;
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

    fn read(raw: &str) -> Option<Self> {
        serde_json::from_str::<Self>(crate::unmarked(raw))
            .ok()
            .filter(|chosen| chosen.schema_version <= SCHEMA)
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
            .and_then(|bytes| Chosen::read(&String::from_utf8(bytes).ok()?))
            .unwrap_or_default()
    }
}

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

use super::program::{LinuxApp, MacApp, Os, Program, WindowsApp};
use super::reach::{Click, Reach, fits};

pub(super) const SHIPPED: &str = include_str!("catalogue.json");
const SCHEMA: u32 = 1;
const BYTES_AT_MOST: usize = 64 * 1024;
const APPS_AT_MOST: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum CatalogueError {
    #[error("the catalogue is larger than it may be")]
    TooBig,
    #[error("the catalogue cannot be read: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("the catalogue has the shape of another version ({0})")]
    OtherSchema(u32),
    #[error("{id}: {why}")]
    Refused { id: String, why: &'static str },
}

/// An app TaBear was tried with. Listed is not turned on: only the person does that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub reach: Reach,
}

/// The apps listed for one system; the others are checked all the same, and left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalogue {
    apps: Vec<Listed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    schema: u32,
    interceptors: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    name: String,
    r#match: Systems,
    click: Click,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Systems {
    windows: Option<WindowsApp>,
    macos: Option<MacApp>,
    linux: Option<LinuxApp>,
}

impl Systems {
    fn programs(self) -> Vec<Program> {
        [
            self.windows.map(Program::Windows),
            self.macos.map(Program::Macos),
            self.linux.map(Program::Linux),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Catalogue {
    pub fn read(raw: &str, os: Os) -> Result<Self, CatalogueError> {
        if raw.len() > BYTES_AT_MOST {
            return Err(CatalogueError::TooBig);
        }
        let written: Written = serde_json::from_str(raw)?;
        if written.schema != SCHEMA {
            return Err(CatalogueError::OtherSchema(written.schema));
        }
        if written.interceptors.len() > APPS_AT_MOST {
            return Err(CatalogueError::TooBig);
        }
        let mut ids = BTreeSet::new();
        let mut apps = Vec::new();
        for entry in written.interceptors {
            let Entry {
                id,
                name,
                r#match,
                click,
            } = entry;
            let refused = |why| CatalogueError::Refused {
                id: id.clone(),
                why,
            };
            if let Some(why) = name_flaw(&id, &name) {
                return Err(refused(why));
            }
            if !ids.insert(id.clone()) {
                return Err(refused("the id is there twice"));
            }
            let programs = r#match.programs();
            if programs.is_empty() {
                return Err(refused("match names no system"));
            }
            for program in programs {
                let reach = Reach {
                    program,
                    click: click.clone(),
                };
                if let Some(why) = reach.flaw() {
                    return Err(refused(why));
                }
                if super::barred::by_name(&reach.program) {
                    return Err(refused("this app is never looked at"));
                }
                if reach.program.os() == os {
                    apps.push(Listed {
                        id: id.clone(),
                        name: name.clone(),
                        reach,
                    });
                }
            }
        }
        Ok(Self { apps })
    }

    #[must_use]
    pub fn apps(&self) -> &[Listed] {
        &self.apps
    }

    #[must_use]
    pub fn named(&self, id: &str) -> Option<&Listed> {
        self.apps.iter().find(|app| app.id == id)
    }
}

fn name_flaw(id: &str, name: &str) -> Option<&'static str> {
    let plain = fits(id)
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !plain {
        return Some("the id is not lowercase letters, digits and dashes");
    }
    (!fits(name)).then_some("the name is empty or too long")
}

/// What this version ships for the system it runs on. A test reads it, so an unreadable one never
/// leaves the build; were it to, no listed app would be watched.
#[must_use]
pub fn bundled() -> &'static Catalogue {
    static BUNDLED: OnceLock<Catalogue> = OnceLock::new();
    BUNDLED.get_or_init(|| {
        Os::here()
            .and_then(|os| Catalogue::read(SHIPPED, os).ok())
            .unwrap_or_default()
    })
}

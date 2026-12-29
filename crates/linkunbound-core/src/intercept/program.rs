use serde::{Deserialize, Serialize};

use super::reach::fits;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

/// How each system tells one app from another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    Windows(WindowsApp),
    Macos(MacApp),
    Linux(LinuxApp),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsApp {
    pub exe: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_class: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacApp {
    pub bundle_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinuxApp {
    /// The name of its desktop file without the ending; `org.telegram.desktop` is a whole one.
    pub desktop_entry: String,
}

/// The window under the pointer, as each system can name whose it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Running<'a> {
    Windows {
        /// The full path of the program, or its file name.
        program: &'a str,
        package_family: Option<&'a str>,
        window_class: &'a str,
    },
    Macos {
        bundle_id: &'a str,
    },
    Linux {
        desktop_entry: &'a str,
    },
}

impl Os {
    /// Nothing on a system TaBear does not know how to watch.
    #[must_use]
    pub fn here() -> Option<Self> {
        Self::named(std::env::consts::OS)
    }

    fn named(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::Macos),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }
}

impl Program {
    /// The app someone picked, by a program's path or name, a bundle id or a desktop entry.
    #[must_use]
    pub fn named(said: &str, os: Os) -> Option<Self> {
        let said = said.trim();
        let program = match os {
            Os::Windows => Self::Windows(WindowsApp {
                exe: format!("{}.exe", key_of(said)),
                package_family: None,
                window_class: None,
            }),
            Os::Macos => Self::Macos(MacApp {
                bundle_id: said.to_owned(),
            }),
            Os::Linux => Self::Linux(LinuxApp {
                desktop_entry: said.to_owned(),
            }),
        };
        program.flaw().is_none().then_some(program)
    }

    #[must_use]
    pub fn os(&self) -> Os {
        match self {
            Self::Windows(_) => Os::Windows,
            Self::Macos(_) => Os::Macos,
            Self::Linux(_) => Os::Linux,
        }
    }

    /// What a rule for «everything from this app» saves, as `Origin::key`: `claude` for
    /// `C:\…\Claude.exe`, the bundle id on a Mac, the desktop entry on Linux.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Windows(app) => key_of(&app.exe),
            Self::Macos(app) => app.bundle_id.clone(),
            Self::Linux(app) => app.desktop_entry.clone(),
        }
    }

    pub(super) fn is(&self, running: &Running) -> bool {
        match (self, running) {
            (
                Self::Windows(app),
                Running::Windows {
                    program,
                    package_family,
                    window_class,
                },
            ) => {
                key_of(&app.exe) == key_of(program)
                    && asks(app.package_family.as_deref(), *package_family)
                    && asks(app.window_class.as_deref(), Some(window_class))
            }
            (Self::Macos(app), Running::Macos { bundle_id }) => {
                app.bundle_id.eq_ignore_ascii_case(bundle_id)
            }
            (Self::Linux(app), Running::Linux { desktop_entry }) => {
                app.desktop_entry == *desktop_entry
            }
            _ => false,
        }
    }

    /// Whether everything this stands for, `wider` stands for too.
    pub(super) fn within(&self, wider: &Self) -> bool {
        match (self, wider) {
            (Self::Windows(app), Self::Windows(wider)) => {
                key_of(&app.exe) == key_of(&wider.exe)
                    && asks(
                        wider.package_family.as_deref(),
                        app.package_family.as_deref(),
                    )
                    && asks(wider.window_class.as_deref(), app.window_class.as_deref())
            }
            _ => self == wider,
        }
    }

    pub(super) fn flaw(&self) -> Option<&'static str> {
        match self {
            Self::Windows(app) => app.flaw(),
            Self::Macos(app) => {
                let named = app.bundle_id.contains('.') && plain(&app.bundle_id, &['.', '-']);
                (!named).then_some("bundle_id is not a bundle id")
            }
            Self::Linux(app) => {
                let named = plain(&app.desktop_entry, &['.', '-', '_']);
                (!named).then_some("desktop_entry is not the name of a desktop entry")
            }
        }
    }
}

impl WindowsApp {
    fn flaw(&self) -> Option<&'static str> {
        let named = fits(&self.exe)
            && !key_of(&self.exe).is_empty()
            && self.exe.to_ascii_lowercase().ends_with(".exe")
            && !self
                .exe
                .contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']);
        if !named {
            return Some("exe is not the name of a program");
        }
        let family = self.package_family.as_deref().is_none_or(|family| {
            family
                .split_once('_')
                .is_some_and(|(name, publisher)| plain(name, &['.', '-']) && plain(publisher, &[]))
        });
        if !family {
            return Some("package_family is not a package family");
        }
        let class = self.window_class.as_deref().is_none_or(fits);
        (!class).then_some("window_class is empty or too long")
    }
}

fn asks(want: Option<&str>, got: Option<&str>) -> bool {
    want.is_none_or(|want| got.is_some_and(|got| got.eq_ignore_ascii_case(want)))
}

fn plain(text: &str, besides: &[char]) -> bool {
    fits(text)
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || besides.contains(&c))
}

pub(super) fn key_of(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
    let name = name.trim().to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

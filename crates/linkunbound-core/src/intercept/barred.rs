use crate::Browser;

use super::program::{Program, key_of};

/// Never looked at, whatever a file says: browsers, what keeps passwords, and what shows
/// another computer. The key of a Windows program, or a word of a bundle id or desktop entry.
const NEVER: &[&str] = &[
    "arc",
    "brave",
    "browser",
    "chrome",
    "chromium",
    "comet",
    "dia",
    "duckduckgo",
    "firefox",
    "floorp",
    "iexplore",
    "librewolf",
    "msedge",
    "msedgewebview2",
    "opera",
    "palemoon",
    "thorium",
    "vivaldi",
    "waterfox",
    "zen",
    "1password",
    "bitwarden",
    "dashlane",
    "enpass",
    "keepass",
    "keepassxc",
    "keeperpasswordmanager",
    "lastpass",
    "nordpass",
    "protonpass",
    "anydesk",
    "msrdc",
    "msrdcw",
    "mstsc",
    "nxplayer",
    "parsecd",
    "rustdesk",
    "teamviewer",
    "tvnviewer",
    "virtualboxvm",
    "vmconnect",
    "vmware",
    "vmware-view",
    "vncviewer",
    "wfica32",
];

const OURS: [&str; 2] = ["linkunbound", "tabear"];

/// Names no Windows program carries.
const NEVER_ELSEWHERE: &[&str] = &[
    "callpod",
    "citrix",
    "connections",
    "edge",
    "edgemac",
    "epiphany",
    "firefoxdeveloperedition",
    "keepassium",
    "keepersecurity",
    "keychainaccess",
    "macpass",
    "nightly",
    "onepassword",
    "onepassword7",
    "operagx",
    "p5sys",
    "parallels",
    "parsec",
    "pass",
    "passwordmanager",
    "passwords",
    "rdc",
    "remmina",
    "remotedesktop",
    "safari",
    "safaritechnologypreview",
    "screensharing",
    "strongbox",
    "torbrowser",
];

pub(super) fn by_name(program: &Program) -> bool {
    let key = program.key().to_lowercase();
    if let Program::Windows(_) = program {
        return key.starts_with("linkunbound") || NEVER.contains(&key.as_str());
    }
    words(&key).any(|word| {
        OURS.contains(&word) || NEVER.contains(&word) || NEVER_ELSEWHERE.contains(&word)
    })
}

/// The list above and every browser this machine is known to have, hand-added ones included.
#[must_use]
pub fn barred(program: &Program, browsers: &[Browser]) -> bool {
    by_name(program) || browsers.iter().any(|browser| is_browser(program, browser))
}

/// Off Windows a browser is known by its path and an app by its id, so they meet in a word.
fn is_browser(program: &Program, browser: &Browser) -> bool {
    let key = program.key().to_lowercase();
    let file = key_of(&browser.exe);
    if let Program::Windows(_) = program {
        return key == file;
    }
    let file = file.strip_suffix(".app").unwrap_or(&file);
    key == file || crate::id_for(&key) == browser.id || words(&key).any(|word| word == file)
}

fn words(key: &str) -> impl Iterator<Item = &str> {
    key.split(['.', '-', '_'])
}

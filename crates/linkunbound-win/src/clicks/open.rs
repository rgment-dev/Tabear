//! The apps open now and where each serves its interface from, read when the person adds one.

use std::collections::BTreeMap;
use std::time::Duration;

use linkunbound_core::intercept::{Os, Program};

use super::hook::{OutOfTheWay, app_windows, is_out_of_sight, origin_in};
use crate::app_at;

/// A cold app takes a second or two to have its page ready.
const FOUND_WITHIN: Duration = Duration::from_secs(5);

/// By the name a person knows it by. Never what its windows say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApp {
    pub name: String,
    pub program: String,
}

/// Why nothing could be read off the windows of an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// Or minimised, or behind the windows of others, where it shows no page either.
    Closed,
    /// It runs with more rights than TaBear, which may not look inside.
    Elevated,
    /// Its window is there, and shows no page of its own with an address.
    NoPage,
}

fn key_of(program: &str) -> Option<String> {
    Program::named(program, Os::Windows).map(|program| program.key())
}

/// Each app once, by name.
#[must_use]
pub fn open_apps() -> Vec<OpenApp> {
    let programs: BTreeMap<String, String> = app_windows()
        .into_iter()
        .filter_map(|one| Some((key_of(&one.program)?, one.program)))
        .collect();
    let mut apps: Vec<OpenApp> = programs
        .into_values()
        .filter_map(|program| {
            Some(OpenApp {
                name: app_at(&program)?.label,
                program,
            })
        })
        .collect();
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps
}

/// Where the main page of its window is served from: never the whole address. By its key, its
/// file name or its path. It may take five seconds, so never on the main thread.
pub fn pages_of(program: &str) -> Result<Vec<String>, Unread> {
    let wanted = key_of(program).ok_or(Unread::Closed)?;
    let (above, ours): (Vec<_>, Vec<_>) = app_windows()
        .into_iter()
        .filter(|one| !one.is_minimised && key_of(&one.program).as_ref() == Some(&wanted))
        .partition(|one| one.is_above);
    // Only the largest: a smaller one may show a site the person opened, which is not the app.
    let Some(window) = ours.into_iter().max_by_key(|one| one.size) else {
        return Err(if above.is_empty() {
            Unread::Closed
        } else {
            Unread::Elevated
        });
    };
    let _held = OutOfTheWay::ours();
    std::thread::scope(|scope| {
        scope
            .spawn(|| origin_in(&window, FOUND_WITHIN))
            .join()
            .ok()
            .flatten()
    })
    .map(|origin| vec![origin])
    .ok_or_else(|| {
        if is_out_of_sight(&window) {
            Unread::Closed
        } else {
            Unread::NoPage
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{Unread, open_apps, pages_of};

    #[test]
    fn an_app_nobody_has_open_and_what_names_none_are_closed() {
        for nobody in [
            "tabear-nobody",
            "tabear-nobody.exe",
            r"C:\nobody\tabear-nobody.exe",
            "",
        ] {
            assert_eq!(pages_of(nobody), Err(Unread::Closed), "{nobody:?}");
        }
    }

    #[test]
    fn an_open_app_is_listed_once_by_its_path_and_none_is_tabear() {
        let mut keys: Vec<_> = open_apps()
            .iter()
            .map(|app| super::key_of(&app.program))
            .collect();
        let all = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all);
        assert!(
            keys.iter()
                .flatten()
                .all(|key| !key.starts_with("linkunbound"))
        );
    }
}

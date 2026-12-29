//! The apps open now and where each serves its interface from, read when the person adds one.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use linkunbound_core::intercept::{Running, Watched};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};

use super::eyes::{largest_window, origin_in};
use super::tap::may_look;

/// A cold app takes a second or two to have its page ready, which it only builds once asked.
const FOUND_WITHIN: Duration = Duration::from_secs(5);
/// A busy app may not answer the first time, which looks the same as having no window.
const ANSWERS_WITHIN: Duration = Duration::from_secs(1);
const AGAIN_AFTER: Duration = Duration::from_millis(300);
/// It is always open, and shows no page.
const FINDER: &str = "com.apple.finder";

/// By the name a person knows it by. Never what its windows say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApp {
    pub name: String,
    pub bundle_id: String,
}

/// Why nothing could be read off the windows of an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The person has not given the permission, or took it back.
    NotAllowed,
    /// It has no window on this desktop, or only minimised ones.
    Closed,
    /// Its window is there, and shows no page of its own with an address.
    NoPage,
}

/// Each app of the Dock once, by name.
#[must_use]
pub fn open_apps() -> Vec<OpenApp> {
    let by_id: BTreeMap<String, OpenApp> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter_map(|app| {
            let bundle_id = app.bundleIdentifier()?.to_string();
            let name = linkunbound_core::visible(&app.localizedName()?.to_string());
            let is_offered =
                !name.is_empty() && bundle_id != FINDER && !crate::is_one_of_ours(&bundle_id);
            is_offered.then(|| (bundle_id.to_lowercase(), OpenApp { name, bundle_id }))
        })
        .collect();
    let mut apps: Vec<OpenApp> = by_id.into_values().collect();
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps
}

/// Whether any of these apps is open now, one of the menu bar included.
pub fn is_open(watched: &Watched) -> bool {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| !app.isTerminated())
            .filter_map(|app| app.bundleIdentifier())
            .any(|id| {
                let bundle_id = &id.to_string();
                watched.app_for(&Running::Macos { bundle_id }).is_some()
            })
    })
}

fn asked_again<T>(within: Duration, look: impl Fn(Instant) -> Option<T>) -> Option<T> {
    let until = Instant::now() + within;
    loop {
        let found = look(until);
        if found.is_some() || Instant::now() + AGAIN_AFTER >= until {
            return found;
        }
        std::thread::sleep(AGAIN_AFTER);
    }
}

/// Where the main page of its window is served from: never the whole address. It may take six
/// seconds, so never on the main thread.
pub fn pages_of(bundle_id: &str) -> Result<Vec<String>, Unread> {
    if !may_look() {
        return Err(Unread::NotAllowed);
    }
    let processes: Vec<i32> = autoreleasepool(|_| {
        let is_it = |app: &NSRunningApplication| {
            app.bundleIdentifier()
                .is_some_and(|id| id.to_string().eq_ignore_ascii_case(bundle_id))
        };
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| is_it(app))
            .map(|app| app.processIdentifier())
            .collect()
    });
    if processes.is_empty() {
        return Err(Unread::Closed);
    }
    let window =
        asked_again(ANSWERS_WITHIN, |_| largest_window(&processes)).ok_or(Unread::Closed)?;
    asked_again(FOUND_WITHIN, |until| origin_in(&window, until))
        .map(|origin| vec![origin])
        .ok_or(Unread::NoPage)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    use linkunbound_core::intercept::{
        Catalogue, Chosen, Custom, Links, Os, Program, Watched, watched,
    };

    use super::{FINDER, asked_again, is_open, open_apps};

    fn watching(bundle_id: &str) -> Watched {
        let chosen = Chosen {
            on: true,
            customs: vec![Custom {
                id: "custom:1".to_owned(),
                name: "One".to_owned(),
                on: true,
                program: Program::named(bundle_id, Os::Macos).unwrap(),
                ui_origins: vec!["https://one.test".to_owned()],
                links: Links::All,
            }],
            ..Chosen::default()
        };
        watched(&Catalogue::default(), &chosen, &[])
    }

    #[test]
    fn an_app_is_open_while_it_runs_however_its_id_is_written() {
        assert!(is_open(&watching(FINDER)));
        assert!(is_open(&watching("com.apple.Finder")));
        assert!(!is_open(&watching("invalid.tabear.nobody")));
        assert!(!is_open(&Watched::default()));
    }

    #[test]
    fn an_open_app_is_listed_once_and_neither_tabear_nor_the_finder_is() {
        let mut ids: Vec<String> = open_apps()
            .into_iter()
            .map(|app| app.bundle_id.to_lowercase())
            .collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
        assert!(
            ids.iter()
                .all(|id| id != FINDER && !crate::is_one_of_ours(id))
        );
    }

    #[test]
    fn what_was_not_there_the_first_time_is_asked_again_until_it_is_or_time_is_over() {
        let asked = Cell::new(0);
        let found_at = |turn: u32, within: Duration| {
            asked.set(0);
            asked_again(within, |_| {
                asked.set(asked.get() + 1);
                (asked.get() == turn).then_some(turn)
            })
        };
        assert_eq!(found_at(1, Duration::ZERO), Some(1));
        assert_eq!(found_at(2, Duration::from_secs(5)), Some(2));
        let began = Instant::now();
        assert_eq!(found_at(9, Duration::ZERO), None);
        assert_eq!(asked.get(), 1);
        assert!(began.elapsed() < Duration::from_millis(200));
    }
}

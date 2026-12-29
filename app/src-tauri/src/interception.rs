//! What the window of «Intercept links» asks beyond what the person chose: which apps are here and
//! what came from them, and the page of an app being added.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use linkunbound_core::intercept::{Chosen, Draft, Os, Program, Refused, barred, bundled};
use linkunbound_core::{Browser, SeenApp, as_file_name};
use serde::Serialize;

use crate::intercept::said;
use crate::platform::{AppNames, AppWindows, Current, OpenApp, Unread};
use crate::{app_icon_data, catalogue, icon_data_in, icons_dir, picture_data, shell, store};

/// One app of `intercept_get`, by its id, as this computer knows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    id: String,
    icon: Option<String>,
    installed: bool,
    /// What TaBear received from it, whether or not it was a click it took.
    links: u64,
}

/// An app that can be added, by the key a custom one is saved under, to send back as `Draft::app`.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Addable {
    name: String,
    program: String,
    icon: Option<String>,
}

type Icon<'a> = &'a dyn Fn(&str, &str) -> Option<String>;

/// A Mac app goes by its id, and is drawn from where it is.
fn drawn_from(program: &str, names: &impl AppNames) -> String {
    names.path_of(program).unwrap_or_else(|| program.to_owned())
}

/// An app typed by its name where that is not what it is known by: a Mac one goes by its id.
pub(crate) fn by_its_key(draft: Draft, os: Option<Os>, names: &impl AppNames) -> Draft {
    let said = draft.app.trim();
    let is_a_key = match os.and_then(|os| Program::named(said, os)) {
        // «monday.com» reads as an id, and is a name.
        Some(Program::Macos(_)) => names.path_of(said).is_some(),
        known => known.is_some(),
    };
    let key = if is_a_key {
        None
    } else {
        names.key_named(said)
    };
    Draft {
        app: key.unwrap_or_else(|| said.to_owned()),
        ..draft
    }
}

fn key_of(program: &str) -> Option<String> {
    Program::named(program, Os::here()?).map(|program| program.key())
}

/// The picture of an app the person added, taken from its open window when they did: until a link
/// comes from it, nothing else says where it is.
fn added_icon_dir(key: &str) -> PathBuf {
    icons_dir().join("added").join(as_file_name(key))
}

fn only_picture_in(dir: &Path) -> Option<String> {
    let picture = std::fs::read_dir(dir).ok()?.flatten().next()?;
    picture_data(&picture.path())
}

fn keep_the_icon(app: &str, system: &impl AppWindows) {
    let Some(key) = key_of(app) else { return };
    let mut open = system.open_apps().into_iter();
    if let Some(app) = open.find(|one| key_of(&one.program).as_ref() == Some(&key)) {
        let dir = added_icon_dir(&key);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = icon_data_in(&dir, &drawn_from(&app.program, &Current), &key);
    }
}

fn found_in(
    chosen: &Chosen,
    seen: &[SeenApp],
    system: &impl AppWindows,
    icon: Icon,
    kept: &dyn Fn(&str) -> Option<String>,
) -> Vec<Found> {
    let listed = bundled()
        .apps()
        .iter()
        .map(|app| (&app.id, &app.reach.program));
    let customs = chosen.customs.iter().map(|app| (&app.id, &app.program));
    listed
        .chain(customs)
        .map(|(id, program)| {
            let key = program.key();
            let sighting = seen.iter().find(|app| app.key.eq_ignore_ascii_case(&key));
            let path = system
                .installed(program)
                .or_else(|| sighting.and_then(|app| app.program.clone()));
            Found {
                id: id.clone(),
                icon: path
                    .as_deref()
                    .and_then(|path| icon(path, &key))
                    .or_else(|| kept(&key)),
                installed: path.is_some(),
                links: sighting.map_or(0, |app| app.links),
            }
        })
        .collect()
}

/// The open ones first, without those TaBear never looks at.
fn addable(
    open: Vec<OpenApp>,
    seen: Vec<SeenApp>,
    browsers: &[Browser],
    icon: Icon,
) -> Vec<Addable> {
    let mut taken = BTreeSet::new();
    let seen = seen.into_iter().map(|app| OpenApp {
        name: app.label,
        program: app.program.unwrap_or(app.key),
    });
    open.into_iter()
        .chain(seen)
        .filter_map(|app| {
            let program = Program::named(&app.program, Os::here()?)?;
            let key = program.key();
            if barred(&program, browsers) {
                return None;
            }
            taken.insert(key.clone()).then(|| Addable {
                icon: icon(&app.program, &key),
                name: app.name,
                program: key,
            })
        })
        .collect()
}

/// Tried on a copy first, so an app TaBear stays out of is never looked at.
fn pages_for(
    mut tried: Chosen,
    id: Option<&str>,
    draft: Draft,
    browsers: &[Browser],
    system: &impl AppWindows,
) -> Result<Vec<String>, String> {
    let blank = Draft {
        ui_origins: Vec::new(),
        ..draft
    };
    let answer = match id {
        Some(id) => tried.change(id, &blank, browsers),
        None => tried.add(&blank, browsers),
    };
    match answer {
        Ok(()) => Ok(Vec::new()),
        Err(Refused::NoInterface) => system.pages_of(&blank.app).map_err(|why| {
            match why {
                Unread::NotAllowed => "interceptNotAllowed",
                Unread::Closed => "interceptNoWindow",
                Unread::Elevated => "interceptElevated",
                Unread::NoPage => "interceptNoPage",
            }
            .to_owned()
        }),
        Err(why) => said(why).map(|()| Vec::new()),
    }
}

/// Async: a window built from a command on the main thread waits on itself.
#[tauri::command(async)]
pub fn intercept_show(app: tauri::AppHandle) {
    shell::open_intercept(&app, store().prefs().theme);
}

// On the main thread like the browser list: two at once would share one icon staging file.
#[tauri::command]
pub fn intercept_found() -> Vec<Found> {
    let store = store();
    found_in(
        &store.intercepted(),
        &store.apps_seen(),
        &Current,
        &app_icon_data,
        &|key| only_picture_in(&added_icon_dir(key)),
    )
}

/// Which apps are open is shown and forgotten, with the pictures of all but the ones already seen.
#[tauri::command]
pub fn intercept_apps() -> Vec<Addable> {
    let seen = Current.told_apart(store().apps_seen());
    let known: BTreeSet<String> = seen
        .iter()
        .filter_map(|app| key_of(app.program.as_ref().unwrap_or(&app.key)))
        .collect();
    let passing = icons_dir().join("passing");
    let icon = |program: &str, key: &str| {
        let program = drawn_from(program, &Current);
        if known.contains(key) {
            app_icon_data(&program, key)
        } else {
            icon_data_in(&passing, &program, key)
        }
    };
    let all = addable(Current.open_apps(), seen, &catalogue(), &icon);
    let _ = std::fs::remove_dir_all(&passing);
    all
}

/// The addresses to send back as `Draft::ui_origins`, read off the app's open window.
#[tauri::command(async)]
pub fn intercept_pages(id: Option<String>, draft: Draft) -> Result<Vec<String>, String> {
    let tried = store().intercepted();
    let draft = by_its_key(draft, Os::here(), &Current);
    let app = draft.app.clone();
    let pages = pages_for(tried, id.as_deref(), draft, &catalogue(), &Current)?;
    keep_the_icon(&app, &Current);
    Ok(pages)
}

/// Asked every little while by the page, which nothing else tells of the permission.
#[tauri::command(async)]
pub fn intercept_allowed() -> bool {
    Current.may_look()
}

#[tauri::command]
pub fn intercept_open_permission() -> Result<(), String> {
    Current.open_permission()
}

#[cfg(test)]
impl Found {
    /// A filled-in value for the IPC contract test, which pins what the page receives.
    pub(crate) fn sample() -> Self {
        Self {
            id: "app-1".to_owned(),
            icon: Some("data:image/png;base64,AAAA".to_owned()),
            installed: true,
            links: 3,
        }
    }
}

#[cfg(test)]
impl Addable {
    /// A filled-in value for the IPC contract test, which pins what the page receives.
    pub(crate) fn sample() -> Self {
        Self {
            name: "App".to_owned(),
            program: "app.exe".to_owned(),
            icon: Some("data:image/png;base64,AAAA".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use linkunbound_core::intercept::{Chosen, Draft, Links, Os, bundled};
    use linkunbound_core::{Browser, SeenApp};

    use super::{
        Addable, Found, addable, by_its_key, drawn_from, found_in, only_picture_in, pages_for,
    };
    use crate::platform::fake::{MacLike, OtherLike, System};
    use crate::platform::{OpenApp, Unread};

    fn app(stem: &str) -> String {
        match Os::here() {
            Some(Os::Windows) => format!("{stem}.exe"),
            Some(Os::Macos) => format!("com.{stem}.app"),
            _ => stem.to_owned(),
        }
    }

    /// As the list of browsers keeps it: a Mac one by its path.
    fn browser() -> String {
        match Os::here() {
            Some(Os::Macos) => "/Applications/MyBrowser.app".to_owned(),
            _ => app("mybrowser"),
        }
    }

    fn key(stem: &str) -> String {
        super::key_of(&app(stem)).unwrap()
    }

    fn draft(name: &str, stem: &str) -> Draft {
        Draft {
            name: name.to_owned(),
            app: app(stem),
            ui_origins: Vec::new(),
            links: Links::All,
        }
    }

    fn holding(names: &[(&str, &str)]) -> Chosen {
        let mut chosen = Chosen::default();
        for (name, stem) in names {
            let mine = Draft {
                ui_origins: vec!["app://main".to_owned()],
                ..draft(name, stem)
            };
            chosen.add(&mine, &[]).unwrap();
        }
        chosen
    }

    fn seen(key: &str, label: &str, links: u64, program: Option<String>) -> SeenApp {
        SeenApp {
            key: key.to_owned(),
            label: label.to_owned(),
            links,
            last_seen: 0,
            program,
        }
    }

    fn open(name: &str, stem: &str) -> OpenApp {
        OpenApp {
            name: name.to_owned(),
            program: app(stem),
        }
    }

    fn drawn(path: &str, key: &str) -> Option<String> {
        Some(format!("{path}|{key}"))
    }

    fn custom_found(found: &[Found], nth: usize) -> &Found {
        let id = format!("custom:{nth}");
        found.iter().find(|one| one.id == id).unwrap()
    }

    #[test]
    fn every_listed_and_added_app_is_answered_with_the_links_seen_under_its_key_in_any_case() {
        let chosen = holding(&[("One", "one"), ("Two", "two"), ("Three", "three")]);
        let seen = [
            seen(&key("one").to_uppercase(), "One", 3, Some(app("where"))),
            seen(&key("two"), "Two", 5, None),
        ];
        let found = found_in(&chosen, &seen, &System::<OtherLike>::new(), &drawn, &|_| {
            None
        });
        assert_eq!(found.len(), bundled().apps().len() + 3);
        let one = custom_found(&found, 1);
        assert_eq!((one.links, one.installed), (3, true));
        assert_eq!(one.icon, drawn(&app("where"), &key("one")));
        let two = custom_found(&found, 2);
        assert_eq!((two.links, two.installed, &two.icon), (5, false, &None));
        let three = custom_found(&found, 3);
        assert_eq!(
            (three.links, three.installed, &three.icon),
            (0, false, &None)
        );
    }

    #[test]
    fn an_app_the_system_finds_is_installed_though_nothing_came_from_it() {
        let chosen = holding(&[("One", "one")]);
        let system = System::<OtherLike>::new().installed_at("found/here");
        let found = found_in(&chosen, &[], &system, &drawn, &|_| None);
        let one = custom_found(&found, 1);
        assert_eq!((one.links, one.installed), (0, true));
        assert_eq!(one.icon, drawn("found/here", &key("one")));
    }

    #[test]
    fn an_app_no_link_came_from_yet_is_drawn_as_it_was_when_added() {
        let chosen = holding(&[("One", "one"), ("Two", "two")]);
        let seen = [seen(&key("two"), "Two", 1, Some(app("two")))];
        let kept = |key: &str| Some(format!("kept {key}"));
        let system = System::<OtherLike>::new();
        let found = found_in(&chosen, &seen, &system, &drawn, &kept);
        assert!(
            system.calls().is_empty(),
            "which apps are open is not asked"
        );
        let one = custom_found(&found, 1);
        assert_eq!(one.icon, Some(format!("kept {}", key("one"))));
        let two = custom_found(&found, 2);
        assert_eq!(two.icon, drawn(&app("two"), &key("two")));
    }

    #[test]
    fn a_picture_is_read_from_its_folder_and_an_empty_or_missing_one_has_none() {
        let dir = std::env::temp_dir().join(format!("tabear-added-{}", std::process::id()));
        assert_eq!(only_picture_in(&dir), None);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(only_picture_in(&dir), None);
        std::fs::write(dir.join("one.png"), [1, 2, 3]).unwrap();
        let said = only_picture_in(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(said.as_deref(), Some("data:image/png;base64,AQID"));
    }

    fn named(all: &[Addable]) -> Vec<(&str, &str)> {
        all.iter()
            .map(|one| (one.name.as_str(), one.program.as_str()))
            .collect()
    }

    #[test]
    fn what_can_be_added_has_the_open_ones_first_each_app_once_and_none_barred() {
        let browsers = [Browser {
            exe: browser(),
            ..Default::default()
        }];
        let now = vec![
            open("Secrets", "bitwarden"),
            open("Open", "open"),
            open("Surfing", "mybrowser"),
            open("Both", "both"),
            open("Both again", "both"),
        ];
        let before = vec![
            seen(&key("both"), "Both seen", 1, Some(app("both"))),
            seen(&key("shut"), "Shut", 1, Some(app("shut"))),
            seen(&app("bare"), "Bare", 1, None),
            seen(&key("mybrowser"), "Surfed", 1, Some(app("mybrowser"))),
        ];
        let all = addable(now, before, &browsers, &drawn);
        let (open, both, shut, bare) = (key("open"), key("both"), key("shut"), key("bare"));
        assert_eq!(
            named(&all),
            [
                ("Open", open.as_str()),
                ("Both", both.as_str()),
                ("Shut", shut.as_str()),
                ("Bare", bare.as_str()),
            ]
        );
        assert_eq!(all[0].icon, drawn(&app("open"), &open));
    }

    #[test]
    fn an_app_that_goes_by_an_id_is_drawn_from_where_it_is() {
        let mac = System::<MacLike>::new().naming("com.one.app", "One", "/Applications/One.app");
        assert_eq!(drawn_from("com.one.app", &mac), "/Applications/One.app");
        assert_eq!(drawn_from(r"C:\one.exe", &mac), r"C:\one.exe");
    }

    #[test]
    fn an_app_typed_by_its_name_is_saved_by_its_key_and_one_with_a_key_is_left_as_it_is() {
        let names = System::<MacLike>::new()
            .naming("com.one.app", "One", "/One.app")
            .naming("com.day.desktop", "day.com", "/day.app");
        let rows = [
            (Os::Macos, " One ", "com.one.app"),
            (Os::Macos, "day.com", "com.day.desktop"),
            (Os::Macos, " com.one.app ", "com.one.app"),
            (Os::Macos, "com.nobody.app", "com.nobody.app"),
            (Os::Macos, "Nobody", "Nobody"),
            (Os::Windows, "One", "One"),
        ];
        for (os, said, expected) in rows {
            let typed = Draft {
                app: said.to_owned(),
                ..draft("One", "one")
            };
            let saved = by_its_key(typed, Some(os), &names).app;
            assert_eq!(saved, expected, "{os:?} {said}");
        }
    }

    #[test]
    fn an_app_picked_from_what_can_be_added_is_saved_under_the_name_it_was_offered_by() {
        for stem in ["one", "One.Two"] {
            let offered = addable(vec![open("One", stem)], Vec::new(), &[], &drawn);
            let mine = Draft {
                app: offered[0].program.clone(),
                ui_origins: vec!["app://main".to_owned()],
                ..draft("One", stem)
            };
            let mut chosen = Chosen::default();
            chosen.add(&mine, &[]).unwrap();
            assert_eq!(chosen.customs[0].program.key(), offered[0].program);
        }
    }

    #[test]
    fn an_app_that_would_be_refused_is_never_looked_at() {
        let browsers = [Browser {
            exe: browser(),
            ..Default::default()
        }];
        let fresh = || draft("Fresh", "fresh");
        let rows = [
            (None, draft("  ", "fresh"), "interceptNoName"),
            (None, draft(" oNe ", "fresh"), "interceptNameTaken"),
            (
                None,
                Draft {
                    app: "  ".to_owned(),
                    ..fresh()
                },
                "interceptNoApp",
            ),
            (None, draft("Fresh", "mybrowser"), "interceptBarred"),
            (None, draft("Fresh", "1password"), "interceptBarred"),
            (
                None,
                Draft {
                    links: Links::Regex("(".to_owned()),
                    ..fresh()
                },
                "interceptBadPattern",
            ),
            (
                None,
                Draft {
                    links: Links::Wildcard("  ".to_owned()),
                    ..fresh()
                },
                "interceptNoPattern",
            ),
            (Some("custom:9"), fresh(), "interceptGone"),
        ];
        for (id, said, why) in rows {
            let system = System::<OtherLike>::new().showing(Ok(vec!["app://main".to_owned()]));
            let chosen = holding(&[("One", "one")]);
            let answer = pages_for(chosen, id, said, &browsers, &system);
            assert_eq!(answer, Err(why.to_owned()), "{why}");
            assert!(system.calls().is_empty(), "{why}");
        }
    }

    #[test]
    fn the_pages_of_the_window_are_read_even_when_the_draft_carries_older_ones() {
        let pages = vec!["app://new".to_owned()];
        let system = System::<OtherLike>::new().showing(Ok(pages.clone()));
        let said = Draft {
            ui_origins: vec!["app://old".to_owned()],
            ..draft("Fresh", "fresh")
        };
        let answer = pages_for(Chosen::default(), None, said, &[], &system);
        assert_eq!(answer, Ok(pages));
        assert_eq!(system.calls(), [format!("pages_of {}", app("fresh"))]);
    }

    #[test]
    fn each_reason_nothing_could_be_read_has_a_key_the_page_has_words_for() {
        let english = include_str!("../../../locales/en/app/settings.json");
        let spanish = include_str!("../../../locales/es/app/settings.json");
        let rows = [
            (Unread::NotAllowed, "interceptNotAllowed"),
            (Unread::Closed, "interceptNoWindow"),
            (Unread::Elevated, "interceptElevated"),
            (Unread::NoPage, "interceptNoPage"),
        ];
        for (why, said) in rows {
            let system = System::<OtherLike>::new().showing(Err(why));
            let fresh = draft("Fresh", "fresh");
            let answer = pages_for(Chosen::default(), None, fresh, &[], &system);
            assert_eq!(answer, Err(said.to_owned()));
            for words in [english, spanish] {
                assert!(words.contains(&format!("\"{said}\":")), "{said}");
            }
        }
    }

    #[test]
    fn an_app_being_edited_does_not_clash_with_its_own_name() {
        let system = System::<OtherLike>::new().showing(Ok(vec!["app://main".to_owned()]));
        let chosen = holding(&[("One", "one")]);
        let said = draft("One", "other");
        let answer = pages_for(chosen, Some("custom:1"), said, &[], &system);
        assert_eq!(answer, Ok(vec!["app://main".to_owned()]));
    }
}

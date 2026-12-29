//! What the window of «Intercept links» asks beyond what the person chose: which apps are here and
//! what came from them, and the page of an app being added.

use std::collections::BTreeSet;

use linkunbound_core::intercept::{Chosen, Draft, Os, Program, Refused, bundled};
use linkunbound_core::{Browser, SeenApp};
use serde::Serialize;

use crate::intercept::said;
use crate::platform::{AppNames, AppWindows, Current, OpenApp, Unread};
use crate::{app_icon_data, catalogue, shell, store};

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

fn key_of(program: &str) -> Option<String> {
    Program::named(program, Os::here()?).map(|program| program.key())
}

fn found_in(chosen: &Chosen, seen: &[SeenApp], system: &impl AppWindows, icon: Icon) -> Vec<Found> {
    let open = if chosen.customs.is_empty() {
        Vec::new()
    } else {
        system.open_apps()
    };
    let open_at = |program: &Program| {
        open.iter()
            .find(|app| key_of(&app.program).as_ref() == Some(&program.key()))
            .map(|app| app.program.clone())
    };
    let listed = bundled()
        .apps()
        .iter()
        .map(|app| (&app.id, &app.reach.program, None));
    let customs = chosen
        .customs
        .iter()
        .map(|app| (&app.id, &app.program, open_at(&app.program)));
    listed
        .chain(customs)
        .map(|(id, program, open_at)| {
            let key = program.key();
            let sighting = seen.iter().find(|app| app.key.eq_ignore_ascii_case(&key));
            let path = system
                .installed(program)
                .or(open_at)
                .or_else(|| sighting.and_then(|app| app.program.clone()));
            Found {
                id: id.clone(),
                icon: path.as_deref().and_then(|path| icon(path, &key)),
                installed: path.is_some(),
                links: sighting.map_or(0, |app| app.links),
            }
        })
        .collect()
}

/// The open ones first; a browser is left out, since it is never looked at.
fn addable(
    open: Vec<OpenApp>,
    seen: Vec<SeenApp>,
    browsers: &[Browser],
    icon: Icon,
) -> Vec<Addable> {
    let mut taken: BTreeSet<String> = browsers.iter().filter_map(|b| key_of(&b.exe)).collect();
    let seen = seen.into_iter().map(|app| OpenApp {
        name: app.label,
        program: app.program.unwrap_or(app.key),
    });
    open.into_iter()
        .chain(seen)
        .filter_map(|app| {
            let key = key_of(&app.program)?;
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
    )
}

#[tauri::command]
pub fn intercept_apps() -> Vec<Addable> {
    let seen = Current.told_apart(store().apps_seen());
    addable(Current.open_apps(), seen, &catalogue(), &app_icon_data)
}

/// The addresses to send back as `Draft::ui_origins`, read off the app's open window.
#[tauri::command(async)]
pub fn intercept_pages(id: Option<String>, draft: Draft) -> Result<Vec<String>, String> {
    let tried = store().intercepted();
    pages_for(tried, id.as_deref(), draft, &catalogue(), &Current)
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

    use super::{Addable, Found, addable, found_in, pages_for};
    use crate::platform::fake::{OtherLike, System};
    use crate::platform::{OpenApp, Unread};

    fn app(stem: &str) -> String {
        match Os::here() {
            Some(Os::Windows) => format!("{stem}.exe"),
            Some(Os::Macos) => format!("com.{stem}.app"),
            _ => stem.to_owned(),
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
        let found = found_in(&chosen, &seen, &System::<OtherLike>::new(), &drawn);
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
        let found = found_in(&chosen, &[], &system, &drawn);
        let one = custom_found(&found, 1);
        assert_eq!((one.links, one.installed), (0, true));
        assert_eq!(one.icon, drawn("found/here", &key("one")));
    }

    #[test]
    fn an_app_just_added_is_drawn_from_its_open_window_before_any_link_comes_from_it() {
        let chosen = holding(&[("One", "one"), ("Two", "two")]);
        let system = System::<OtherLike>::new().with_open(vec![open("One", "one")]);
        let found = found_in(&chosen, &[], &system, &drawn);
        let one = custom_found(&found, 1);
        assert_eq!((one.links, one.installed), (0, true));
        assert_eq!(one.icon, drawn(&app("one"), &key("one")));
        assert_eq!(custom_found(&found, 2).icon, None);
    }

    fn named(all: &[Addable]) -> Vec<(&str, &str)> {
        all.iter()
            .map(|one| (one.name.as_str(), one.program.as_str()))
            .collect()
    }

    #[test]
    fn what_can_be_added_has_the_open_ones_first_each_app_once_and_no_browser() {
        let browsers = [Browser {
            exe: app("mybrowser"),
            ..Default::default()
        }];
        let now = vec![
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
            exe: app("mybrowser"),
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

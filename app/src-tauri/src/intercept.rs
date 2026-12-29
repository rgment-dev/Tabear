//! «Intercept links», as the settings window reads and changes it.

use linkunbound_core::Store;
use linkunbound_core::intercept::{
    Catalogue, Chosen, Custom, Draft, Links, Os, Refused, Standing, bundled,
};
use serde::Serialize;

use crate::interception::by_its_key;
use crate::platform::{AppWindows, Current};
use crate::{catalogue, store};

#[derive(Serialize)]
pub struct Interception {
    on: bool,
    listed: Vec<ListedView>,
    customs: Vec<CustomView>,
}

#[derive(Serialize)]
pub struct ListedView {
    id: String,
    name: String,
    /// What a rule for the app saves, and how the apps seen name it.
    app: String,
    standing: Standing,
}

/// All of it can go back as a `Draft`.
#[derive(Serialize)]
pub struct CustomView {
    id: String,
    name: String,
    on: bool,
    app: String,
    ui_origins: Vec<String>,
    links: Links,
}

impl From<&Custom> for CustomView {
    fn from(custom: &Custom) -> Self {
        Self {
            id: custom.id.clone(),
            name: custom.name.clone(),
            on: custom.on,
            app: custom.program.key(),
            ui_origins: custom.ui_origins.clone(),
            links: custom.links.clone(),
        }
    }
}

fn shown(listed: &Catalogue, chosen: &Chosen) -> Interception {
    Interception {
        on: chosen.on,
        listed: listed
            .apps()
            .iter()
            .map(|app| ListedView {
                id: app.id.clone(),
                name: app.name.clone(),
                app: app.reach.program.key(),
                standing: chosen.standing(app),
            })
            .collect(),
        customs: chosen.customs.iter().map(CustomView::from).collect(),
    }
}

pub(crate) fn said(refused: Refused) -> Result<(), String> {
    match refused {
        Refused::NoName => Err("interceptNoName".to_owned()),
        Refused::NameTaken => Err("interceptNameTaken".to_owned()),
        Refused::NoApp => Err("interceptNoApp".to_owned()),
        Refused::Barred => Err("interceptBarred".to_owned()),
        Refused::NoInterface => Err("interceptNoWindow".to_owned()),
        Refused::NoPattern => Err("interceptNoPattern".to_owned()),
        Refused::BadPattern => Err("interceptBadPattern".to_owned()),
        Refused::TooMany => Err("interceptTooMany".to_owned()),
        Refused::Gone => Err("interceptGone".to_owned()),
    }
}

/// What a change leaves on disk, given the store; a refused one leaves it as it was.
fn changed_in(
    store: &Store,
    change: impl FnOnce(&mut Chosen) -> Result<(), Refused>,
) -> Result<Interception, String> {
    let mut answer = Ok(());
    store
        .edit_intercepted(|chosen| {
            answer = change(chosen);
            answer.is_ok()
        })
        .map_err(|e| e.to_string())?;
    answer.or_else(said)?;
    Ok(shown(bundled(), &store.intercepted()))
}

fn turned(listed: &Catalogue, chosen: &mut Chosen, id: &str, on: bool) -> Result<(), Refused> {
    match listed.named(id) {
        Some(app) => {
            chosen.turn(app, on);
            Ok(())
        }
        None => chosen.turn_custom(id, on),
    }
}

#[tauri::command]
pub fn intercept_get() -> Interception {
    shown(bundled(), &store().intercepted())
}

#[tauri::command]
pub fn intercept_set_on(on: bool) -> Result<Interception, String> {
    switched(&store(), &Current, on)
}

/// The system is asked for its permission here and nowhere else: only once the person wants this.
fn switched(store: &Store, system: &impl AppWindows, on: bool) -> Result<Interception, String> {
    let saved = changed_in(store, |chosen| {
        chosen.on = on;
        Ok(())
    })?;
    if on && !system.may_look() {
        system.ask_to_look();
    }
    Ok(saved)
}

/// One app, listed or added. Turning on a paused one accepts what it asks for now.
#[tauri::command]
pub fn intercept_set_app(id: String, on: bool) -> Result<Interception, String> {
    changed_in(&store(), |chosen| turned(bundled(), chosen, &id, on))
}

// Off the main thread, as the next one: both look for the installed browsers.
#[tauri::command(async)]
pub fn intercept_add(draft: Draft) -> Result<Interception, String> {
    let draft = by_its_key(draft, Os::here(), &Current);
    let browsers = catalogue();
    changed_in(&store(), |chosen| chosen.add(&draft, &browsers))
}

#[tauri::command(async)]
pub fn intercept_edit(id: String, draft: Draft) -> Result<Interception, String> {
    let draft = by_its_key(draft, Os::here(), &Current);
    let browsers = catalogue();
    changed_in(&store(), |chosen| chosen.change(&id, &draft, &browsers))
}

#[tauri::command]
pub fn intercept_remove(id: String) -> Result<Interception, String> {
    changed_in(&store(), |chosen| chosen.remove(&id))
}

/// Whether a link pasted to try a pattern is among the ones it takes.
#[tauri::command]
pub fn intercept_try(links: Links, link: String) -> Result<bool, String> {
    links
        .take(&link)
        .ok_or("interceptBadPattern")
        .map_err(str::to_owned)
}

#[cfg(test)]
impl Interception {
    /// A filled-in value for the IPC contract test, which pins what the page receives.
    pub(crate) fn sample() -> Self {
        Self {
            on: true,
            listed: vec![ListedView {
                id: "app-1".to_owned(),
                name: "App".to_owned(),
                app: "app".to_owned(),
                standing: Standing::Paused,
            }],
            customs: vec![CustomView {
                id: "custom:1".to_owned(),
                name: "Mine".to_owned(),
                on: true,
                app: "mine".to_owned(),
                ui_origins: vec!["app://main".to_owned()],
                links: Links::Wildcard("*.example.com/*".to_owned()),
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use linkunbound_core::Store;
    use linkunbound_core::intercept::{
        Catalogue, Chosen, Draft, Links, Os, Refused, Standing, bundled,
    };
    use serde_json::{Value, json};

    use super::{Interception, changed_in, intercept_try, said, shown, switched, turned};
    use crate::platform::fake::{MacLike, System};

    fn folder() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path());
        (dir, store)
    }

    fn mine() -> &'static str {
        match Os::here() {
            Some(Os::Windows) => "mine.exe",
            Some(Os::Macos) => "com.mine.app",
            _ => "mine",
        }
    }

    fn draft(links: Links) -> Draft {
        Draft {
            name: "Mine".to_owned(),
            app: mine().to_owned(),
            ui_origins: vec!["app://main/index.html".to_owned()],
            links,
        }
    }

    fn catalogue() -> Catalogue {
        let raw = json!({ "schema": 1, "interceptors": [{
            "id": "listed",
            "name": "Listed",
            "match": {
                "windows": { "exe": "listed.exe" },
                "macos": { "bundle_id": "com.listed.app" },
                "linux": { "desktop_entry": "listed" },
            },
            "click": { "link": "accessible-link-value", "ui_origins": ["app://listed"] },
        }]});
        Catalogue::read(&raw.to_string(), Os::here().unwrap()).unwrap()
    }

    fn seen(answer: Result<Interception, String>) -> Result<Value, String> {
        answer.map(|shown| serde_json::to_value(shown).unwrap())
    }

    fn adding(store: &Store, links: Links) -> Value {
        seen(changed_in(store, |chosen| chosen.add(&draft(links), &[]))).unwrap()
    }

    #[test]
    fn a_change_is_saved_and_answered_as_it_is_shown() {
        let (_dir, store) = folder();
        let answer = adding(&store, Links::All);
        let saved = store.intercepted();
        assert_eq!(saved.customs.len(), 1);
        assert_eq!(
            answer,
            serde_json::to_value(shown(bundled(), &saved)).unwrap()
        );
        assert_eq!(answer["customs"][0]["ui_origins"], json!(["app://main"]));
        assert_eq!(answer["customs"][0]["on"], json!(true));
    }

    #[test]
    fn the_system_is_asked_only_when_it_is_turned_on_and_not_allowed_yet() {
        let (_dir, store) = folder();
        let mac = System::<MacLike>::new().refusing_to_look();
        assert!(switched(&store, &mac, false).is_ok());
        assert!(mac.calls().is_empty());
        let answer = seen(switched(&store, &mac, true)).unwrap();
        assert_eq!(answer["on"], json!(true), "it stays on while it waits");
        assert_eq!(mac.calls(), ["ask_to_look"]);

        let allowed = System::<MacLike>::new();
        assert!(switched(&store, &allowed, true).is_ok());
        assert!(allowed.calls().is_empty());
    }

    #[test]
    fn a_refused_change_answers_its_key_and_writes_nothing() {
        let (dir, store) = folder();
        let answer = changed_in(&store, |chosen| {
            chosen.add(&draft(Links::Regex("(".into())), &[])
        });
        assert_eq!(seen(answer), Err("interceptBadPattern".to_owned()));
        assert!(!dir.path().join("intercept.json").exists());
    }

    #[test]
    fn every_refusal_has_a_key_the_page_has_words_for() {
        let rows = [
            (Refused::NoName, "interceptNoName"),
            (Refused::NameTaken, "interceptNameTaken"),
            (Refused::NoApp, "interceptNoApp"),
            (Refused::Barred, "interceptBarred"),
            (Refused::NoInterface, "interceptNoWindow"),
            (Refused::NoPattern, "interceptNoPattern"),
            (Refused::BadPattern, "interceptBadPattern"),
            (Refused::TooMany, "interceptTooMany"),
            (Refused::Gone, "interceptGone"),
        ];
        let english = include_str!("../../../locales/en/app/settings.json");
        let spanish = include_str!("../../../locales/es/app/settings.json");
        for (refused, key) in rows {
            assert_eq!(said(refused), Err(key.to_owned()));
            for words in [english, spanish] {
                assert!(words.contains(&format!("\"{key}\":")), "{key}");
            }
        }
    }

    #[test]
    fn a_listed_app_and_an_added_one_are_both_turned_by_their_id() {
        let listed = catalogue();
        let app = listed.named("listed").unwrap();
        let mut chosen = Chosen::default();
        chosen.add(&draft(Links::All), &[]).unwrap();
        assert_eq!(turned(&listed, &mut chosen, "listed", true), Ok(()));
        assert_eq!(chosen.standing(app), Standing::On);
        assert_eq!(turned(&listed, &mut chosen, "listed", false), Ok(()));
        assert_eq!(chosen.standing(app), Standing::Off);
        assert_eq!(turned(&listed, &mut chosen, "custom:1", false), Ok(()));
        assert!(!chosen.customs[0].on);
        assert_eq!(turned(&listed, &mut chosen, "custom:1", true), Ok(()));
        assert!(chosen.customs[0].on);
    }

    #[test]
    fn turning_an_id_nothing_has_answers_that_it_is_gone() {
        let (dir, store) = folder();
        let answer = changed_in(&store, |chosen| {
            turned(&catalogue(), chosen, "nothing", true)
        });
        assert_eq!(seen(answer), Err("interceptGone".to_owned()));
        assert!(!dir.path().join("intercept.json").exists());
    }

    #[test]
    fn what_the_page_is_shown_of_an_added_app_goes_back_as_a_draft_and_leaves_the_same() {
        for links in [
            Links::All,
            Links::Wildcard("*.example.com/*".to_owned()),
            Links::Regex("ticket-[0-9]+".to_owned()),
        ] {
            let (_dir, store) = folder();
            let answer = adding(&store, links);
            let before = store.intercepted();
            let back: Draft = serde_json::from_value(answer["customs"][0].clone()).unwrap();
            let again = changed_in(&store, |chosen| chosen.change("custom:1", &back, &[]));
            assert_eq!(seen(again), Ok(answer));
            assert_eq!(store.intercepted(), before);
        }
    }

    #[test]
    fn trying_a_link_answers_whether_it_is_taken_or_that_the_pattern_is_bad() {
        let link = "https://docs.example.com/a".to_owned();
        let docs = Links::Wildcard("docs.example.com/*".to_owned());
        assert_eq!(intercept_try(docs, link.clone()), Ok(true));
        let other = Links::Regex("other".to_owned());
        assert_eq!(intercept_try(other, link.clone()), Ok(false));
        let broken = Links::Regex("(".to_owned());
        assert_eq!(
            intercept_try(broken, link),
            Err("interceptBadPattern".to_owned())
        );
    }
}

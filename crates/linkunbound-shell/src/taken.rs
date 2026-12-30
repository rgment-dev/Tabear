use std::rc::Rc;
use std::time::SystemTime;

use linkunbound_core::intercept::{FILE, Watched, bundled, watched};
use linkunbound_core::normalise;
use linkunbound_shell::platform::{Caught, Clicks as _, Current, TrayHost as _};

use crate::{Ui, catalogue, lent, notice, route, store, ui};

/// When what the person turned on, and the browsers they added, were last written.
pub type Touched = [Option<SystemTime>; 2];

fn touched_at() -> Touched {
    [FILE, "browsers.json"].map(|file| {
        std::fs::metadata(store().dir().join(file))
            .and_then(|file| file.modified())
            .ok()
    })
}

/// The browsers are only looked for once the person has turned it on.
fn turned_on() -> Watched {
    let chosen = store().intercepted();
    if chosen.on {
        watched(bundled(), &chosen, &catalogue())
    } else {
        Watched::default()
    }
}

/// Settings runs in another process: the file is the only channel between them.
pub fn follow(ui: &Ui) {
    let now = touched_at();
    if now != ui.clicks_seen.replace(now) {
        look_again(ui);
    } else if ui.clicks.borrow_mut().hold_again(&Current, heard) {
        tell_the_tray(ui);
    }
}

fn look_again(ui: &Ui) {
    ui.clicks.borrow_mut().follow(&Current, turned_on(), heard);
    tell_the_tray(ui);
}

pub fn pause_or_go_on(ui: &Ui) {
    ui.clicks.borrow_mut().pause_or_go_on(&Current, heard);
    tell_the_tray(ui);
}

/// The pause is only offered on the tray icon: hidden with it, nothing could lift it.
pub fn keep_the_pause_in_reach(ui: &Ui, tray_hidden: bool) {
    if tray_hidden {
        ui.clicks.borrow_mut().go_on(&Current, heard);
        tell_the_tray(ui);
    }
}

fn tell_the_tray(ui: &Ui) {
    if let Some(tray) = &ui.tray {
        tray.offer_the_pause(ui.clicks.borrow().paused());
    }
}

fn heard(what: Caught) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(ui) = ui() else { return };
        match what {
            Caught::Link { url, program } => {
                Current.answer_for_the_click();
                clicked(&ui, &url, &program);
                // A browser installed meanwhile writes no file of ours, and is never to be looked at.
                look_again(&ui);
            }
            Caught::LetGo { app } => {
                notice::troubled(
                    "clicks",
                    &format!("too many clicks without an answer in {}", app.origin().key),
                    |words| {
                        (
                            words.notice_clicks_let_go(&app.origin().label),
                            words.notice_clicks_let_go_why.into(),
                        )
                    },
                );
            }
        }
    });
}

/// The app is the one clicked in, which need not be in front: the click it never heard of is what
/// would have brought it there.
fn clicked(ui: &Rc<Ui>, url: &str, program: &str) {
    ui.catch_up();
    lent::go();
    let Some(url) = normalise(url) else { return };
    let source = Current.app_at(program);
    if let Some(origin) = &source {
        store().note_app_seen(origin, Some(program));
    }
    // The app never took the front back, so nothing else says the picker was walked away from.
    ui.shown.borrow_mut().walked_away = true;
    route(ui, url, source);
    ui.shown.borrow_mut().walked_away = false;
}

#[cfg(test)]
mod tests {
    use super::{clicked, follow, pause_or_go_on, touched_at, turned_on};
    use crate::store;
    use crate::tests::headless_ui;
    use linkunbound_core::intercept::{Custom, Links, Os, Program};
    use linkunbound_core::{Browser, BrowserConfig};
    use slint::ComponentHandle as _;

    const CHAT: &str = r"C:\Chat\chat.exe";

    #[test]
    fn a_click_on_another_link_takes_the_place_of_the_one_on_screen() {
        let ui = headless_ui();
        clicked(&ui, "https://one.test/", CHAT);
        assert!(ui.picker.window().is_visible());
        clicked(&ui, "https://two.test/", CHAT);
        assert_eq!(ui.shown.borrow().url.as_deref(), Some("https://two.test/"));
        assert!(ui.shown.borrow().waiting.is_empty());
    }

    #[test]
    fn what_is_no_link_shows_nothing() {
        let ui = headless_ui();
        clicked(&ui, "file://evil.test/share", CHAT);
        assert!(!ui.picker.window().is_visible());
    }

    #[test]
    fn as_it_comes_there_is_nothing_to_catch_nor_to_pause() {
        let ui = headless_ui();
        follow(&ui);
        assert_eq!(ui.clicks.borrow().paused(), None);
        pause_or_go_on(&ui);
        assert_eq!(ui.clicks.borrow().paused(), None);
    }

    #[test]
    fn an_app_added_as_a_browser_is_noticed_and_no_longer_looked_at() {
        let os = Os::here().expect("a system TaBear knows");
        let chat = Custom {
            id: "custom:chat".into(),
            name: "Chat".into(),
            on: true,
            program: Program::named("com.chat", os).expect("a program"),
            ui_origins: vec!["https://chat.test".into()],
            links: Links::All,
        };
        let program = chat.program.key();
        store()
            .edit_intercepted(|chosen| {
                chosen.on = true;
                chosen.customs.push(chat);
                true
            })
            .expect("saved");
        assert_eq!(turned_on().apps().len(), 1);

        let before = touched_at();
        let added = Browser {
            id: "chat".into(),
            name: "Chat".into(),
            exe: format!("/apps/{program}"),
            custom: true,
            ..Browser::default()
        };
        store()
            .save_browsers(&BrowserConfig {
                browsers: vec![added],
                ..BrowserConfig::default()
            })
            .expect("saved");
        assert_ne!(touched_at(), before);
        assert!(turned_on().is_empty());
    }
}

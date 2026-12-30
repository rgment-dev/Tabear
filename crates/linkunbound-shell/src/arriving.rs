use std::rc::Rc;

use linkunbound_core::{Origin, QUIT, normalise};
use linkunbound_shell::handed::Handed;
use linkunbound_shell::platform::{Asked, Current, Focus as _};

use crate::{
    Arrival, Ui, announce, answered_by_rule, asked_for, fire, held, lent, life, present, preview,
    store, ui,
};

/// One link, start to finish, on the UI thread. Called the instant the socket
/// reads it: waiting for a poll turned four milliseconds of work into sixty.
pub fn arrived(raw: String) {
    let Some(ui) = ui() else {
        held::hold_for_the_loop(raw);
        return;
    };
    let handed = Handed::read(&raw);
    if handed.url == QUIT {
        asked_for(Asked::Quit);
        return;
    }
    ui.catch_up();
    lent::go();
    if let Some(token) = handed.token.clone() {
        Current.keep_for_the_next_window(token);
    }
    if preview::shown_for(&ui, &handed.url) {
        return;
    }
    // The socket takes a line from any process of this user; the command line is
    // normalised and this has to be too, or the scheme guard is walked around.
    let Some(url) = normalise(&handed.url) else {
        return;
    };

    let source = linkunbound_shell::apps_seen::noted(&Current, &store(), handed.source(&Current));
    route(&ui, url, source);
}

/// The same for every link, however it got here: a rule answers it, or the person does.
pub fn route(ui: &Rc<Ui>, url: String, source: Option<Origin>) {
    if let Some(by_rule) = answered_by_rule(&url, source.as_ref()) {
        if lent::waits_for_the_notice(ui) {
            lent::after_the_notice(ui, by_rule);
            return;
        }
        if fire(&by_rule) {
            announce(ui, &by_rule.fired);
            return;
        }
    }
    pick(ui, url, source);
}

pub fn pick(ui: &Rc<Ui>, url: String, source: Option<Origin>) {
    // A link that only queued leaves the picker's settle alone: restarting it would have the
    // picker take the front back from wherever the person had just gone.
    let arrival = Arrival { url, source };
    if life::picker(|| present(&ui.picker, &ui.words.get(), &ui.shown, arrival)) {
        ui.watch_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::arrived;
    use crate::tests::headless_ui;
    use crate::{link_from, store};
    use linkunbound_core::{Claim, QUIT};
    use slint::ComponentHandle as _;

    #[test]
    fn the_word_to_quit_on_a_command_line_is_no_link() {
        let said = ["tabear".to_owned(), QUIT.to_owned()];
        assert_eq!(link_from(&said), None);
    }

    #[test]
    fn a_word_to_quit_lets_go_of_the_shortcut_and_shows_no_picker() {
        let ui = headless_ui();
        store().note_shortcut(&Claim::Held("Alt+Shift+L".to_owned()));
        assert_eq!(store().shortcut_held().as_deref(), Some("Alt+Shift+L"));
        arrived(QUIT.to_owned());
        assert_eq!(store().shortcut_held(), None);
        assert!(!ui.picker.window().is_visible());
    }
}

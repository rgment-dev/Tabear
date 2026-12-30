/// The class xterm.js puts on a terminal, and how those of its parts begin.
const XTERM: &str = "xterm";
/// What an app shows over a terminal, such as the card of a link, is inside it and is not it.
const OVER_IT: &str = "xterm-hover";
/// What it wears while the pointer is over a link of its own.
const ON_A_LINK: &str = "xterm-cursor-pointer";

/// Whether a click is on a terminal, by the classes of what lies there and of each thing that holds
/// it: the first that answers counts. The links of a terminal are painted, so no system tells their
/// address, only [that there is one](terminal_is_on_a_link). TaBear opens none: it hands the click
/// to the app as one with Ctrl, or ⌘ on a Mac, which sends the link to the default browser.
#[must_use]
pub fn is_terminal(classes: &[&str]) -> Option<bool> {
    if classes.contains(&OVER_IT) {
        return Some(false);
    }
    classes.contains(&XTERM).then_some(true)
}

/// Whether this is the terminal or a part of it, for whoever cannot wait to look at what holds it.
#[must_use]
pub fn belongs_to_terminal(classes: &[&str]) -> bool {
    classes.iter().any(|class| class.starts_with(XTERM))
}

/// Whether the terminal says that the pointer is over a link, by the classes of a part of it. The
/// path of a file counts as one too: nothing tells them apart.
#[must_use]
pub fn terminal_is_on_a_link(classes: &[&str]) -> bool {
    classes.contains(&ON_A_LINK)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(classes: &str) -> (Option<bool>, bool) {
        let classes: Vec<&str> = classes.split_whitespace().collect();
        (is_terminal(&classes), belongs_to_terminal(&classes))
    }

    #[test]
    fn a_terminal_is_told_by_a_whole_class_and_its_parts_by_how_theirs_begins() {
        for classes in ["xterm", "terminal xterm focus"] {
            assert_eq!(told(classes), (Some(true), true), "{classes}");
        }
        for classes in ["xterm-screen xterm-cursor-pointer", "xterm-container"] {
            assert_eq!(told(classes), (None, true), "{classes}");
        }
        for classes in ["", "terminal", "my-xterm", "XTERM"] {
            assert_eq!(told(classes), (None, false), "{classes}");
        }
    }

    #[test]
    fn a_terminal_says_when_the_pointer_is_over_a_link() {
        assert!(terminal_is_on_a_link(&["xterm-screen", ON_A_LINK]));
        assert!(!terminal_is_on_a_link(&["xterm-screen", "xterm"]));
    }

    #[test]
    fn what_an_app_shows_over_a_terminal_is_not_the_terminal() {
        assert_eq!(told("card xterm-hover").0, Some(false));
        assert_eq!(told("xterm xterm-hover").0, Some(false));
    }
}

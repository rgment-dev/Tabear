pub type Point = (i32, i32);

/// Where the button went down and when, by the clock of the mouse: milliseconds that start over.
#[derive(Clone, Copy)]
pub struct Down {
    pub at: Point,
    pub when: u32,
}

struct Held {
    down: Down,
    slack: Point,
    what: What,
}

enum What {
    Link {
        url: String,
        program: String,
    },
    /// Somewhere in a terminal the pointer says there is a link.
    Terminal,
    /// The second press of a double click, which opens nothing.
    Second {
        url: Option<String>,
    },
}

/// The click before, which opened a link. A terminal does not tell which.
struct Last {
    down: Down,
    slack: Point,
    url: Option<String>,
}

fn is_near(one: Point, other: Point, slack: Point) -> bool {
    one.0.abs_diff(other.0) <= slack.0.unsigned_abs()
        && one.1.abs_diff(other.1) <= slack.1.unsigned_abs()
}

/// A press kept from the app, until it proves to be a click or a drag.
#[derive(Default)]
pub struct Press {
    held: Option<Held>,
    last: Option<Last>,
}

pub enum Released {
    NotOurs,
    SecondOfADouble,
    Opens {
        url: String,
        program: String,
    },
    /// To be given to the app where the press began, as a click with Ctrl, or ⌘ on a Mac.
    HandsOver {
        at: Point,
    },
}

impl Press {
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Holds a press that comes so soon and so near after a click on a link that it is the second
    /// of a double one, whatever lies under it by now: what the first opened may have come up there.
    pub fn holds_a_second(&mut self, down: Down, double: u32) -> bool {
        self.held = self
            .last
            .as_ref()
            .filter(|last| {
                down.when.wrapping_sub(last.down.when) < double
                    && is_near(down.at, last.down.at, last.slack)
            })
            .map(|last| Held {
                down,
                slack: last.slack,
                what: What::Second {
                    url: last.url.clone(),
                },
            });
        self.is_held()
    }

    pub fn hold(&mut self, down: Down, slack: Point, url: String, program: String) {
        self.held = Some(Held {
            down,
            slack,
            what: What::Link { url, program },
        });
    }

    pub fn hold_in_terminal(&mut self, down: Down, slack: Point) {
        self.held = Some(Held {
            down,
            slack,
            what: What::Terminal,
        });
    }

    /// Where the press began, once it has moved too far to be a click. A second one never drags.
    pub fn dragged_to(&mut self, to: Point) -> Option<Point> {
        let held = self.held.as_ref()?;
        let drags = !held.is_second() && !is_near(to, held.down.at, held.slack);
        if drags { self.let_go() } else { None }
    }

    /// Where to give the press back. Nowhere for a second one: it would fall on what the first
    /// opened.
    pub fn let_go(&mut self) -> Option<Point> {
        let held = self.held.take()?;
        (!held.is_second()).then_some(held.down.at)
    }

    pub fn released(&mut self, double: u32) -> Released {
        let Some(Held { down, slack, what }) = self.held.take() else {
            return Released::NotOurs;
        };
        let url = match &what {
            What::Link { url, .. } => Some(url.clone()),
            What::Second { url } => url.clone(),
            What::Terminal => None,
        };
        let last = self.last.replace(Last { down, slack, url });
        match what {
            What::Second { .. } => Released::SecondOfADouble,
            What::Terminal => Released::HandsOver { at: down.at },
            What::Link { url, program } => {
                let again = last.is_some_and(|last| {
                    down.when.wrapping_sub(last.down.when) < double
                        && last.url.as_ref() == Some(&url)
                });
                if again {
                    Released::SecondOfADouble
                } else {
                    Released::Opens { url, program }
                }
            }
        }
    }
}

impl Held {
    fn is_second(&self) -> bool {
        matches!(self.what, What::Second { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOUBLE: u32 = 500;
    const AT: Point = (100, 100);

    fn held(url: &str) -> Press {
        let mut press = Press::default();
        hold(&mut press, url, 0);
        press
    }

    fn hold(press: &mut Press, url: &str, when: u32) {
        let down = Down { at: AT, when };
        press.hold(down, (4, 4), url.to_owned(), r"C:\Chat.exe".to_owned());
    }

    fn opened(when: u32) -> Press {
        let mut press = Press::default();
        hold(&mut press, "https://a.test/", when);
        assert!(matches!(press.released(DOUBLE), Released::Opens { .. }));
        press
    }

    #[test]
    fn a_release_with_nothing_held_is_the_apps() {
        let released = Press::default().released(DOUBLE);
        assert!(matches!(released, Released::NotOurs));
    }

    #[test]
    fn a_hand_that_shakes_still_clicks() {
        let mut press = held("https://a.test/");
        for to in [(104, 100), (96, 104), (100, 96), (100, 100)] {
            assert_eq!(press.dragged_to(to), None, "{to:?}");
        }
        let released = press.released(DOUBLE);
        assert!(matches!(
            released,
            Released::Opens { url, program }
                if url == "https://a.test/" && program == r"C:\Chat.exe"
        ));
        assert!(!press.is_held());
    }

    #[test]
    fn past_the_slack_either_way_it_is_a_drag_told_once_and_opens_nothing() {
        for to in [(105, 100), (95, 100), (100, 105), (100, 95)] {
            let mut press = held("https://a.test/");
            assert_eq!(press.dragged_to(to), Some((100, 100)), "{to:?}");
            assert_eq!(press.dragged_to((300, 300)), None);
            let released = press.released(DOUBLE);
            assert!(matches!(released, Released::NotOurs));
        }
    }

    #[test]
    fn a_double_click_opens_its_link_once() {
        let mut press = opened(1000);
        for (url, when, opens) in [
            ("https://a.test/", 1250, false),
            ("https://b.test/", 1300, true),
            ("https://b.test/", 1300 + DOUBLE, true),
        ] {
            hold(&mut press, url, when);
            let released = press.released(DOUBLE);
            assert_eq!(matches!(released, Released::Opens { .. }), opens, "{when}");
        }
    }

    #[test]
    fn a_second_press_in_time_and_in_place_is_held_whatever_lies_under_it() {
        for (at, after, is_second) in [
            (AT, 120, true),
            (AT, DOUBLE - 1, true),
            ((104, 96), 300, true),
            (AT, DOUBLE, false),
            ((105, 100), 300, false),
            ((100, 95), 300, false),
        ] {
            let mut press = opened(1000);
            let when = 1000 + after;
            let held = press.holds_a_second(Down { at, when }, DOUBLE);
            assert_eq!(held, is_second, "{at:?} after {after}");
            assert_eq!(press.is_held(), is_second);
            let released = press.released(DOUBLE);
            assert_eq!(matches!(released, Released::SecondOfADouble), is_second);
        }
    }

    #[test]
    fn there_is_no_second_press_without_a_link_opened_before() {
        let mut press = Press::default();
        assert!(!press.holds_a_second(Down { at: AT, when: 0 }, DOUBLE));
        let mut dragged = held("https://a.test/");
        dragged.dragged_to((300, 300));
        assert!(!dragged.holds_a_second(Down { at: AT, when: 10 }, DOUBLE));
    }

    #[test]
    fn a_third_press_goes_with_the_second_and_the_clock_may_start_over() {
        let start = u32::MAX - 100;
        let mut press = opened(start);
        for after in [300, 600] {
            let when = start.wrapping_add(after);
            assert!(press.holds_a_second(Down { at: AT, when }, DOUBLE));
            assert!(matches!(press.released(DOUBLE), Released::SecondOfADouble));
        }
    }

    #[test]
    fn a_second_press_never_becomes_a_drag() {
        let mut press = opened(0);
        assert!(press.holds_a_second(Down { at: AT, when: 200 }, DOUBLE));
        assert_eq!(press.dragged_to((300, 300)), None);
        assert!(matches!(press.released(DOUBLE), Released::SecondOfADouble));
    }

    #[test]
    fn letting_go_says_where_the_press_began_and_forgets_it() {
        let mut press = held("https://a.test/");
        assert_eq!(press.let_go(), Some((100, 100)));
        assert_eq!(press.let_go(), None);
    }

    #[test]
    fn a_second_press_let_go_of_is_given_back_nowhere() {
        let mut press = opened(0);
        assert!(press.holds_a_second(Down { at: AT, when: 200 }, DOUBLE));
        assert_eq!(press.let_go(), None);
        assert!(!press.is_held());
    }

    fn held_in_terminal(at: Point, when: u32) -> Press {
        let mut press = Press::default();
        press.hold_in_terminal(Down { at, when }, (4, 4));
        press
    }

    #[test]
    fn a_click_in_a_terminal_is_handed_over_once_where_it_began() {
        let mut press = held_in_terminal(AT, 1000);
        assert_eq!(press.dragged_to((103, 98)), None);
        let released = press.released(DOUBLE);
        assert!(matches!(released, Released::HandsOver { at: AT }));
        assert!(!press.is_held());

        let second = Down { at: AT, when: 1200 };
        assert!(press.holds_a_second(second, DOUBLE));
        assert!(matches!(press.released(DOUBLE), Released::SecondOfADouble));
    }

    #[test]
    fn a_drag_in_a_terminal_is_given_back_where_it_began() {
        let mut press = held_in_terminal(AT, 0);
        assert_eq!(press.dragged_to((105, 100)), Some(AT));
        assert!(matches!(press.released(DOUBLE), Released::NotOurs));
    }

    #[test]
    fn two_links_of_a_terminal_clicked_one_right_after_the_other_are_both_handed_over() {
        let mut press = held_in_terminal(AT, 1000);
        press.released(DOUBLE);
        let other = Down {
            at: (100, 160),
            when: 1200,
        };
        assert!(!press.holds_a_second(other, DOUBLE));
        press.hold_in_terminal(other, (4, 4));
        let released = press.released(DOUBLE);
        assert!(matches!(released, Released::HandsOver { at: (100, 160) }));
    }
}

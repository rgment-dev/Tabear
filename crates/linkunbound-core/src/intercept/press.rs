use std::time::{Duration, Instant};

pub type Point = (i32, i32);

struct Held {
    at: Point,
    slack: Point,
    url: String,
    program: String,
    is_second: bool,
}

impl Held {
    fn is_still_at(&self, to: Point) -> bool {
        to.0.abs_diff(self.at.0) <= self.slack.0.unsigned_abs()
            && to.1.abs_diff(self.at.1) <= self.slack.1.unsigned_abs()
    }
}

/// A press kept from the app, until it proves to be a click or a drag.
#[derive(Default)]
pub struct Press {
    held: Option<Held>,
    last: Option<(Instant, Held)>,
}

pub enum Released {
    NotOurs,
    SecondOfADouble,
    Opens { url: String, program: String },
}

impl Press {
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn hold(&mut self, at: Point, slack: Point, url: String, program: String) {
        self.held = Some(Held {
            at,
            slack,
            url,
            program,
            is_second: false,
        });
    }

    /// Where the press began, once it has moved too far to be a click.
    pub fn dragged_to(&mut self, to: Point) -> Option<Point> {
        if self.held.as_ref()?.is_still_at(to) {
            None
        } else {
            self.let_go()
        }
    }

    /// Holds this press too when it is the second of a double, by when and where the click before it
    /// was taken: what that one opened may be in front by now, so nothing else tells whose it is.
    pub fn hold_the_second(&mut self, at: Point, now: Instant, double: Duration) -> bool {
        let second = self
            .last
            .as_ref()
            .filter(|(when, last)| now.duration_since(*when) < double && last.is_still_at(at))
            .map(|(_, last)| Held {
                at,
                slack: last.slack,
                url: last.url.clone(),
                program: last.program.clone(),
                is_second: true,
            });
        let holds = second.is_some();
        if holds {
            self.held = second;
        }
        holds
    }

    pub fn let_go(&mut self) -> Option<Point> {
        self.held.take().map(|held| held.at)
    }

    pub fn released(&mut self, now: Instant, double: Duration) -> Released {
        let Some(held) = self.held.take() else {
            return Released::NotOurs;
        };
        let (url, program) = (held.url.clone(), held.program.clone());
        let is_second = held.is_second;
        let again = self
            .last
            .replace((now, held))
            .is_some_and(|(when, last)| now.duration_since(when) < double && last.url == url);
        if again || is_second {
            Released::SecondOfADouble
        } else {
            Released::Opens { url, program }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOUBLE: Duration = Duration::from_millis(500);

    fn held(url: &str) -> Press {
        let mut press = Press::default();
        hold(&mut press, url);
        press
    }

    fn hold(press: &mut Press, url: &str) {
        press.hold(
            (100, 100),
            (4, 4),
            url.to_owned(),
            r"C:\Chat.exe".to_owned(),
        );
    }

    #[test]
    fn a_release_with_nothing_held_is_the_apps() {
        let released = Press::default().released(Instant::now(), DOUBLE);
        assert!(matches!(released, Released::NotOurs));
    }

    #[test]
    fn a_hand_that_shakes_still_clicks() {
        let mut press = held("https://a.test/");
        for to in [(104, 100), (96, 104), (100, 96), (100, 100)] {
            assert_eq!(press.dragged_to(to), None, "{to:?}");
        }
        let released = press.released(Instant::now(), DOUBLE);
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
            let released = press.released(Instant::now(), DOUBLE);
            assert!(matches!(released, Released::NotOurs));
        }
    }

    #[test]
    fn a_double_click_opens_its_link_once() {
        let start = Instant::now();
        let mut press = held("https://a.test/");
        assert!(matches!(
            press.released(start, DOUBLE),
            Released::Opens { .. }
        ));
        hold(&mut press, "https://a.test/");
        let soon = start + DOUBLE / 2;
        assert!(matches!(
            press.released(soon, DOUBLE),
            Released::SecondOfADouble
        ));
        hold(&mut press, "https://b.test/");
        assert!(matches!(
            press.released(soon, DOUBLE),
            Released::Opens { .. }
        ));
        hold(&mut press, "https://b.test/");
        assert!(matches!(
            press.released(soon + DOUBLE, DOUBLE),
            Released::Opens { .. }
        ));
    }

    #[test]
    fn a_press_right_after_and_in_the_same_place_is_the_second_of_a_double() {
        let start = Instant::now();
        let soon = start + DOUBLE / 2;
        let mut press = held("https://a.test/");
        assert!(!press.hold_the_second((100, 100), soon, DOUBLE), "none yet");
        let _ = press.released(start, DOUBLE);
        assert!(!press.hold_the_second((105, 100), soon, DOUBLE));
        assert!(!press.hold_the_second((100, 100), start + DOUBLE, DOUBLE));
        assert!(!press.is_held());
        assert!(press.hold_the_second((104, 96), soon, DOUBLE));
        assert_eq!(press.let_go(), Some((104, 96)));
    }

    #[test]
    fn the_second_of_a_double_opens_nothing_however_long_it_is_held() {
        let start = Instant::now();
        let mut press = held("https://a.test/");
        let _ = press.released(start, DOUBLE);
        assert!(press.hold_the_second((100, 100), start + DOUBLE / 2, DOUBLE));
        assert!(matches!(
            press.released(start + DOUBLE * 3, DOUBLE),
            Released::SecondOfADouble
        ));
        hold(&mut press, "https://a.test/");
        assert!(matches!(
            press.released(start + DOUBLE * 5, DOUBLE),
            Released::Opens { .. }
        ));
    }

    #[test]
    fn letting_go_says_where_the_press_began_and_forgets_it() {
        let mut press = held("https://a.test/");
        assert_eq!(press.let_go(), Some((100, 100)));
        assert_eq!(press.let_go(), None);
    }
}

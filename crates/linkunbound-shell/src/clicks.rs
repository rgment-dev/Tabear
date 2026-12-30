use linkunbound_core::intercept::Watched;

use crate::platform::{Caught, Clicks};

/// The apps the person turned on, and the hold on their clicks while it is not paused.
pub struct Taking<S: Clicks> {
    apps: Watched,
    paused: bool,
    catching: Option<S::Catching>,
}

impl<S: Clicks> Default for Taking<S> {
    fn default() -> Self {
        Self {
            apps: Watched::default(),
            paused: false,
            catching: None,
        }
    }
}

impl<S: Clicks> Taking<S> {
    /// The same apps again leave the hold as it is; other ones start it anew.
    pub fn follow(&mut self, system: &S, apps: Watched, heard: impl Fn(Caught) + Send + 'static) {
        if apps != self.apps {
            self.apps = apps;
            self.hold(system, heard);
        }
    }

    /// The permission may come or go with nothing else changing. Whether that made a difference.
    pub fn hold_again(&mut self, system: &S, heard: impl Fn(Caught) + Send + 'static) -> bool {
        let holds = |catching| system.holds(catching);
        if self.paused || self.apps.is_empty() || self.catching.as_ref().is_some_and(holds) {
            return false;
        }
        let held = self.catching.is_some();
        self.hold(system, heard);
        held != self.catching.is_some()
    }

    pub fn pause_or_go_on(&mut self, system: &S, heard: impl Fn(Caught) + Send + 'static) {
        self.paused = !self.paused;
        self.hold(system, heard);
    }

    pub fn go_on(&mut self, system: &S, heard: impl Fn(Caught) + Send + 'static) {
        if self.paused {
            self.pause_or_go_on(system, heard);
        }
    }

    /// Whether it is paused, or nothing while there is nothing to pause.
    #[must_use]
    pub fn paused(&self) -> Option<bool> {
        let held = self.catching.is_some() || self.paused;
        (held && !self.apps.is_empty()).then_some(self.paused)
    }

    pub fn let_go(&mut self) {
        self.catching = None;
    }

    fn hold(&mut self, system: &S, heard: impl Fn(Caught) + Send + 'static) {
        // Before the next one starts: two at once would both answer the same click.
        self.let_go();
        if !self.paused && !self.apps.is_empty() {
            self.catching = system.catch(&self.apps, heard);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Taking;
    use crate::platform::fake::{MacLike, OtherLike, System, WindowsLike};
    use linkunbound_core::intercept::{
        Catalogue, Chosen, Custom, Links, Os, Program, Watched, bundled, watched,
    };

    fn apps(names: &[&str]) -> Watched {
        let os = Os::here().expect("a system TaBear knows");
        let customs = names.iter().map(|name| Custom {
            id: format!("custom:{name}"),
            name: (*name).to_owned(),
            on: true,
            program: Program::named(name, os).expect("a program"),
            ui_origins: vec![format!("https://{name}.test")],
            links: Links::All,
        });
        let chosen = Chosen {
            on: true,
            customs: customs.collect(),
            ..Chosen::default()
        };
        let found = watched(&Catalogue::default(), &chosen, &[]);
        assert_eq!(found.apps().len(), names.len());
        found
    }

    #[test]
    fn as_it_comes_nothing_is_held_and_there_is_nothing_to_pause() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(
            &windows,
            watched(bundled(), &Chosen::default(), &[]),
            |_| {},
        );
        assert!(windows.catching().is_empty());
        assert_eq!(taking.paused(), None);
    }

    #[test]
    fn the_same_apps_keep_the_hold_and_other_ones_start_it_anew() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        assert_eq!(windows.catching(), [["com.chat"]]);
        taking.follow(&windows, apps(&["com.chat", "com.notes"]), |_| {});
        assert_eq!(windows.catching().len(), 2);
        assert_eq!(windows.holds_on_the_clicks(), 1, "never two at once");
        taking.follow(&windows, Watched::default(), |_| {});
        assert_eq!(windows.holds_on_the_clicks(), 0);
        assert_eq!(windows.catching().len(), 2, "nothing is asked for no app");
    }

    #[test]
    fn a_pause_lets_go_and_outlives_a_change_of_apps() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        assert_eq!(taking.paused(), Some(false));
        taking.pause_or_go_on(&windows, |_| {});
        assert_eq!(taking.paused(), Some(true));
        assert_eq!(windows.holds_on_the_clicks(), 0);
        taking.follow(&windows, apps(&["com.notes"]), |_| {});
        assert_eq!(windows.holds_on_the_clicks(), 0);
        taking.pause_or_go_on(&windows, |_| {});
        assert_eq!(windows.holds_on_the_clicks(), 1);
        assert_eq!(
            windows.catching().last().map(Vec::as_slice),
            Some(["com.notes".to_owned()].as_slice())
        );
    }

    #[test]
    fn a_permission_taken_away_and_given_back_is_noticed_with_nothing_else_changing() {
        let mac = System::<MacLike>::new();
        let mut taking = Taking::default();
        taking.follow(&mac, apps(&["com.chat"]), |_| {});
        assert!(!taking.hold_again(&mac, |_| {}), "still not allowed");
        assert_eq!(taking.paused(), None);

        mac.allow_catching(true);
        assert!(taking.hold_again(&mac, |_| {}));
        assert_eq!(taking.paused(), Some(false));
        let asked = mac.catching().len();
        assert!(!taking.hold_again(&mac, |_| {}));
        assert_eq!(mac.catching().len(), asked, "a good hold is left alone");

        mac.allow_catching(false);
        assert!(taking.hold_again(&mac, |_| {}));
        assert_eq!(mac.holds_on_the_clicks(), 0);
        assert_eq!(taking.paused(), None);
    }

    #[test]
    fn a_pause_and_no_app_at_all_ask_for_nothing_again() {
        let mac = System::<MacLike>::new().catching_clicks();
        let mut taking = Taking::default();
        assert!(!taking.hold_again(&mac, |_| {}));
        taking.follow(&mac, apps(&["com.chat"]), |_| {});
        taking.pause_or_go_on(&mac, |_| {});
        let asked = mac.catching().len();
        assert!(!taking.hold_again(&mac, |_| {}));
        assert_eq!(mac.catching().len(), asked);
    }

    #[test]
    fn going_on_lifts_a_pause_and_holds_again() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        taking.pause_or_go_on(&windows, |_| {});
        taking.go_on(&windows, |_| {});
        assert_eq!(taking.paused(), Some(false));
        assert_eq!(windows.holds_on_the_clicks(), 1);
    }

    #[test]
    fn going_on_with_no_pause_changes_nothing() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        taking.go_on(&windows, |_| {});
        assert_eq!(taking.paused(), Some(false));
        assert_eq!(windows.catching().len(), 1);
        assert_eq!(windows.holds_on_the_clicks(), 1);
    }

    #[test]
    fn going_on_lifts_a_pause_even_with_no_app_on() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        taking.pause_or_go_on(&windows, |_| {});
        taking.follow(&windows, Watched::default(), |_| {});
        taking.go_on(&windows, |_| {});
        assert_eq!(windows.holds_on_the_clicks(), 0);
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        assert_eq!(taking.paused(), Some(false));
        assert_eq!(windows.holds_on_the_clicks(), 1);
    }

    #[test]
    fn leaving_lets_go() {
        let windows = System::<WindowsLike>::new().catching_clicks();
        let mut taking = Taking::default();
        taking.follow(&windows, apps(&["com.chat"]), |_| {});
        taking.let_go();
        assert_eq!(windows.holds_on_the_clicks(), 0);
    }

    #[test]
    fn a_system_that_cannot_hold_a_click_holds_none() {
        let elsewhere = System::<OtherLike>::new();
        let mut taking = Taking::default();
        taking.follow(&elsewhere, apps(&["com.chat"]), |_| {});
        assert_eq!(elsewhere.holds_on_the_clicks(), 0);
        assert_eq!(taking.paused(), None);
    }
}

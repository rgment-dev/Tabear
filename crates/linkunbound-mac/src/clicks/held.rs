//! The hold on the mouse is there only while an app the person turned on is open.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use linkunbound_core::intercept::Watched;

use super::Heard;
use super::eyes::is_trusted;
use super::open::is_open;
use super::tap::{Hold, hold};
use crate::native::{WatchingApps, watch_apps};

enum Now<H> {
    NobodyOpen,
    Held(H),
    Refused,
}

struct WhileOpen<H> {
    now: RefCell<Now<H>>,
    hold: Box<dyn Fn() -> Option<H>>,
}

impl<H> WhileOpen<H> {
    fn new(hold: impl Fn() -> Option<H> + 'static) -> Self {
        Self {
            now: RefCell::new(Now::NobodyOpen),
            hold: Box::new(hold),
        }
    }

    fn look(&self, is_open: bool) {
        let Ok(mut now) = self.now.try_borrow_mut() else {
            return;
        };
        match (&*now, is_open) {
            (Now::NobodyOpen, true) => *now = (self.hold)().map_or(Now::Refused, Now::Held),
            (Now::Held(_) | Now::Refused, false) => *now = Now::NobodyOpen,
            _ => {}
        }
    }

    fn is_well(&self, holds: impl Fn(&H) -> bool, may_hold: impl Fn() -> bool) -> bool {
        match &*self.now.borrow() {
            Now::NobodyOpen => may_hold(),
            Now::Held(hold) => holds(hold),
            Now::Refused => false,
        }
    }
}

/// Everything is let go of when this is dropped: the watch on the apps, the tap and its threads.
pub struct Catching {
    _watching: WatchingApps,
    clicks: Rc<WhileOpen<Hold>>,
}

impl Catching {
    /// Not any more once the person takes the permission back.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.clicks.is_well(Hold::holds, is_trusted)
    }
}

/// Nothing starts with no app to watch, nor without the permission; it is never asked for here.
/// On the main thread, which is where macOS tells of the apps.
#[must_use]
pub fn catch(watched: Watched, heard: impl Fn(Heard) + Send + 'static) -> Option<Catching> {
    if watched.is_empty() || !is_trusted() {
        return None;
    }
    let heard = Arc::new(Mutex::new(heard));
    let clicks = Rc::new(WhileOpen::new({
        let watched = watched.clone();
        move || {
            let heard = Arc::clone(&heard);
            hold(watched.clone(), move |what| {
                if let Ok(heard) = heard.lock() {
                    heard(what);
                }
            })
        }
    }));
    let look = {
        let clicks = Rc::clone(&clicks);
        move || clicks.look(is_open(&watched))
    };
    look();
    let catching = Catching {
        _watching: watch_apps(look),
        clicks,
    };
    catching.holds().then_some(catching)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use linkunbound_core::intercept::Watched;

    use super::{WhileOpen, catch};

    fn counted(allowed: &Rc<Cell<bool>>) -> (WhileOpen<Rc<()>>, Rc<()>) {
        let hold = Rc::new(());
        let (given, allowed) = (Rc::clone(&hold), Rc::clone(allowed));
        let clicks = WhileOpen::new(move || allowed.get().then(|| Rc::clone(&given)));
        (clicks, hold)
    }

    #[test]
    fn the_mouse_is_held_from_the_first_app_that_opens_to_the_last_that_closes() {
        let (clicks, hold) = counted(&Rc::new(Cell::new(true)));
        let holds = || Rc::strong_count(&hold) - 2;
        assert_eq!(holds(), 0);
        for (is_open, expected) in [
            (false, 0),
            (true, 1),
            (true, 1),
            (false, 0),
            (false, 0),
            (true, 1),
        ] {
            clicks.look(is_open);
            assert_eq!(holds(), expected);
        }
        drop(clicks);
        assert_eq!(Rc::strong_count(&hold), 1);
    }

    #[test]
    fn it_is_well_while_it_waits_for_an_app_if_the_permission_is_there() {
        let allowed = Rc::new(Cell::new(true));
        let (clicks, _hold) = counted(&allowed);
        let well = |held: bool, may_hold: bool| clicks.is_well(|_| held, || may_hold);
        assert!(well(false, true));
        assert!(!well(true, false));

        clicks.look(true);
        assert!(well(true, false));
        assert!(!well(false, true));

        clicks.look(false);
        allowed.set(false);
        clicks.look(true);
        assert!(!well(true, true), "macOS refused it");
        clicks.look(false);
        assert!(well(false, true));
    }

    #[test]
    fn nothing_is_caught_with_no_app_to_watch() {
        assert!(catch(Watched::default(), |_| {}).is_none());
    }
}

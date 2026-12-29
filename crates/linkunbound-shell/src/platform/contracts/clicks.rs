use linkunbound_core::Origin;
use linkunbound_core::intercept::{App, Watched};

/// Never `Debug`: the address must not find its way into a log or a panic message.
pub enum Caught {
    Link {
        url: String,
        program: String,
    },
    /// It left too many clicks in a row without an answer, and opens its own links again.
    LetGo {
        app: App,
    },
}

pub trait Clicks {
    /// Dropping it lets go of everything that was watching.
    type Catching;

    /// Nothing starts with no app to watch, nor where the system cannot hold a click back.
    /// `heard` is called from a thread of its own, on which the mouse waits.
    fn catch(
        &self,
        apps: &Watched,
        heard: impl Fn(Caught) + Send + 'static,
    ) -> Option<Self::Catching>;

    /// Not once the system took it away, as macOS does with the permission.
    fn holds(&self, _catching: &Self::Catching) -> bool {
        true
    }

    /// Asked before what the click opens is shown: whoever holds a click back answers for it.
    fn answer_for_the_click(&self) {}

    fn app_at(&self, program: &str) -> Option<Origin>;
}

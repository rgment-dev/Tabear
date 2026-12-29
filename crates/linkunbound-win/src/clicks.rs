//! A click on a link in an app the person turned on, caught before the app hears of it.

mod hook;
mod open;
mod patience;
mod press;

pub use hook::{Catching, answer_for_the_click, catch};
pub use open::{OpenApp, Unread, open_apps, pages_of};

use linkunbound_core::intercept::App;

/// Never `Debug`: the address must not find its way into a log or a panic message.
pub enum Heard {
    Link { url: String, program: String },
    LetGo { app: App },
}

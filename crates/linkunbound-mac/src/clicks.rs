//! A click on a link in an app the person turned on, caught before the app hears of it.

mod eyes;
mod held;
mod open;
mod page;
mod tap;

pub use eyes::ask_to_be_trusted;
pub use held::{Catching, catch};
pub use open::{OpenApp, Unread, open_apps, pages_of};
pub use tap::may_look;

use linkunbound_core::intercept::App;

/// Never `Debug`: the address must not find its way into a log or a panic message.
pub enum Heard {
    Link { url: String, bundle_id: String },
    LetGo { app: App },
}

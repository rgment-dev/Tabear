//! A click on a link in an app the person turned on, caught before the app hears of it.

mod eyes;
mod page;
mod tap;
mod waking;

pub use eyes::{ask_to_be_trusted, is_trusted};
pub use tap::{Catching, catch};

use linkunbound_core::intercept::App;

/// Never `Debug`: the address must not find its way into a log or a panic message.
pub enum Heard {
    Link { url: String, bundle_id: String },
    LetGo { app: App },
}

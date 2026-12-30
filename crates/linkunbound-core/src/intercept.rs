//! «Intercept links»: the apps whose clicks TaBear looks at, and which of their links it takes.
//! Off until the person turns it on, and never in an app they did not mark.

mod barred;
mod catalogue;
mod chosen;
mod edits;
mod links;
mod patience;
mod press;
mod program;
mod reach;
mod terminal;
mod watched;

pub use barred::barred;
pub use catalogue::{Catalogue, CatalogueError, Listed, bundled};
pub use chosen::{Chosen, Custom, FILE, Standing, UNREAD};
pub use edits::{Draft, Refused};
pub use links::Links;
pub use patience::Patience;
pub use press::{Down, Point, Press, Released};
pub use program::{LinuxApp, MacApp, Os, Program, Running, WindowsApp};
pub use reach::{Click, LinkKind, Reach, interface_of};
pub use terminal::{belongs_to_terminal, is_terminal, terminal_is_on_a_link};
pub use watched::{App, Watched, watched};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod editing;

#[cfg(test)]
mod local;

use std::sync::mpsc::Sender;

use linkunbound_core::Strings;

/// The app icon in colour, as the taskbar shows what it is handed.
pub const COLOUR: &[u8] = include_bytes!("../../../../../app/src-tauri/icons/32x32.png");

/// The glyph in one ink, for a menu bar that recolours a template from its alpha alone.
pub const MENU_BAR_TEMPLATE: &[u8] =
    include_bytes!("../../../../../app/src-tauri/icons/menubar-template-32.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Settings,
    PauseClicks,
    Quit,
}

pub trait Tray {
    const TEMPLATE: bool;

    type Host: TrayHost;

    fn drawing(&self) -> &'static [u8] {
        COLOUR
    }

    /// None where the system shows no tray: the resident runs on, reached from its settings.
    fn host(&self, words: &Strings) -> Option<Self::Host>;
}

pub trait TrayHost {
    /// The host comes with no icon on screen: a hidden one must not flash at start.
    fn show(&self, visible: bool);

    fn relabel(&self, words: &Strings);

    fn drain(&self, asks: &Sender<Asked>);

    /// Whether the clicks are paused, or nothing while none is being caught and the entry goes.
    fn offer_the_pause(&self, _paused: Option<bool>) {}
}

pub enum NoTray {}

impl TrayHost for NoTray {
    fn show(&self, _visible: bool) {
        match *self {}
    }

    fn relabel(&self, _words: &Strings) {
        match *self {}
    }

    fn drain(&self, _asks: &Sender<Asked>) {
        match *self {}
    }
}

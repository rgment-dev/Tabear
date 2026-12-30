use std::cell::{Cell, RefCell};
use std::sync::mpsc::Sender;

use linkunbound_core::Strings;
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconAttributes, TrayIconEvent};

use crate::platform::tray_events::{artwork, forward};
use crate::platform::{Asked, TrayHost};

pub struct TrayIconHost {
    /// Made the first time it shows and kept from then on: Windows would take another one for a
    /// new icon and forget where the person had put it.
    icon: RefCell<Option<TrayIcon>>,
    drawing: &'static [u8],
    template: bool,
    menu: Menu,
    settings: MenuItem,
    pause: CheckMenuItem,
    offered: Cell<bool>,
    quit: MenuItem,
}

impl TrayIconHost {
    pub fn install(words: &Strings, drawing: &'static [u8], template: bool) -> Option<Self> {
        let settings = MenuItem::new(words.tray_settings, true, None);
        let quit = MenuItem::new(words.tray_quit, true, None);
        let pause = CheckMenuItem::new(words.tray_pause_clicks, true, false, None);
        let separator = PredefinedMenuItem::separator();
        let menu = Menu::new();
        menu.append_items(&[&settings, &separator, &quit]).ok()?;

        Some(Self {
            icon: RefCell::new(None),
            drawing,
            template,
            menu,
            settings,
            pause,
            offered: Cell::new(false),
            quit,
        })
    }

    fn put_up(&self) -> Option<TrayIcon> {
        TrayIcon::new(TrayIconAttributes {
            menu: Some(Box::new(self.menu.clone())),
            tooltip: Some(linkunbound_core::APP_NAME.into()),
            icon: Some(artwork(self.drawing)?),
            icon_is_template: self.template,
            menu_on_left_click: false,
            ..Default::default()
        })
        .ok()
    }
}

impl TrayHost for TrayIconHost {
    fn show(&self, visible: bool) {
        let mut icon = self.icon.borrow_mut();
        match icon.as_ref() {
            Some(icon) => {
                let _ = icon.set_visible(visible);
            }
            None if visible => *icon = self.put_up(),
            None => {}
        }
    }

    fn relabel(&self, words: &Strings) {
        self.settings.set_text(words.tray_settings);
        self.pause.set_text(words.tray_pause_clicks);
        self.quit.set_text(words.tray_quit);
    }

    fn drain(&self, asks: &Sender<Asked>) {
        forward(
            std::iter::from_fn(|| MenuEvent::receiver().try_recv().ok().map(|event| event.id)),
            std::iter::from_fn(|| TrayIconEvent::receiver().try_recv().ok()),
            (self.settings.id(), self.pause.id(), self.quit.id()),
            asks,
        );
    }

    fn offer_the_pause(&self, paused: Option<bool>) {
        if paused.is_some() != self.offered.get() {
            let changed = if paused.is_some() {
                self.menu.insert(&self.pause, 1)
            } else {
                self.menu.remove(&self.pause)
            };
            self.offered.set(self.offered.get() != changed.is_ok());
        }
        self.pause.set_checked(paused == Some(true));
    }
}

// Windows only: a Mac makes its menus on the main thread, which no test runs on.
#[cfg(all(test, windows))]
mod tests {
    use super::TrayIconHost;
    use crate::platform::{Current, Tray as _, TrayHost as _};
    use linkunbound_core::Language;

    #[test]
    fn a_host_puts_no_icon_up_until_it_is_told_to_show_one() {
        let words = Language::of_code("en").expect("en is embedded").strings();
        let host = TrayIconHost::install(&words, Current.drawing(), false).expect("a menu");
        assert!(host.icon.borrow().is_none());
        host.show(false);
        host.relabel(&words);
        assert!(host.icon.borrow().is_none());
    }
}

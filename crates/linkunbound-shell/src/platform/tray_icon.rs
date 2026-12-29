use std::cell::Cell;
use std::sync::mpsc::Sender;

use linkunbound_core::Strings;
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconAttributes, TrayIconEvent};

use crate::platform::tray_events::{artwork, forward};
use crate::platform::{Asked, TrayHost};

pub struct TrayIconHost {
    icon: TrayIcon,
    menu: Menu,
    settings: MenuItem,
    pause: CheckMenuItem,
    offered: Cell<bool>,
    quit: MenuItem,
}

impl TrayIconHost {
    pub fn install(words: &Strings, drawing: &[u8], template: bool) -> Option<Self> {
        let settings = MenuItem::new(words.tray_settings, true, None);
        let quit = MenuItem::new(words.tray_quit, true, None);
        let pause = CheckMenuItem::new(words.tray_pause_clicks, true, false, None);
        let separator = PredefinedMenuItem::separator();
        let menu = Menu::new();
        menu.append_items(&[&settings, &separator, &quit]).ok()?;

        let icon = TrayIcon::new(TrayIconAttributes {
            menu: Some(Box::new(menu.clone())),
            tooltip: Some(linkunbound_core::APP_NAME.into()),
            icon: Some(artwork(drawing)?),
            icon_is_template: template,
            menu_on_left_click: false,
            ..Default::default()
        })
        .ok()?;

        Some(Self {
            icon,
            menu,
            settings,
            pause,
            offered: Cell::new(false),
            quit,
        })
    }
}

impl TrayHost for TrayIconHost {
    fn show(&self, visible: bool) {
        let _ = self.icon.set_visible(visible);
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

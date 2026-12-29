use std::sync::mpsc::Sender;

use tray_icon::{Icon, TrayIconEvent};

use crate::platform::Asked;
use crate::tray::image_from_png;

pub(super) fn artwork(drawing: &[u8]) -> Option<Icon> {
    let decoded = image_from_png(drawing)?;
    Icon::from_rgba(decoded.2, decoded.0, decoded.1).ok()
}

/// The entries of the menu: settings, the pause and the way out.
type Entries<'a> = (&'a muda::MenuId, &'a muda::MenuId, &'a muda::MenuId);

fn asked_of(chosen: &muda::MenuId, (settings, pause, quit): Entries) -> Option<Asked> {
    if chosen == settings {
        Some(Asked::Settings)
    } else if chosen == pause {
        Some(Asked::PauseClicks)
    } else if chosen == quit {
        Some(Asked::Quit)
    } else {
        None
    }
}

fn opens_settings(event: &TrayIconEvent) -> bool {
    matches!(
        event,
        TrayIconEvent::Click {
            button: tray_icon::MouseButton::Left,
            button_state: tray_icon::MouseButtonState::Up,
            ..
        }
    )
}

/// A left click means the same as the menu entry, so both drain together.
pub(super) fn forward(
    chosen: impl IntoIterator<Item = muda::MenuId>,
    clicks: impl IntoIterator<Item = TrayIconEvent>,
    entries: Entries,
    asks: &Sender<Asked>,
) {
    for id in chosen {
        if let Some(asked) = asked_of(&id, entries)
            && asks.send(asked).is_err()
        {
            return;
        }
    }
    for event in clicks {
        if opens_settings(&event) && asks.send(Asked::Settings).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, artwork, asked_of, forward};
    use crate::platform::{COLOUR, MENU_BAR_TEMPLATE};
    use std::sync::mpsc::channel;
    use tray_icon::{MouseButton, MouseButtonState, Rect, TrayIconEvent, TrayIconId};

    fn click(button: MouseButton, button_state: MouseButtonState) -> TrayIconEvent {
        TrayIconEvent::Click {
            id: TrayIconId::new("tabear"),
            position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0),
            rect: Rect::default(),
            button,
            button_state,
        }
    }

    fn ids() -> (muda::MenuId, muda::MenuId, muda::MenuId) {
        let id = muda::MenuId::new;
        (id("settings"), id("pause"), id("quit"))
    }

    #[test]
    fn both_drawings_become_an_icon() {
        assert!(artwork(COLOUR).is_some());
        assert!(artwork(MENU_BAR_TEMPLATE).is_some());
        assert!(artwork(b"not a png").is_none());
    }

    #[test]
    fn the_menu_and_a_left_click_ask_in_the_order_they_came() {
        let (settings, pause, quit) = ids();
        let (asks, heard) = channel();
        forward(
            [
                muda::MenuId::new("stranger"),
                quit.clone(),
                pause.clone(),
                settings.clone(),
            ],
            [
                click(MouseButton::Left, MouseButtonState::Down),
                click(MouseButton::Right, MouseButtonState::Up),
                click(MouseButton::Left, MouseButtonState::Up),
                TrayIconEvent::Enter {
                    id: TrayIconId::new("tabear"),
                    position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0),
                    rect: Rect::default(),
                },
            ],
            (&settings, &pause, &quit),
            &asks,
        );
        drop(asks);
        assert_eq!(
            heard.iter().collect::<Vec<_>>(),
            [
                Asked::Quit,
                Asked::PauseClicks,
                Asked::Settings,
                Asked::Settings
            ]
        );
    }

    #[test]
    fn nobody_listening_stops_the_draining_at_once() {
        let (settings, pause, quit) = ids();
        let (asks, heard) = channel();
        drop(heard);
        let mut menu_left = 0;
        let mut clicks_left = 0;
        forward(
            std::iter::from_fn(|| {
                menu_left += 1;
                (menu_left < 3).then(|| settings.clone())
            }),
            std::iter::from_fn(|| {
                clicks_left += 1;
                None
            }),
            (&settings, &pause, &quit),
            &asks,
        );
        assert_eq!((menu_left, clicks_left), (1, 0));

        let mut clicked = 0;
        forward(
            [],
            std::iter::from_fn(|| {
                clicked += 1;
                (clicked < 3).then(|| click(MouseButton::Left, MouseButtonState::Up))
            }),
            (&settings, &pause, &quit),
            &asks,
        );
        assert_eq!(clicked, 1);
    }

    #[test]
    fn a_menu_entry_is_told_from_the_other_and_from_a_stranger() {
        let (settings, pause, quit) = ids();
        let entries = (&settings, &pause, &quit);
        let other = muda::MenuId::new("other");
        assert_eq!(asked_of(&settings, entries), Some(Asked::Settings));
        assert_eq!(asked_of(&pause, entries), Some(Asked::PauseClicks));
        assert_eq!(asked_of(&quit, entries), Some(Asked::Quit));
        assert_eq!(asked_of(&other, entries), None);
    }
}

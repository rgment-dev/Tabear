use crate::platform::{AppLifecycle, Current};
use linkunbound_core::update;
use tauri::{AppHandle, Runtime};

impl AppLifecycle for Current {
    /// A debug build borrows the terminal that started it; the data comes home before it is read.
    fn before_the_window(&self) {
        #[cfg(debug_assertions)]
        linkunbound_win::attach_parent_console();
        linkunbound_win::bring_the_data_home();
        std::thread::spawn(linkunbound_win::tuck_the_home);
    }

    /// The Start menu opens settings, not the resident: after an exit nothing else brings it
    /// back. One already running sends this copy away without a word.
    fn started<R: Runtime>(&self, _app: &AppHandle<R>, errand: bool) {
        if !errand
            && !installing()
            && let Ok(here) = std::env::current_exe()
        {
            let _ = linkunbound_core::spawn_and_forget(
                std::process::Command::new(linkunbound_core::link_handler(&here))
                    .arg(linkunbound_core::HUSHED),
            );
        }
    }
}

/// A resident started meanwhile would hold the very file the installer replaces.
fn installing() -> bool {
    let dir = crate::folders::own_dir();
    update::progress(&dir).is_some_and(|one| update::under_way_for(&dir, &one.version))
}

#[cfg(test)]
mod tests {
    use super::installing;
    use crate::platform::fake::{self, WindowsLike};
    use crate::platform::{AppLifecycle, Current};
    use linkunbound_core::update;

    fn answers<C: AppLifecycle>() {}

    #[test]
    fn an_install_is_only_waited_for_while_it_is_alive() {
        let dir = crate::folders::own_dir();
        assert!(!installing());
        update::tell(
            &dir,
            &update::Progress {
                version: "2.0.1".to_owned(),
                stage: "installing".to_owned(),
                far: 100,
            },
        );
        assert!(installing());
        update::fail(&dir, "2.0.1");
        assert!(!installing());
    }

    #[test]
    fn windows_lends_the_console_on_the_same_surface_as_its_double() {
        answers::<Current>();
        answers::<fake::System<WindowsLike>>();
    }
}

use linkunbound_core::intercept::Program;

use crate::platform::{AppWindows, Current, OpenApp, Unread};

const ACCESSIBILITY: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

impl AppWindows for Current {
    fn installed(&self, app: &Program) -> Option<String> {
        let Program::Macos(app) = app else {
            return None;
        };
        linkunbound_mac::app_path(&app.bundle_id)
    }

    fn open_apps(&self) -> Vec<OpenApp> {
        linkunbound_mac::open_apps()
            .into_iter()
            .map(|app| OpenApp {
                name: app.name,
                program: app.bundle_id,
            })
            .collect()
    }

    fn pages_of(&self, program: &str) -> Result<Vec<String>, Unread> {
        linkunbound_mac::pages_of(program).map_err(|why| match why {
            linkunbound_mac::Unread::NotAllowed => Unread::NotAllowed,
            linkunbound_mac::Unread::Closed => Unread::Closed,
            linkunbound_mac::Unread::NoPage => Unread::NoPage,
        })
    }

    fn may_look(&self) -> bool {
        linkunbound_mac::may_look()
    }

    fn ask_to_look(&self) {
        let _ = linkunbound_mac::ask_to_be_trusted();
    }

    fn open_permission(&self) -> Result<(), String> {
        super::open_system_settings(ACCESSIBILITY)
    }
}

#[cfg(test)]
mod tests {
    use linkunbound_core::intercept::{Os, Program};

    use crate::platform::{AppWindows, Current};

    #[test]
    fn an_app_of_the_system_is_found_where_it_lives_and_one_nobody_has_is_not_installed() {
        let named = |id: &str| Program::named(id, Os::Macos).unwrap();
        let found = Current.installed(&named("com.apple.Terminal")).unwrap();
        assert!(found.ends_with("Terminal.app"), "{found}");
        assert_eq!(Current.installed(&named("invalid.tabear.nobody")), None);
        let elsewhere = Program::named("terminal.exe", Os::Windows).unwrap();
        assert_eq!(Current.installed(&elsewhere), None);
    }
}

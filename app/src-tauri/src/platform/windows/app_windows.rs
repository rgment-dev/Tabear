use std::path::Path;

use linkunbound_core::intercept::Program;
use linkunbound_win::clicks;
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use crate::platform::{AppWindows, Current, OpenApp, Unread};

impl AppWindows for Current {
    /// Only a packaged app says where it is without being looked for all over the disk.
    fn installed(&self, app: &Program) -> Option<String> {
        let Program::Windows(app) = app else {
            return None;
        };
        let folder = folder_of(app.package_family.as_deref()?)?;
        Some(Path::new(&folder).join(&app.exe).display().to_string())
    }

    fn open_apps(&self) -> Vec<OpenApp> {
        clicks::open_apps()
            .into_iter()
            .map(|app| OpenApp {
                name: app.name,
                program: app.program,
            })
            .collect()
    }

    fn pages_of(&self, program: &str) -> Result<Vec<String>, Unread> {
        clicks::pages_of(program).map_err(|why| match why {
            clicks::Unread::Closed => Unread::Closed,
            clicks::Unread::Elevated => Unread::Elevated,
            clicks::Unread::NoPage => Unread::NoPage,
        })
    }
}

fn folder_of(family: &str) -> Option<String> {
    let this_user = HSTRING::new();
    PackageManager::new()
        .ok()?
        .FindPackagesByUserSecurityIdPackageFamilyName(&this_user, &HSTRING::from(family))
        .ok()?
        .into_iter()
        .find_map(|one| one.InstalledPath().ok())
        .map(|folder| folder.to_string())
}

#[cfg(test)]
mod tests {
    use linkunbound_core::intercept::{Os, Program};

    use crate::platform::{AppWindows, Current, Unread};

    #[test]
    fn an_app_nobody_has_open_is_closed_by_its_key_and_by_its_path() {
        for nobody in ["tabear-nobody", r"C:\nobody\tabear-nobody.exe"] {
            assert_eq!(Current.pages_of(nobody), Err(Unread::Closed), "{nobody}");
        }
    }

    #[test]
    fn a_program_with_no_package_and_a_package_nobody_has_are_not_installed() {
        let loose = Program::named("tabear-nobody.exe", Os::Windows).unwrap();
        assert_eq!(Current.installed(&loose), None);
        let Program::Windows(mut app) = loose else {
            panic!("a Windows program");
        };
        app.package_family = Some("Tabear.Nobody_0000000000000".to_owned());
        assert_eq!(Current.installed(&Program::Windows(app)), None);
    }
}

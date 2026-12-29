use crate::platform::Fonts;
use linkunbound_core::fonts::{Family, Reading};
use linkunbound_platform::System;

impl Fonts for System {
    fn system(&self) -> Option<String> {
        linkunbound_win::fonts::system()
    }

    fn installed(&self, name: &str) -> bool {
        linkunbound_win::fonts::installed(name)
    }

    fn families(&self) -> Vec<Family> {
        linkunbound_win::fonts::families()
    }

    fn ideographs(&self, reading: Reading) -> &'static [&'static str] {
        match reading {
            Reading::Simplified => &["Microsoft YaHei UI", "Microsoft YaHei"],
            Reading::Traditional => &["Microsoft JhengHei UI", "Microsoft JhengHei"],
            Reading::Japanese => &["Yu Gothic UI", "Meiryo UI", "Yu Gothic", "Meiryo"],
            Reading::Korean => &["Malgun Gothic"],
        }
    }

    fn languages(&self) -> Vec<String> {
        linkunbound_win::preferred_languages()
    }
}

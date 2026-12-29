use crate::platform::Fonts;
use linkunbound_core::fonts::{Family, Reading};
use linkunbound_platform::System;

impl Fonts for System {
    fn system(&self) -> Option<String> {
        None
    }

    fn installed(&self, name: &str) -> bool {
        linkunbound_mac::fonts::installed(name)
    }

    /// CoreText also lists families Slint never finds (PingFang): the picker would write in another.
    fn families(&self) -> Vec<Family> {
        let mut drawn = fontique::Collection::new(fontique::CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        linkunbound_mac::fonts::families()
            .into_iter()
            .filter(|one| drawn.family_by_name(&one.name).is_some())
            .collect()
    }

    /// Without PingFang, which Slint never finds.
    fn ideographs(&self, reading: Reading) -> &'static [&'static str] {
        match reading {
            Reading::Simplified => &["Heiti SC", "Hiragino Sans GB"],
            Reading::Traditional => &["Heiti TC"],
            Reading::Japanese => &["Hiragino Sans"],
            Reading::Korean => &["Apple SD Gothic Neo"],
        }
    }
}

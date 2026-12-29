//! «System» is the family the platform writes its own dialogs in.

use linkunbound_platform::{Current, Facts};

/// What each platform drew with before a font could be chosen, and still does when asking fails.
pub const FALLBACK: &str = <Current as Facts>::FALLBACK_FONT;

/// Icon fonts that do not always say so: their letters are pictures.
const SYMBOLS: [&str; 5] = [
    "Marlett",
    "Segoe MDL2 Assets",
    "Segoe Fluent Icons",
    "Webdings",
    "Wingdings",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// The English name, the one saved and handed to the renderer.
    pub name: String,
    /// The name in the person's language, the one the list shows.
    pub local: String,
    pub symbol: bool,
}

/// macOS hides its own families behind a leading dot.
#[must_use]
pub fn offerable(family: &Family) -> bool {
    let name = family.name.to_lowercase();
    !family.symbol
        && !name.is_empty()
        && !name.starts_with('.')
        && !SYMBOLS.iter().any(|one| {
            let one = one.to_lowercase();
            name == one || name.starts_with(&format!("{one} "))
        })
}

/// Every installed family the list offers, once each, in the order the person reads them.
#[must_use]
pub fn offered(mut families: Vec<Family>) -> Vec<Family> {
    families.retain(offerable);
    families.sort_by_cached_key(|one| {
        (
            one.local.to_lowercase(),
            one.name.to_lowercase(),
            one.name.clone(),
        )
    });
    families.dedup_by(|one, other| one.name.eq_ignore_ascii_case(&other.name));
    families
}

/// A `FontSubstitutes` key or value may carry a charset after a comma, as in `Helv,0`.
#[must_use]
pub fn substituted(face: &str, entries: &[(String, String)]) -> String {
    let bare = |said: &str| said.split(',').next().unwrap_or(said).trim().to_owned();
    entries
        .iter()
        .find(|(key, _)| key.trim().eq_ignore_ascii_case(face))
        .or_else(|| {
            entries
                .iter()
                .find(|(key, _)| bare(key).eq_ignore_ascii_case(face))
        })
        .map(|(_, value)| bare(value))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| face.to_owned())
}

/// The family to draw with: the one asked for while it is installed, else the system's.
pub fn worn(
    asked: Option<&str>,
    installed: impl Fn(&str) -> bool,
    system: impl FnOnce() -> String,
) -> String {
    match asked {
        Some(family) if installed(family) => family.to_owned(),
        _ => system(),
    }
}

/// The name shown beside «System»: macOS hides the family it draws with behind a dot.
#[must_use]
pub fn shown(family: &str) -> &str {
    if family.starts_with('.') {
        "SF Pro"
    } else {
        family
    }
}

/// One ideograph is drawn differently in each of these, and no font holds every one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Simplified,
    Traditional,
    Japanese,
    Korean,
}

impl Reading {
    pub const ALL: [Self; 4] = [
        Self::Simplified,
        Self::Traditional,
        Self::Japanese,
        Self::Korean,
    ];

    /// What a language tag reads ideographs as, or nothing when it is not written with them.
    #[must_use]
    pub fn of_tag(tag: &str) -> Option<Self> {
        let tag = tag.trim().to_ascii_lowercase();
        let mut parts = tag.split(['-', '_', '.', '@']);
        let language = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        let says = |wanted: &[&str]| rest.iter().any(|part| wanted.contains(part));
        match language {
            "ja" => Some(Self::Japanese),
            "ko" => Some(Self::Korean),
            "zh" | "yue" if says(&["hans"]) => Some(Self::Simplified),
            "yue" => Some(Self::Traditional),
            "zh" if says(&["hant", "tw", "hk", "mo"]) => Some(Self::Traditional),
            "zh" => Some(Self::Simplified),
            _ => None,
        }
    }

    /// The first tag written with ideographs leads; with none, simplified Chinese does.
    pub fn leading<T: AsRef<str>>(tags: impl IntoIterator<Item = T>) -> Self {
        tags.into_iter()
            .find_map(|tag| Self::of_tag(tag.as_ref()))
            .unwrap_or(Self::Simplified)
    }

    /// Every reading, this one first: what its fonts lack is looked for in the rest.
    pub fn and_the_rest(self) -> impl Iterator<Item = Self> {
        std::iter::once(self).chain(Self::ALL.into_iter().filter(move |other| *other != self))
    }
}

#[cfg(test)]
mod tests {
    use super::{Family, Reading, offerable, offered, shown, substituted, worn};

    fn family(name: &str, local: &str) -> Family {
        Family {
            name: name.to_owned(),
            local: local.to_owned(),
            symbol: false,
        }
    }

    #[test]
    fn pictures_and_hidden_families_are_not_offered_for_text() {
        assert!(offerable(&family("Segoe UI", "Segoe UI")));
        assert!(offerable(&family("Wingdingsby Sans", "Wingdingsby Sans")));
        for name in ["Marlett", "Wingdings 3", "segoe fluent icons", ".SF NS", ""] {
            assert!(!offerable(&family(name, name)), "{name}");
        }
        let symbol = Family {
            symbol: true,
            ..family("Symbol", "Symbol")
        };
        assert!(!offerable(&symbol));
    }

    #[test]
    fn the_list_is_sorted_by_the_shown_name_and_says_each_family_once() {
        let list = offered(vec![
            family("Yu Gothic", "游ゴシック"),
            family("Arial", "Arial"),
            family("calibri", "calibri"),
            family("Calibri", "Calibri"),
            family("Webdings", "Webdings"),
        ]);
        let names: Vec<&str> = list.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Arial", "Calibri", "Yu Gothic"]);
    }

    #[test]
    fn a_substitute_replaces_the_face_with_or_without_its_charset() {
        let entries = vec![
            ("MS Shell Dlg".to_owned(), "Tahoma".to_owned()),
            ("Helv,0".to_owned(), "MS Sans Serif,0".to_owned()),
            ("Empty".to_owned(), " ".to_owned()),
        ];
        assert_eq!(substituted("ms shell dlg", &entries), "Tahoma");
        assert_eq!(substituted("Helv", &entries), "MS Sans Serif");
        assert_eq!(substituted("Empty", &entries), "Empty");
        assert_eq!(substituted("Segoe UI", &entries), "Segoe UI");
    }

    #[test]
    fn a_chosen_family_is_worn_only_while_it_is_installed() {
        let installed = |name: &str| name == "Calibri";
        let system = || "Segoe UI".to_owned();
        assert_eq!(worn(Some("Calibri"), installed, system), "Calibri");
        assert_eq!(worn(Some("Gone Sans"), installed, system), "Segoe UI");
        assert_eq!(worn(None, installed, system), "Segoe UI");
    }

    #[test]
    fn a_list_of_nothing_offers_nothing_and_equal_local_names_keep_one_family() {
        assert!(offered(Vec::new()).is_empty());
        let list = offered(vec![family("Beta", "Same"), family("Alpha", "Same")]);
        let names: Vec<&str> = list.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta"]);
    }

    #[test]
    fn a_substitute_is_looked_for_by_the_whole_key_before_the_bare_one() {
        let entries = vec![
            ("Helv,0".to_owned(), "Wrong".to_owned()),
            ("Helv".to_owned(), "Right".to_owned()),
        ];
        assert_eq!(substituted("Helv", &entries), "Right");
        assert_eq!(substituted("Helv", &[]), "Helv");
    }

    #[test]
    fn the_system_family_is_only_asked_for_when_nothing_installed_was_chosen() {
        let installed = |_: &str| true;
        let never = || panic!("the system family was asked for");
        assert_eq!(worn(Some("Calibri"), installed, never), "Calibri");
    }

    #[test]
    fn the_hidden_mac_family_is_shown_by_its_public_name() {
        assert_eq!(shown(".SF NS"), "SF Pro");
        assert_eq!(shown("Segoe UI"), "Segoe UI");
    }

    #[test]
    fn a_tag_names_the_reading_of_its_ideographs() {
        for (tag, wanted) in [
            ("ja-JP", Some(Reading::Japanese)),
            ("ja", Some(Reading::Japanese)),
            ("ko-KR", Some(Reading::Korean)),
            ("zh-CN", Some(Reading::Simplified)),
            ("zh", Some(Reading::Simplified)),
            ("zh-Hans-HK", Some(Reading::Simplified)),
            ("zh-TW", Some(Reading::Traditional)),
            ("zh_HK.UTF-8", Some(Reading::Traditional)),
            ("ZH-mo", Some(Reading::Traditional)),
            ("zh-Hant-CN", Some(Reading::Traditional)),
            ("yue", Some(Reading::Traditional)),
            ("yue-Hans-CN", Some(Reading::Simplified)),
            ("es-CL", None),
            ("en", None),
            ("jam", None),
            ("", None),
        ] {
            assert_eq!(Reading::of_tag(tag), wanted, "{tag}");
        }
    }

    #[test]
    fn the_first_tag_with_ideographs_leads_and_simplified_does_when_there_is_none() {
        assert_eq!(
            Reading::leading(["zh-CN", "ja-JP", "zh-TW"]),
            Reading::Simplified
        );
        assert_eq!(
            Reading::leading(["es", "en-US", "ja-JP", "zh-CN"]),
            Reading::Japanese
        );
        assert_eq!(Reading::leading(["es", "zh-TW"]), Reading::Traditional);
        assert_eq!(Reading::leading(["en", "ko-KR"]), Reading::Korean);
        assert_eq!(Reading::leading(["es", "en-US"]), Reading::Simplified);
        assert_eq!(Reading::leading([""; 0]), Reading::Simplified);
    }

    #[test]
    fn every_reading_comes_once_after_the_one_that_leads() {
        for first in Reading::ALL {
            let order: Vec<Reading> = first.and_the_rest().collect();
            assert_eq!(order[0], first);
            assert_eq!(order.len(), Reading::ALL.len());
            assert!(Reading::ALL.iter().all(|one| order.contains(one)));
        }
    }
}

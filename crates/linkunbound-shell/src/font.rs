//! The family the picker and the notice write in, and what settings offers in its place.

use linkunbound_core::Language;
use linkunbound_core::fonts::{FALLBACK, Family, Reading, worn};
use slint::fontique_011::fontique::{Collection, FallbackKey, FamilyId, Script};

use crate::platform::{Current, Fonts};
use crate::{Notice, Picker};

const HAN: Script = Script::from_bytes(*b"Hani");

/// The family the system writes its own dialogs in, the one the picker always drew with.
#[must_use]
pub fn system() -> String {
    Current.system().unwrap_or_else(|| FALLBACK.to_owned())
}

#[must_use]
pub fn installed(name: &str) -> bool {
    Current.installed(name)
}

#[must_use]
pub fn families() -> Vec<Family> {
    Current.families()
}

/// Both windows get the family asked for, or the system's when it was uninstalled since.
pub fn wear(picker: &Picker, notice: &Notice, asked: Option<&str>) {
    let family = worn(asked, installed, system);
    picker.set_family(family.as_str().into());
    notice.set_family(family.into());
}

/// Slint names no language when it asks who draws an ideograph, and the one font the system then
/// answers with may lack half of them.
pub fn read_ideographs_in(language: Language) {
    read_ideographs_as(language.reading(Current.languages()));
}

fn read_ideographs_as(first: Reading) {
    let mut fonts = slint::fontique_011::shared_collection();
    let lent = first
        .and_the_rest()
        .flat_map(|reading| Current.ideographs(reading));
    let order = ideograph_families(&mut fonts, lent.copied());
    fonts.set_fallbacks(FallbackKey::new(HAN, None), order.into_iter());
}

/// The lent families that are installed, then whatever drew ideographs before them.
fn ideograph_families<'a>(
    fonts: &mut Collection,
    lent: impl Iterator<Item = &'a str>,
) -> Vec<FamilyId> {
    let mut order: Vec<FamilyId> = lent.filter_map(|name| fonts.family_id(name)).collect();
    for family in fonts.fallback_families(FallbackKey::new(HAN, None)) {
        if !order.contains(&family) {
            order.push(family);
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::{HAN, ideograph_families, read_ideographs_as, system, wear};
    use crate::platform::{Current, Fonts};
    use linkunbound_core::fonts::Reading;
    use slint::fontique_011::fontique::{
        Collection, CollectionOptions, FallbackKey, FamilyId, QueryStatus, SourceCache,
    };

    fn headless() {
        thread_local!(static BACKEND: () = i_slint_backend_testing::init_no_event_loop());
        BACKEND.with(|()| ());
    }

    fn windows() -> (crate::Picker, crate::Notice) {
        headless();
        (
            crate::Picker::new().expect("a picker"),
            crate::Notice::new().expect("a notice"),
        )
    }

    #[test]
    fn untouched_both_windows_write_in_the_system_family() {
        let (picker, notice) = windows();
        wear(&picker, &notice, None);
        assert_eq!(picker.get_family(), system().as_str());
        assert_eq!(notice.get_family(), system().as_str());
    }

    #[test]
    fn a_family_nobody_installed_falls_back_to_the_system_one() {
        let (picker, notice) = windows();
        wear(&picker, &notice, Some("Zzz Nobody Installed This"));
        assert_eq!(picker.get_family(), system().as_str());
        assert_eq!(notice.get_family(), system().as_str());
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn an_installed_family_is_worn_by_both_windows() {
        let (picker, notice) = windows();
        let chosen = super::families()
            .into_iter()
            .map(|one| one.name)
            .find(|name| *name != system() && super::installed(name))
            .expect("a second family");
        wear(&picker, &notice, Some(&chosen));
        assert_eq!(picker.get_family(), chosen.as_str());
        assert_eq!(notice.get_family(), chosen.as_str());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_offers_only_families_coretext_lists_and_the_picker_draws() {
        let offered = super::families();
        let listed = linkunbound_mac::fonts::families();
        let mut drawn = fontique::Collection::new(fontique::CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        assert!(offered.iter().all(|one| listed.contains(one)));
        let undrawn: Vec<&str> = offered
            .iter()
            .map(|one| one.name.as_str())
            .filter(|name| drawn.family_by_name(name).is_none())
            .collect();
        assert!(undrawn.is_empty(), "{undrawn:?}");
        assert!(
            offered.iter().any(|one| one.name == "Helvetica"),
            "{offered:?}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_font_list_asks_the_one_fontique_slint_draws_with() {
        let lock = include_str!("../../../Cargo.lock");
        assert_eq!(lock.matches("name = \"fontique\"\n").count(), 1);
    }

    /// Segoe UI on an English Windows; Yu Gothic UI and the like where the system writes in them.
    #[cfg(windows)]
    #[test]
    fn the_system_family_on_windows_is_the_message_font_family() {
        let family = system();
        assert_eq!(
            Some(family.as_str()),
            linkunbound_win::fonts::system().as_deref()
        );
        assert!(super::installed(&family), "{family}");
    }

    /// Any two families do: what is judged is their order, not what they draw.
    #[test]
    fn the_lent_fonts_go_first_and_the_ones_there_before_stay_once_and_last() {
        let mut fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let names: Vec<String> = fonts.family_names().map(str::to_owned).collect();
        let mut found: Vec<(FamilyId, &str)> = Vec::new();
        for name in &names {
            if let Some(id) = fonts.family_id(name)
                && found.iter().all(|(other, _)| *other != id)
            {
                found.push((id, name));
            }
        }
        let [(a, lent), (b, _), (c, both), ..] = found[..] else {
            return;
        };
        let han = FallbackKey::new(HAN, None);
        fonts.set_fallbacks(han, [b, c].into_iter());

        let asked = [both, "Zzz Nobody Installed This", lent];
        let order = ideograph_families(&mut fonts, asked.into_iter());
        assert_eq!(order, [c, a, b], "{names:?}");

        fonts.set_fallbacks(han, order.iter().copied());
        let again = ideograph_families(&mut fonts, asked.into_iter());
        assert_eq!(again, order);
    }

    #[test]
    fn with_no_font_lent_the_system_keeps_its_own_pick() {
        let mut fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let own: Vec<FamilyId> = fonts
            .fallback_families(FallbackKey::new(HAN, None))
            .collect();
        assert_eq!(ideograph_families(&mut fonts, std::iter::empty()), own);
    }

    fn drawn_as(first: Reading) -> Collection {
        headless();
        read_ideographs_as(first);
        slint::fontique_011::shared_collection()
    }

    /// The family a letter is drawn in when the chosen one lacks it.
    fn who_draws(fonts: &mut Collection, letter: char) -> Option<String> {
        let mut cache = SourceCache::default();
        let mut drawing = None;
        let mut query = fonts.query(&mut cache);
        query.set_fallbacks(FallbackKey::new(HAN, None));
        query.matches_with(|font| {
            let glyph = font.charmap().and_then(|map| map.map(letter));
            if glyph.is_some_and(|glyph| glyph != 0) {
                drawing = Some(font.family.0);
                return QueryStatus::Stop;
            }
            QueryStatus::Continue
        });
        drop(query);
        fonts.family_name(drawing?).map(str::to_owned)
    }

    /// Nothing on a system that lends no fonts, or on one stripped of them.
    fn best(fonts: &mut Collection, reading: Reading) -> Option<String> {
        let id = Current
            .ideographs(reading)
            .iter()
            .find_map(|name| fonts.family_id(name))?;
        fonts.family_name(id).map(str::to_owned)
    }

    #[test]
    fn a_chinese_picker_is_drawn_whole_in_one_simplified_font() {
        let mut fonts = drawn_as(Reading::Simplified);
        let Some(simplified) = best(&mut fonts, Reading::Simplified) else {
            return;
        };
        for letter in "此链接要在哪里打开添加浏览器仅此一次".chars() {
            assert_eq!(
                who_draws(&mut fonts, letter).as_ref(),
                Some(&simplified),
                "{letter}"
            );
        }
    }

    #[test]
    fn the_reading_changes_without_a_restart_and_a_japanese_one_still_shows_every_letter() {
        let mut fonts = drawn_as(Reading::Simplified);
        let (Some(simplified), Some(japanese)) = (
            best(&mut fonts, Reading::Simplified),
            best(&mut fonts, Reading::Japanese),
        ) else {
            return;
        };
        assert_eq!(who_draws(&mut fonts, '日'), Some(simplified.clone()));

        let mut fonts = drawn_as(Reading::Japanese);
        assert_eq!(who_draws(&mut fonts, '日'), Some(japanese));
        for letter in "链浏览仅".chars() {
            assert_eq!(
                who_draws(&mut fonts, letter).as_ref(),
                Some(&simplified),
                "{letter}"
            );
        }
    }
}

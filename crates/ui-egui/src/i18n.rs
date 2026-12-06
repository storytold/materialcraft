//! UI text lookup. Keys are the English strings, so English needs no table and a missing
//! translation falls back to English. Every user-visible literal goes through [`tr`] (or [`trf`]
//! for text with `{name}` placeholders); each language is a static `(English, translation)`
//! table, indexed into a hash map the first time the language is used. `Prefs::language` picks it.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

mod ar;
mod ru;

pub struct Language {
    /// BCP 47 code ("en", "ar").
    pub code: &'static str,
    /// The language's own name, for the picker.
    pub name: &'static str,
    /// Its English name (the picker's fallback when no font can draw `name`).
    pub english: &'static str,
    /// `(English, translation)` pairs, in any order.
    pub table: &'static [(&'static str, &'static str)],
}

const COUNT: usize = 3;

pub static LANGUAGES: [Language; COUNT] = [
    Language { code: "en", name: "English", english: "English", table: &[] },
    Language { code: "ar", name: "العربية", english: "Arabic", table: ar::TABLE },
    Language { code: "ru", name: "Русский", english: "Russian", table: ru::TABLE },
];

static MAPS: [OnceLock<HashMap<&'static str, &'static str>>; COUNT] = [const { OnceLock::new() }; COUNT];
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Switch the UI language (unknown codes fall back to English).
pub fn set_language(code: &str) {
    CURRENT.store(LANGUAGES.iter().position(|l| l.code == code).unwrap_or(0), Ordering::Relaxed);
}

/// The current UI language.
pub fn current() -> &'static Language {
    LANGUAGES.get(CURRENT.load(Ordering::Relaxed)).unwrap_or(&LANGUAGES[0])
}

/// Returns true if `code` is a right-to-left language (e.g. Arabic `"ar"`).
pub fn is_rtl_code(code: &str) -> bool {
    craft_i18n::direction(code) == craft_i18n::Direction::Rtl
}

/// Returns true if the current UI language is right-to-left.
pub fn is_rtl() -> bool {
    is_rtl_code(current().code)
}

/// `text` in the current language (unchanged when it has no translation).
pub fn tr(text: &str) -> &str {
    lookup(text).unwrap_or(text)
}

/// `text` where its English word means something else elsewhere (the tangent vector of a mesh,
/// not the tangent function): a table row keyed `"context|text"` wins, then the plain `text` row.
pub fn trc<'a>(context: &str, text: &'a str) -> &'a str {
    lookup(&format!("{context}|{text}")).or_else(|| lookup(text)).unwrap_or(text)
}

fn lookup(text: &str) -> Option<&'static str> {
    lookup_in(CURRENT.load(Ordering::Relaxed), text)
}

fn lookup_in(i: usize, text: &str) -> Option<&'static str> {
    let (lang, map) = (LANGUAGES.get(i)?, MAPS.get(i)?);
    if lang.table.is_empty() {
        return None;
    }
    map.get_or_init(|| lang.table.iter().copied().collect()).get(text).copied()
}

/// The labels craft-menu asks for when it builds the macOS app menu, keyed as it passes them:
/// `{app}` is filled in after translation.
pub const MAC_APP_MENU_LABELS: [&str; 6] = ["About {app}", "Services", "Hide {app}", "Hide Others", "Show All", "Quit {app}"];

/// The macOS app menu's label for `english` in the current language, for
/// `craft_menu::LayoutOptions::label`.
pub fn app_menu_label(english: &'static str) -> String {
    tr(english).to_owned()
}

/// The label of the file type menu in a macOS Save panel, in the current language.
pub fn format_label() -> &'static str {
    tr("Format:")
}

/// Marks a static string for translation where it is defined (gettext's `N_`); it is translated
/// with [`tr`] where it is shown. The key test collects both.
pub const fn n_(text: &'static str) -> &'static str {
    text
}

/// `template` translated, with each `{name}` replaced by its value in `args`.
pub fn trf(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = tr(template);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}').and_then(|close| args.iter().find(|(k, _)| *k == &after[..close]).map(|(_, v)| (close, v))) {
            Some((close, v)) => {
                use std::fmt::Write as _;
                let _ = write!(out, "{v}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The supported language for a locale such as "ar-EG", "ar-SA" or "ru-RU" ("en" when none matches).
pub fn language_for_locale(locale: &str) -> &'static str {
    let lang = locale.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
    match lang.as_str() {
        "ar" => "ar",
        l => LANGUAGES.iter().find(|x| x.code == l).map_or("en", |x| x.code),
    }
}

/// The operating system's (or browser's) UI language, for the first run.
pub fn os_language() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    let locale = sys_locale::get_locale();
    #[cfg(target_arch = "wasm32")]
    let locale = web_sys::window().and_then(|w| w.navigator().language());
    locale.map_or("en", |l| language_for_locale(&l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_detection() {
        assert_eq!(language_for_locale("ar"), "ar");
        assert_eq!(language_for_locale("ar-EG"), "ar");
        assert_eq!(language_for_locale("ar_SA.UTF-8"), "ar");
        assert_eq!(language_for_locale("en-US"), "en");
        assert_eq!(language_for_locale("ru-RU"), "ru");
        assert_eq!(language_for_locale("ru_SK.UTF-8"), "ru");
        assert_eq!(language_for_locale("fr-FR"), "en");
    }

    #[test]
    fn arabic_table_has_no_duplicate_keys() {
        let mut seen = std::collections::HashSet::new();
        for (k, _) in ar::TABLE {
            assert!(seen.insert(*k), "duplicate key in ar::TABLE: {k:?}");
        }
    }

    #[test]
    fn context_rows_are_separate_from_the_plain_word() {
        let ru = LANGUAGES.iter().position(|l| l.code == "ru").unwrap();
        assert_eq!(lookup_in(ru, "Mesh info|Tangent"), Some("Касательная"));
        assert_eq!(lookup_in(ru, "Tangent"), Some("Тангенс"));
        assert_eq!(lookup_in(0, "Mesh info|Tangent"), None);
    }

    #[test]
    fn russian_translates_every_macos_app_menu_label() {
        let ru = LANGUAGES.iter().position(|l| l.code == "ru").unwrap();
        for key in MAC_APP_MENU_LABELS.iter().copied().chain(["Format:"]) {
            let Some(text) = lookup_in(ru, key) else { panic!("no Russian row for the macOS label {key:?}") };
            assert_ne!(text, key, "{key:?} is not translated");
            assert_eq!(text.contains("{app}"), key.contains("{app}"), "{key:?} must keep the app name");
        }
    }

    #[test]
    fn russian_translates_every_package_filter_name() {
        let ru = LANGUAGES.iter().position(|l| l.code == "ru").unwrap();
        for (open, archive) in [(true, false), (true, true), (false, false), (false, true)] {
            for (name, _) in crate::windows::package_filters(open, archive) {
                let Some(text) = lookup_in(ru, name) else { panic!("no Russian row for the file type {name:?}") };
                assert_ne!(text, name, "{name:?} is not translated");
            }
        }
    }

    #[test]
    fn macos_bundle_declares_every_shipped_language() {
        let plist = include_str!("../../../packaging/macos/Info.plist.in");
        let (_, rest) = plist.split_once("<key>CFBundleLocalizations</key>").expect("Info.plist.in has no CFBundleLocalizations");
        let (array, _) = rest.split_once("</array>").expect("CFBundleLocalizations is not an array");
        for language in &LANGUAGES {
            assert!(array.contains(&format!("<string>{}</string>", language.code)), "CFBundleLocalizations lacks {:?}", language.code);
        }
    }

    #[test]
    fn russian_table_has_no_duplicate_keys() {
        let mut seen = std::collections::HashSet::new();
        for (k, _) in ru::TABLE {
            assert!(seen.insert(*k), "duplicate key in ru::TABLE: {k:?}");
        }
    }

    #[test]
    fn placeholders_match_between_key_and_russian_translation() {
        for (k, v) in ru::TABLE {
            let mut kp: Vec<&str> = k.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            let mut vp: Vec<&str> = v.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            kp.sort();
            vp.sort();
            assert_eq!(kp, vp, "mismatched placeholders in {k:?} vs {v:?}");
        }
    }

    #[test]
    fn placeholders_match_between_key_and_arabic_translation() {
        for (k, v) in ar::TABLE {
            let mut kp: Vec<&str> = k.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            let mut vp: Vec<&str> = v.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            kp.sort();
            vp.sort();
            assert_eq!(kp, vp, "mismatched placeholders in {k:?} vs {v:?}");
        }
    }
}

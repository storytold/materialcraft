//! UI text lookup. Keys are the English strings, so English needs no table and a missing
//! translation falls back to English. Every user-visible literal goes through [`tr`] (or [`trf`]
//! for text with `{name}` placeholders); each language is a static `(English, translation)`
//! table, indexed into a hash map the first time the language is used. `Prefs::language` picks it.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

mod ar;
mod it;

pub struct Language {
    /// BCP 47 code ("en", "ar", "it").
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
    Language { code: "it", name: "Italiano", english: "Italian", table: it::TABLE },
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
    let i = CURRENT.load(Ordering::Relaxed);
    let (Some(lang), Some(map)) = (LANGUAGES.get(i), MAPS.get(i)) else { return text };
    if lang.table.is_empty() {
        return text;
    }
    map.get_or_init(|| lang.table.iter().copied().collect()).get(text).copied().unwrap_or(text)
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

/// The supported language for a locale such as "ar-EG", "it-IT" ("en" when none matches).
pub fn language_for_locale(locale: &str) -> &'static str {
    let lang = locale.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
    match lang.as_str() {
        "ar" => "ar",
        l => LANGUAGES.iter().find(|x| x.code == l).map_or("en", |x| x.code),
    }
}

/// The operating system's (or browser's) UI language, for the first run.
///
/// Test builds (this crate's unit tests, and its integration tests through the `test-support`
/// feature) start in English, so tests that look for English labels pass on a machine whose
/// system language has a catalog; a test about a translation picks its language itself.
pub fn os_language() -> &'static str {
    if cfg!(any(test, feature = "test-support")) {
        return "en";
    }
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
        assert_eq!(language_for_locale("it-IT"), "it");
        assert_eq!(language_for_locale("it_CH.UTF-8"), "it");
        assert_eq!(language_for_locale("fr-FR"), "en");
    }

    #[test]
    fn tables_have_no_duplicate_keys() {
        for language in &LANGUAGES {
            let mut seen = std::collections::HashSet::new();
            for (k, _) in language.table {
                assert!(seen.insert(*k), "duplicate key in the {} table: {k:?}", language.code);
            }
        }
    }

    /// Italian covers every key the Arabic table translates.
    #[test]
    fn italian_covers_the_arabic_keys() {
        let italian: std::collections::HashSet<&str> = it::TABLE.iter().map(|(k, _)| *k).collect();
        let missing: Vec<&str> = ar::TABLE.iter().map(|(k, _)| *k).filter(|k| !italian.contains(k)).collect();
        assert!(missing.is_empty(), "keys Italian lacks: {missing:?}");
    }

    #[test]
    fn placeholders_match_between_key_and_translation() {
        for (k, v) in LANGUAGES.iter().flat_map(|l| l.table) {
            let mut kp: Vec<&str> = k.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            let mut vp: Vec<&str> = v.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(p, _)| p)).collect();
            kp.sort();
            vp.sort();
            assert_eq!(kp, vp, "mismatched placeholders in {k:?} vs {v:?}");
        }
    }
}

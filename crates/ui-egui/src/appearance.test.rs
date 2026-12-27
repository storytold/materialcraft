use super::{FontRef, ui_font_stack};
use craft_theme::AppSizes;

/// A path or value the framework rejects makes the app's metrics fall back to the size set's without a word at run
/// time; this fails instead.
#[test]
fn app_sizes_parse() {
    let sizes = AppSizes::parse(include_bytes!("sizes.json")).expect("sizes.json is a valid size block");
    assert!(!sizes.is_empty());
}

/// Every family a type role draws with reaches the Phosphor faces, so an icon glyph in a heading (a function node's
/// symbol) draws the icon, not a missing-glyph box.
#[test]
fn every_text_family_draws_the_icon_glyphs() {
    let stack = ui_font_stack();
    let icons: Vec<String> = crate::theme::icon_faces().into_keys().collect();
    for family in [FontRef::proportional(), FontRef::named(craft_ui::fonts::SEMIBOLD)] {
        let chain = stack.chain(&family);
        assert!(!chain.is_empty(), "{family:?} has faces");
        assert!(icons.iter().all(|icon| chain.contains(icon)), "{family:?} reaches the icon faces: {chain:?}");
    }
}

#[test]
fn labels_remain_readable_on_fields_panels_and_active_controls() {
    use craft_theme::{Appearance, Contrast, Mode, Size, contrast_ratio, resolve};

    for (id, mode) in [(super::ARTCRAFT, Mode::Dark), (super::PRO, Mode::Light)] {
        let theme = super::app_theme(&super::theme(id), super::Accent::Theme).expect("built-in theme");
        let appearance = Appearance { mode, contrast: Contrast::Standard, size: Size::Compact, text_size: Default::default(), reduced_motion: false };
        let colors = resolve(&theme, appearance, None).tokens.color;
        for status in [colors.status.good, colors.status.warn, colors.status.bad, colors.status.info] {
            assert!(contrast_ratio(status.text, status.soft) >= 4.5);
            for fill in [status.solid, status.solid_hover, status.solid_pressed] {
                assert!(contrast_ratio(colors.text.on_status, fill) >= 4.5, "status action on {fill:?} in {mode:?}");
            }
        }
        for (ink, surface) in [
            (colors.text.normal, colors.surface.panel),
            (colors.text.muted, colors.surface.panel),
            (colors.text.muted, colors.surface.raised),
            (colors.text.normal, colors.surface.sunken),
            (colors.text.normal, colors.surface.background),
            (colors.text.on_selected, colors.state.selected),
            (colors.text.on_accent_fill, colors.accent.fill),
        ] {
            assert!(contrast_ratio(ink, surface) >= 4.5, "{ink:?} on {surface:?} in {mode:?}");
        }
    }
}

#[test]
fn graphite_accents_keep_controls_and_text_readable_across_scopes() {
    use craft_theme::{Appearance, Contrast, Mode, Size, contrast_ratio, resolve};
    let appearance = Appearance { mode: Mode::Dark, contrast: Contrast::Standard, size: Size::Compact, text_size: Default::default(), reduced_motion: false };
    for accent in super::Accent::ALL {
        let theme = super::app_theme(&super::theme(super::ARTCRAFT), accent).unwrap();
        let colors = resolve(&theme, appearance, None).tokens.color;
        let fill = colors.accent.fill;
        assert_eq!(fill, super::graphite::accent_fill(accent), "{accent:?} swatch");
        for color in [colors.surface.knob, colors.accent.indicator, colors.line.focus, colors.state.selected, colors.surface.primary] {
            assert_eq!(color, fill, "{accent:?} control ink");
        }
        assert!(contrast_ratio(colors.text.normal, fill) >= 4.5, "{accent:?} text on {fill:?}");
        assert!(contrast_ratio(fill, colors.surface.sunken) >= 3.0, "{accent:?} against a field");
    }
}

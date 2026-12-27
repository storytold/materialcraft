//! MaterialCraft's dark palette. The ArtCraft light variant and other suite themes stay intact.

use craft_theme::{ColorToken::*, Contrast, Mode, Rgba, ThemeDef};
use craft_ui::contract::{MemoProps, ThemeScope};
use craft_ui::runtime::env::{Env, EnvValue};
use craft_ui::style::StyleCx;
use std::sync::{Arc, LazyLock, OnceLock};

use crate::state::Prefs;
use crate::theme::Accent;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, EnvValue, MemoProps)]
#[env(style)]
pub(super) struct Graphite(pub Option<Accent>);

pub(crate) fn is_graphite(env: &Env) -> bool {
    let view = env.view();
    view.mode() == Mode::Dark && view.contrast() == Contrast::Standard && view.get::<Graphite>().0.is_some()
}

pub(crate) fn is_graphite_style(cx: &StyleCx<'_>) -> bool {
    cx.mode() == Mode::Dark && cx.contrast() == Contrast::Standard && cx.env::<Graphite>().0.is_some()
}

// Share the same ramp in every scope. A dock changes which surfaces it uses.
pub(crate) const WINDOW: Rgba = Rgba::rgb(0x11, 0x12, 0x15);
const WELL: Rgba = WINDOW;
const CANVAS: Rgba = Rgba::rgb(0x1b, 0x1c, 0x20);
pub(super) const PANEL: Rgba = Rgba::rgb(0x22, 0x23, 0x28);
pub(super) const RAISED: Rgba = Rgba::rgb(0x33, 0x35, 0x3c);
pub(crate) const PRESSED: Rgba = Rgba::rgb(0x49, 0x4b, 0x53);
const MUTED: Rgba = Rgba::rgb(0xa8, 0xa8, 0xac);
pub(crate) const TEXT: Rgba = Rgba::rgb(0xe8, 0xe8, 0xeb);
/// Use full white for hovered and selected control glyphs. Labels keep the primary text ink.
pub(crate) const ACTIVE_GLYPH: Rgba = Rgba::WHITE;
pub(crate) const ACCENT: Rgba = Rgba::rgb(0x41, 0x6b, 0x98);

/// Reserve dark lettering for pale swatches. HSL falls just below this boundary
/// and Directional Blur just above it. Keep the same hue in the header and its tool.
pub(crate) fn node_fill(tone: Rgba) -> Rgba {
    const PALE_LUMINANCE: f64 = 0.5;
    let luminance = craft_theme::relative_luminance(tone);

    // Solve the contrast ratio for the brightest background under white text.
    let limit = 1.05 / craft_theme::text_contrast_min(Contrast::Standard) - 0.05;
    if luminance >= PALE_LUMINANCE || luminance <= limit {
        return tone;
    }

    // Scale linear channels together and round down so quantization keeps the contrast.
    let scale = limit / luminance;
    let [r, g, b] = tone.to_linear().map(|channel| (craft_theme::color::linear_to_srgb(channel * scale) * 255.0) as u8);
    Rgba::rgb(r, g, b).with_alpha(tone.a())
}

/// The toolbar ink sits halfway between muted and primary, rounded once per channel.
fn mix_ink(base: Rgba, ink: Rgba, percent: u32) -> Rgba {
    Rgba(std::array::from_fn(|i| {
        let sum = u32::from(base.0[i]) * (100 - percent) + u32::from(ink.0[i]) * percent;
        ((sum + 50) / 100) as u8
    }))
}

pub(crate) fn toolbar_ink(tokens: &craft_theme::Tokens) -> Rgba {
    mix_ink(tokens.color.line.grip, tokens.color.text.normal, 50)
}

/// Keep density, text scaling and the suite themes independent of the Dark compact sizes.
pub(super) fn sizes() -> &'static Arc<craft_theme::AppSizes> {
    use craft_theme::SizeValue::Number;
    static SIZES: LazyLock<Arc<craft_theme::AppSizes>> = LazyLock::new(|| {
        let mut sizes = craft_theme::AppSizes::clone(super::app_sizes());
        sizes.compact.extend([
            ("typography.page_title.size".into(), Number(14.0)),
            ("typography.page_title.line_height".into(), Number(20.0)),
            ("typography.heading.size".into(), Number(14.0)),
            ("typography.heading.line_height".into(), Number(20.0)),
            ("size.button".into(), Number(28.0)),
            ("space.pad.dialog".into(), Number(12.0)),
            ("space.pad.message_x".into(), Number(12.0)),
            ("space.pad.message_y".into(), Number(12.0)),
        ]);
        Arc::new(sizes)
    });
    &SIZES
}

/// Keep the allocation stable across frames for the framework's theme cache.
pub(crate) static ROOT: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| {
    let mut theme = craft_theme::builtins().iter().find(|t| t.id.as_str() == super::ARTCRAFT)?.clone();
    let pins = theme.pins.get_mut(Mode::Dark);
    pins.colors.extend([
        (SurfaceBackground, WINDOW),
        (SurfaceChrome, WINDOW),
        (SurfaceTitle, CANVAS),
        (SurfacePanel, PANEL),
        (SurfaceCanvas, CANVAS),
        (SurfaceRaised, RAISED),
        (SurfaceControl, RAISED),
        (SurfaceSunken, WELL),
        (SurfaceInverse, TEXT),
        // Use the same black and opacity as the standard compact knob shadow.
        (SurfaceShadow, Rgba([0, 0, 0, 90])),
        (SurfacePrimaryDisabled, RAISED),
        (LineDivider, WINDOW),
        (LineBorder, RAISED),
        (LineControlEdge, RAISED),
        // The accent slider uses the button edge for its unfilled rail.
        (LineButtonEdge, WELL),
        (LineKnobEdge, WELL),
        (LineFrame, WINDOW),
        (LineGrip, MUTED),
        (LineMark, MUTED),
        (BevelLight, PRESSED),
        (BevelMidlight, PANEL),
        (TextNormal, TEXT),
        (TextMuted, MUTED),
        (TextFaint, MUTED),
        (TextDisabled, MUTED),
        (TextOnSelected, TEXT),
        (TextOnPicture, TEXT),
        (TextOnAccentFill, TEXT),
        (TextOnAccentIndicator, TEXT),
        (TextOnInverse, WINDOW),
        (TextOnStatus, WINDOW),
        (CaptionCloseText, WINDOW),
        (StateHover, RAISED),
        (StatePressed, PRESSED),
        (AccentIndicator, ACCENT),
        (AccentFill, ACCENT),
        (AccentOnSoft, TEXT),
        (AccentText, TEXT),
    ]);
    // Keep every control on one accent, even in scopes with a separate selection indicator.
    pins.refs.extend([
        (LineFocus, AccentFill),
        (SurfaceKnob, AccentFill),
        (AccentSoft, AccentFill),
        (StateSelected, AccentFill),
        (StateSelectedHover, AccentFill),
        (StateMatch, StateHover),
        (StateMatchCurrent, StateSelected),
        (AccentIndicatorHover, TextNormal),
        (AccentIndicatorPressed, AccentIndicator),
        (AccentFillHover, AccentFill),
        (AccentFillPressed, AccentFill),
        (SurfacePrimaryHover, AccentFillHover),
        (SurfacePrimaryPressed, AccentFillPressed),
        (CaptionCloseHover, StatusBadText),
    ]);
    // One ink per status, on the panel or as a solid button with dark lettering.
    for [ink, soft, border, solid, hover, pressed] in [
        [StatusGoodText, StatusGoodSoft, StatusGoodBorder, StatusGoodSolid, StatusGoodSolidHover, StatusGoodSolidPressed],
        [StatusWarnText, StatusWarnSoft, StatusWarnBorder, StatusWarnSolid, StatusWarnSolidHover, StatusWarnSolidPressed],
        [StatusBadText, StatusBadSoft, StatusBadBorder, StatusBadSolid, StatusBadSolidHover, StatusBadSolidPressed],
        [StatusInfoText, StatusInfoSoft, StatusInfoBorder, StatusInfoSolid, StatusInfoSolidHover, StatusInfoSolidPressed],
    ] {
        pins.refs.extend([(soft, SurfacePanel), (border, ink), (solid, ink), (hover, TextNormal), (pressed, TextFaint)]);
    }
    Some(Arc::new(theme))
});

/// Retain the chosen hue, temper it against the Dark palette and keep primary text legible.
pub(super) fn accent_fill(accent: Accent) -> Rgba {
    if accent == Accent::Graphite {
        return ACCENT;
    }
    let Some(seeds) = accent.seeds() else { return ACCENT };
    let mut shade = ACCENT.to_oklch();
    shade.h = seeds.dark.to_oklch().h;
    shade.c *= 0.8;
    craft_theme::ensure_contrast(shade.to_rgba(), TEXT, craft_theme::text_contrast_min(Contrast::Standard))
}

/// A stable definition per choice keeps the theme cache intact when the app redraws.
/// A standard accent seed would replace our control pins and derive a brighter indicator.
pub(super) fn root(accent: Accent) -> Option<&'static Arc<ThemeDef>> {
    let base = ROOT.as_ref()?;
    if matches!(accent, Accent::Theme | Accent::Graphite) {
        return Some(base);
    }
    static THEMES: [OnceLock<Arc<ThemeDef>>; Accent::ALL.len()] = [const { OnceLock::new() }; Accent::ALL.len()];
    Some(THEMES.get(accent as usize)?.get_or_init(|| {
        let mut theme = base.as_ref().clone();
        let fill = accent_fill(accent);
        theme.pins.get_mut(Mode::Dark).colors.extend([(AccentFill, fill), (AccentIndicator, fill)]);
        Arc::new(theme)
    }))
}

/// Menus leave the graph and inspector scopes but keep the current Dark accent.
pub(crate) fn menu_theme(env: &Env) -> Option<&'static Arc<ThemeDef>> {
    if !is_graphite(env) {
        return None;
    }
    root(env.view().get::<Graphite>().0?)
}

/// Limit the selected wire and node card paints to the canvas, away from controls and menus.
pub(crate) fn graph_theme(ui: &egui::Ui, prefs: &Prefs) -> ThemeScope {
    let env = Env::of(ui);
    if !is_graphite(&env) {
        return ThemeScope::new();
    }

    let wire = env.tokens.color.accent.fill;
    let key = egui::Id::unique(("graphite-canvas", wire));
    ui.data_mut(|data| {
        if let Some(scope) = data.get_temp::<ThemeScope>(key) {
            return Some(scope);
        }

        let mut theme = super::app_theme(&super::selection(prefs).0, prefs.accent)?;
        theme.pins.get_mut(Mode::Dark).colors.extend([(LineMark, wire), (AccentIndicator, TEXT), (LineBorder, Rgba::TRANSPARENT), (TextMuted, TEXT)]);
        let scope = ThemeScope::new().theme(Arc::new(theme));
        data.insert_temp(key, scope.clone());
        Some(scope)
    })
    .unwrap_or_default()
}

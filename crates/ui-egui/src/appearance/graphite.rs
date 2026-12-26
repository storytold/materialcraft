//! MaterialCraft's dark palette. The ArtCraft light variant and other suite themes stay intact.

use craft_theme::{ColorToken::*, Contrast, Mode, Rgba, ThemeDef};
use craft_ui::contract::{MemoProps, ThemeScope};
use craft_ui::runtime::env::{Env, EnvValue};
use craft_ui::style::StyleCx;
use std::sync::{Arc, LazyLock};

use crate::state::Prefs;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, EnvValue, MemoProps)]
#[env(style)]
pub(super) struct Graphite(pub bool);

pub(crate) fn is_graphite(env: &Env) -> bool {
    let view = env.view();
    view.mode() == Mode::Dark && view.contrast() == Contrast::Standard && view.get::<Graphite>().0
}

pub(crate) fn is_graphite_style(cx: &StyleCx<'_>) -> bool {
    cx.mode() == Mode::Dark && cx.contrast() == Contrast::Standard && cx.env::<Graphite>().0
}

pub(super) const WINDOW: Rgba = Rgba::rgb(0x10, 0x10, 0x11);
pub(crate) const TITLE_TEXT: Rgba = Rgba::rgb(0xf5, 0xf5, 0xf6);
pub(crate) const DIM_ICON: Rgba = Rgba::rgb(0x89, 0x89, 0x8c);
pub(crate) const VIEWPORT_DIVIDER: Rgba = Rgba::rgb(0x12, 0x12, 0x14);
pub(super) const SECTION: Rgba = Rgba::rgb(0x2a, 0x2a, 0x2d);
pub(super) const PANEL_DIVIDER: Rgba = Rgba::rgb(0x30, 0x30, 0x33);
pub(crate) const FOOTER_SWATCH: Rgba = Rgba::rgb(0x28, 0x28, 0x2b);
pub(super) const TOOLBAR: Rgba = Rgba::rgb(0x21, 0x21, 0x23);
pub(crate) const ACCENT: Rgba = Rgba::rgb(0x41, 0x6b, 0x98);
pub(crate) const TEXT: Rgba = Rgba::rgb(0xd1, 0xd1, 0xd3);
const SECONDARY: Rgba = Rgba::rgb(0xaa, 0xaa, 0xad);
const FIELD_BORDER: Rgba = Rgba::rgb(0x32, 0x32, 0x35);

/// Keep the allocation stable across frames for the framework's theme cache.
pub(crate) static ROOT: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| {
    let mut theme = craft_theme::builtins().iter().find(|t| t.id.as_str() == super::ARTCRAFT)?.clone();
    theme.pins.get_mut(Mode::Dark).colors.extend([
        (SurfaceBackground, WINDOW),
        (SurfaceChrome, WINDOW),
        (SurfaceTitle, Rgba::rgb(0x1b, 0x1b, 0x1d)),
        (SurfacePanel, Rgba::rgb(0x20, 0x20, 0x22)),
        (SurfaceCanvas, Rgba::rgb(0x19, 0x19, 0x1a)),
        (SurfaceRaised, SECTION),
        (SurfaceControl, Rgba::rgb(0x32, 0x32, 0x35)),
        (SurfaceSunken, Rgba::rgb(0x15, 0x15, 0x17)),
        (LineDivider, WINDOW),
        (LineBorder, FIELD_BORDER),
        (LineControlEdge, FIELD_BORDER),
        (LineFocus, ACCENT),
        // The accent slider uses the button edge for its unfilled rail.
        (LineButtonEdge, Rgba::rgb(0x16, 0x16, 0x17)),
        (SurfaceKnob, ACCENT),
        (LineKnobEdge, Rgba::rgb(0x15, 0x15, 0x16)),
        (LineGrip, DIM_ICON),
        (TextNormal, TITLE_TEXT),
        (TextMuted, SECONDARY),
        (TextFaint, SECONDARY),
        (TextDisabled, Rgba::rgb(0x65, 0x65, 0x67)),
        (TextOnSelected, TITLE_TEXT),
        (TextOnAccentFill, Rgba::WHITE),
        (TextOnAccentIndicator, Rgba::WHITE),
        (StateSelected, ACCENT),
        (StateSelectedHover, Rgba::rgb(0x4a, 0x75, 0xa2)),
        (StateHover, Rgba::rgb(0x37, 0x37, 0x3b)),
        (StatePressed, Rgba::rgb(0x44, 0x44, 0x49)),
        (AccentIndicator, ACCENT),
        (AccentFill, ACCENT),
        (AccentSoft, ACCENT),
        (AccentOnSoft, Rgba::WHITE),
    ]);
    Some(Arc::new(theme))
});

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

        let mut theme = super::app_theme(&super::selection(prefs).0)?;
        theme.pins.get_mut(Mode::Dark).colors.extend([
            (LineMark, wire),
            (AccentIndicator, Rgba::rgb(0xec, 0xec, 0xee)),
            (LineBorder, Rgba::TRANSPARENT),
            (SurfaceRaised, Rgba::rgb(0x2d, 0x2d, 0x2e)),
            (TextMuted, TEXT),
        ]);
        let scope = ThemeScope::new().theme(Arc::new(theme));
        data.insert_temp(key, scope.clone());
        Some(scope)
    })
    .unwrap_or_default()
}

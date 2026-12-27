//! The app's look as the framework resolves it: theme defaults, the root environment and the interface fonts.

use craft_theme::{AppDefaults, AppSizes, ComponentSet, ModeChoice, Size, ThemeId, ThemePair};
use craft_ui::fonts::{FontRef, I18nScripts, Stack, UiFonts};
use craft_ui::runtime::env::{RootEnv, Scale};
use std::sync::{Arc, LazyLock};

use crate::i18n::{self, tr};
use crate::state::Prefs;
use crate::theme::Accent;

pub(crate) mod graphite;
pub(crate) use graphite::{graph_theme, is_graphite, is_graphite_style};

/// Dark uses the app palette on the ArtCraft theme. The other levels retain the suite palettes.
const PRO: &str = "craft.pro";
const ARTCRAFT: &str = "craft.artcraft";
const PRO_LIGHT_GRAY: &str = "craft.pro-light-gray";

/// A built-in theme's id; an id that fails the form check reads as the suite default rather than panicking.
fn theme(id: &str) -> ThemeId {
    ThemeId::parse(id).unwrap_or_else(|_| ThemeId::suite_default())
}

/// Keep MaterialCraft's library tile size and match PhotoCraft's dock columns and compact type.
/// Built once, so the root keeps one identity for the token cache.
fn app_sizes() -> &'static Arc<AppSizes> {
    static SIZES: LazyLock<Arc<AppSizes>> = LazyLock::new(|| Arc::new(AppSizes::parse_or_default(include_bytes!("sizes.json"))));
    &SIZES
}

/// What MaterialCraft shows where the suite has chosen nothing: the ArtCraft theme in both slots, dark, compact.
pub(crate) fn app_defaults() -> AppDefaults {
    AppDefaults {
        theme: ThemePair::same(theme(ARTCRAFT)),
        mode: ModeChoice::Dark,
        size: Size::Compact,
        sizes: AppSizes::clone(app_sizes()),
        set: ComponentSet::Creative,
    }
}

/// Brightness in Preferences, automation and legacy settings, from Dark through Light.
/// Graphite is the default Dark option. Saved theme IDs still refer to the same palettes.
pub(crate) fn brightness_choices() -> [(ThemePair, ModeChoice); 4] {
    [
        (ThemePair::same(theme(ARTCRAFT)), ModeChoice::Dark),
        (ThemePair::same(theme(PRO)), ModeChoice::Dark),
        (ThemePair::same(theme(PRO_LIGHT_GRAY)), ModeChoice::Light),
        (ThemePair::same(theme(PRO)), ModeChoice::Light),
    ]
}

/// The names of [`brightness_choices`], in the same order, in the UI language.
pub(crate) fn brightness_labels() -> [&'static str; 4] {
    [tr("Dark"), tr("Medium dark"), tr("Medium light"), tr("Light")]
}

fn selection(prefs: &Prefs) -> (ThemeId, ModeChoice, Size) {
    let defaults = app_defaults();
    let choice = &prefs.appearance;
    let pair = choice.theme.clone().unwrap_or(defaults.theme);
    let mode = choice.mode.unwrap_or(defaults.mode);
    // The root holds one theme: a light mode takes the light slot; dark and the OS's mode take the dark one, the
    // app's own fallback mode.
    let id = if mode == ModeChoice::Light { pair.light } else { pair.dark };
    (id, mode, choice.size.unwrap_or(defaults.size))
}

/// Dock bodies use the two bar surfaces for sections and tools. The outer shell keeps its window fill.
pub(crate) fn app_theme(id: &ThemeId, accent: Accent) -> Option<craft_theme::ThemeDef> {
    if id.as_str() == ARTCRAFT {
        let mut theme = graphite::root(accent)?.as_ref().clone();
        use craft_theme::ColorToken;
        theme.pins.get_mut(craft_theme::Mode::Dark).colors.extend([
            (ColorToken::SurfaceBackground, graphite::RAISED),
            (ColorToken::SurfaceChrome, graphite::PANEL),
            (ColorToken::LineDivider, graphite::RAISED),
        ]);
        return Some(theme);
    }

    craft_theme::builtins().iter().find(|theme| &theme.id == id).cloned()
}

/// Keep section and field glyphs independent of muted labels in the inspector.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct InspectorThemes {
    pub body: craft_ui::contract::ThemeScope,
    pub header: craft_ui::contract::ThemeScope,
    pub choices: craft_ui::contract::ThemeScope,
    pub choices_pressed: craft_ui::contract::ThemeScope,
    pub number_underline: Option<craft_theme::Rgba>,
}

/// All dock captions share the graphite surface, including detached graph windows.
pub(crate) fn dock_title_fill(env: &craft_ui::runtime::env::Env) -> craft_theme::Rgba {
    if is_graphite(env) {
        return env.tokens.color.surface.title;
    }

    let canvas = env.tokens.color.surface.canvas;
    if env.view().mode() == craft_theme::Mode::Dark && env.view().contrast() == craft_theme::Contrast::Standard {
        const GRAPHITE_LIGHTNESS: f64 = 0.92;
        let mut shade = canvas.to_oklch();
        shade.l *= GRAPHITE_LIGHTNESS;
        shade.to_rgba()
    } else {
        canvas
    }
}

/// Let the single gap between groups show through. A frame around each group would add
/// two more edges to the same split. Restore the original theme inside each panel.
pub(crate) fn dock_themes(ui: &egui::Ui, prefs: &Prefs) -> (craft_ui::contract::ThemeScope, craft_ui::contract::ThemeScope) {
    use craft_ui::contract::ThemeScope;
    let (id, _, _) = selection(prefs);
    let mode = craft_ui::runtime::env::Env::of(ui).view().mode();
    let key = egui::Id::unique(("dock-surfaces", &id, mode, prefs.accent));
    ui.data_mut(|data| {
        if let Some(scopes) = data.get_temp::<(ThemeScope, ThemeScope)>(key) {
            return Some(scopes);
        }
        let theme = app_theme(&id, prefs.accent)?;
        let mut shell = theme.clone();
        if id.as_str() == ARTCRAFT && mode == craft_theme::Mode::Dark {
            let colors = &mut shell.pins.get_mut(mode).colors;
            colors.insert(craft_theme::ColorToken::SurfaceBackground, graphite::WINDOW);
            colors.insert(craft_theme::ColorToken::LineDivider, graphite::WINDOW);
        }
        shell.pins.get_mut(mode).colors.insert(craft_theme::ColorToken::LineBorder, craft_theme::Rgba::TRANSPARENT);
        let scopes = (ThemeScope::new().theme(Arc::new(shell)), ThemeScope::new().theme(Arc::new(theme)));
        data.insert_temp(key, scopes.clone());
        Some(scopes)
    })
    .unwrap_or_default()
}

/// Match the toolbar's field wells while keeping the slider rail and disclosure ink local to Properties.
pub(crate) fn inspector_themes(ui: &egui::Ui, prefs: &Prefs) -> InspectorThemes {
    use craft_theme::ColorToken;
    use craft_ui::contract::ThemeScope;
    use craft_ui::runtime::env::Env;
    let env = Env::of(ui);
    let colors = &env.tokens.color;
    let canvas = colors.surface.canvas;
    let divider = colors.line.divider;
    let background = colors.surface.chrome;
    let band = colors.surface.background;
    // Keep a stronger theme rule, including high-contrast dividers.
    let darken = craft_theme::relative_luminance(canvas) < craft_theme::relative_luminance(divider)
        && craft_theme::contrast_ratio(canvas, background) > craft_theme::contrast_ratio(divider, background);
    let (id, _, _) = selection(prefs);
    let cx = craft_ui::style::StyleCx::of_env(ui.ctx(), &env);
    let (mode, contrast) = (cx.mode(), cx.contrast());
    let accent = colors.accent.indicator;
    let graphite = is_graphite(&env);
    let key = egui::Id::unique(("properties-theme", &id, env.tokens.key(), graphite));
    ui.data_mut(|data| {
        if let Some(themes) = data.get_temp::<InspectorThemes>(key) {
            return Some(themes);
        }
        let mut theme = app_theme(&id, prefs.accent)?;
        let pins = &mut theme.pins.get_mut(mode).colors;
        if contrast == craft_theme::Contrast::Standard {
            pins.insert(ColorToken::StateDisabledFill, colors.surface.sunken);
        }
        if !graphite && darken {
            pins.insert(ColorToken::LineDivider, canvas);
        }
        let body = ThemeScope::new().theme(Arc::new(theme.clone()));
        let (choices, choices_pressed) = if graphite {
            // In a segmented row the buttons already rest on the raised gray.
            let mut choices = theme.clone();
            choices.pins.get_mut(mode).colors.extend([
                (ColorToken::StateHover, colors.state.pressed),
                (ColorToken::LineControlEdge, craft_theme::Rgba::TRANSPARENT),
                (ColorToken::AccentBorder, craft_theme::Rgba::TRANSPARENT),
            ]);
            let rest = ThemeScope::new().theme(Arc::new(choices.clone()));
            let pressed = choices.pins.get_mut(mode);
            pressed.colors.insert(ColorToken::StatePressed, canvas);
            pressed.refs.insert(ColorToken::AccentFillPressed, ColorToken::StatePressed);
            (rest, ThemeScope::new().theme(Arc::new(choices)))
        } else {
            (ThemeScope::default(), ThemeScope::default())
        };
        let pins = &mut theme.pins.get_mut(mode).colors;
        let text = craft_theme::ensure_contrast(colors.text.normal, band, craft_theme::text_contrast_min(contrast));
        let disclosure = if graphite { text } else { craft_theme::ensure_contrast(accent, band, craft_theme::non_text_contrast_min(contrast)) };
        pins.insert(ColorToken::TextNormal, text);
        pins.insert(ColorToken::TextMuted, disclosure);
        let themes = InspectorThemes {
            body,
            choices,
            choices_pressed,
            header: ThemeScope::new().theme(Arc::new(theme)),
            number_underline: graphite.then_some(colors.surface.sunken),
        };
        data.insert_temp(key, themes.clone());
        Some(themes)
    })
    .unwrap_or_default()
}

/// Resolve swatches for the staged brightness, including the theme's actual default.
/// Cache the small palette so opening the list does not rebuild a theme for every row or frame.
pub(crate) fn accent_swatches(ui: &egui::Ui, prefs: &Prefs) -> [egui::Color32; Accent::ALL.len()] {
    use craft_theme::{Appearance, Contrast, Mode};
    let (id, mode, size) = selection(prefs);
    let light = mode == ModeChoice::Light;
    let key = egui::Id::unique(("accent-swatches", &id, light, size));
    if let Some(swatches) = ui.data(|data| data.get_temp(key)) {
        return swatches;
    }
    if id.as_str() == ARTCRAFT && mode == ModeChoice::Dark {
        let swatches = Accent::ALL.map(|accent| craft_ui::style::rgba_color(graphite::accent_fill(accent)));
        ui.data_mut(|data| data.insert_temp(key, swatches));
        return swatches;
    }
    let theme = app_theme(&id, Accent::Theme);
    let appearance = Appearance {
        mode: if light { Mode::Light } else { Mode::Dark },
        contrast: Contrast::Standard,
        size,
        text_size: Default::default(),
        reduced_motion: false,
    };
    let swatches = Accent::ALL.map(|accent| {
        let Some(theme) = &theme else { return accent.colors(!light).0 };
        let accented = accent.seeds().map(|seeds| theme.with_accents(seeds));
        let colors = craft_theme::resolve(accented.as_ref().unwrap_or(theme), appearance, None).tokens.color;
        craft_ui::style::rgba_color(colors.accent.fill)
    });
    ui.data_mut(|data| data.insert_temp(key, swatches));
    swatches
}

/// The root environment each frame, including the app's repeating shortcuts and number fields that keep Enter.
pub(crate) fn root_env(prefs: &Prefs) -> RootEnv {
    let (id, mode, density) = selection(prefs);
    let seeds = if id.as_str() == ARTCRAFT && mode == ModeChoice::Dark { None } else { prefs.accent.seeds() };
    let mut root = RootEnv::new().theme(id).mode(mode).density(density).scale(Scale::new(prefs.ui_scale)).accents(seeds);
    root.sizes = app_sizes().clone();
    if root.theme_id().as_str() == ARTCRAFT
        && let Some(theme) = graphite::root(prefs.accent)
    {
        root.set_library_theme(Arc::clone(theme));
        root.values.set(graphite::Graphite(Some(prefs.accent)));
        root.values.set(craft_ui::buttons::ActiveLook::Solid);
        root.values.set(craft_ui::style::TrackFill::Accent);
        if mode == ModeChoice::Dark {
            root.sizes = graphite::sizes().clone();
            root.values.set(craft_ui::dialog::DialogHeaderLook::Band);
            root.values.set(craft_ui::runtime::env::LayerSize::Root);
        }
    }
    // App shortcuts repeat while held, as a held zoom key keeps zooming.
    root.shortcuts_repeat = true;
    // Enter in a number field commits it and leaves the window open, as production's windows never closed on Enter.
    root.values.set(craft_ui::text::NumberEnter::Commits);
    root.values.set(craft_ui::style::ScrollBarRest::Solid);
    root
}

/// The interface fonts, with the interface language.
pub(crate) fn ui_fonts() -> UiFonts<'static> {
    let fonts = UiFonts::new(&I18nScripts).ui_language(i18n::current().code);
    #[cfg(graphite_fonts)]
    let fonts = {
        use craft_ui::fonts::Family;
        use egui::FontData;

        let regular = include_bytes!(concat!(env!("GRAPHITE_FONTS"), "/inter/Inter_400Regular.ttf"));
        let bold = include_bytes!(concat!(env!("GRAPHITE_FONTS"), "/inter/Inter_700Bold.ttf"));
        fonts
            .app_face("Inter Regular", FontData::from_static(regular), &[FontRef::proportional()])
            .app_face("Inter Bold", FontData::from_static(bold), &[FontRef::named(craft_ui::fonts::SEMIBOLD)])
            .family(Family::named(craft_ui::fonts::SEMIBOLD).weight(700))
    };
    fonts
}

/// The interface font stack: [`ui_fonts`] with the Phosphor icon faces right after the first face of each family the
/// type roles draw with (the proportional one and the semibold ones, which titles and headings use), ahead of the
/// system fonts, so a system face with private-use glyphs never draws the app's icons. A family the stack doesn't
/// have is left out: given only icon faces, its text would draw nothing.
pub(crate) fn ui_font_stack() -> Stack {
    let mut stack = ui_fonts().stack();
    #[cfg(graphite_fonts)]
    {
        // Keep the default monospace symbol and emoji fallbacks available to native diagnostics.
        let mono = include_bytes!(concat!(env!("GRAPHITE_FONTS"), "/dm-mono/DMMono_400Regular.ttf"));
        stack.insert(&FontRef::monospace(), 0, "DM Mono", egui::FontData::from_static(mono));
    }
    let families = [FontRef::proportional(), FontRef::named(craft_ui::fonts::SEMIBOLD), FontRef::named(craft_ui::fonts::TAB_TITLE)];
    let families: Vec<FontRef> = families.into_iter().filter(|family| !stack.chain(family).is_empty()).collect();
    for (name, data) in crate::theme::icon_faces() {
        let data = std::sync::Arc::unwrap_or_clone(data);
        for family in &families {
            stack.insert(family, 1, &name, data.clone());
        }
    }
    stack
}

#[cfg(test)]
#[path = "appearance.test.rs"]
mod tests;

#[cfg(test)]
mod light_tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use crate::{MaterialCraftApp, UiState};

    /// Switched to the light level while running, the Explorer's empty area paints light, not the dark it had.
    #[test]
    fn the_explorer_turns_light_with_the_light_level() {
        let app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        let mut harness = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).wgpu().build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
            app
        });
        harness.run_steps(4);
        crate::settings::apply_brightness(&mut harness.state_mut().ui, serde_json::json!("light"));
        harness.run_steps(6);
        let list = harness.query_all_by_label("Explorer").map(|node| node.rect()).max_by(|a, b| a.area().total_cmp(&b.area())).expect("the Explorer");
        let image = harness.render().expect("a rendered frame");
        let scale = image.width() as f32 / 1440.0;
        let (x, y) = (((list.center().x) * scale) as u32, ((list.max.y - 6.0) * scale) as u32);
        let [r, g, b, _] = image.get_pixel(x, y).0;
        let luma = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
        assert!(luma > 150.0, "the Explorer's empty area is light: rgb({r}, {g}, {b}) at {x},{y} in {list:?}");
    }
}

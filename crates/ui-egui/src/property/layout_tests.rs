//! Opening resource pickers from node properties.

use std::sync::Arc;

use crate::{MaterialCraftApp, UiState};
use craft_host::{PickKind, Picked, ScriptedFiles};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT as _, Queryable};
use serde_json::json;

/// The panel's width, as narrow as a docked Properties panel usually is.
const WIDTH: f32 = 320.0;

/// The Properties panel showing what `app` inspects. Set `MC_SNAPSHOT_DIR` to also render it to `<dir>/properties-<name>.png`.
fn panel(app: MaterialCraftApp, name: &str) -> Harness<'static, MaterialCraftApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, 1600.0))
        .with_pixels_per_point(1.0)
        .with_context_setup(super::input::install_decimal_point_runtime)
        .build_ui_state(|ui, app: &mut MaterialCraftApp| super::show(app, ui), app);

    harness.run();

    if let Some(dir) = std::env::var_os("MC_SNAPSHOT_DIR") {
        let image = harness.render().expect("render");
        image.save(std::path::Path::new(&dir).join(format!("properties-{name}.png"))).expect("save");
    }

    harness
}

fn verify_resource_picker(node_definition: &str, import_label: &str, other_label: &str, expected_extension: &str, other_extension: &str) {
    let files = Arc::new(ScriptedFiles::held());
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.host = Arc::new(app.host.with_files(files.clone()));
    let id = app.run("graph.node.add", json!({"def": node_definition})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [id]})).unwrap();
    let mut harness = panel(app, node_definition);
    let button = |label| By::new().role(Role::Button).label(crate::i18n::tr(label));

    harness.get(button(import_label)).focus();
    harness.run();
    assert!(harness.get(button(import_label)).is_focused());
    assert!(harness.query(button(other_label)).is_none());

    harness.key_press(egui::Key::Enter);
    harness.run();

    let requests = files.requests();
    let [request] = requests.as_slice() else { panic!("expected one file picker, got {requests:?}") };

    let mut extensions = request.filters.iter().flat_map(|filter| &filter.extensions);
    assert_eq!(request.kind, PickKind::Open);
    assert!(extensions.clone().any(|extension| extension == expected_extension), "{request:?}");
    assert!(!extensions.any(|extension| extension == other_extension), "{request:?}");

    assert!(files.answer(Picked::Cancelled).is_some());
    crate::native_dialogs::poll(harness.state_mut());
    assert!(!crate::native_dialogs::pending(harness.state()));
}

#[test]
fn svg_resource_picker_opens_an_svg_file_dialog() {
    verify_resource_picker("svg", "Import SVG...", "Import bitmap...", "svg", "png");
}

#[test]
fn bitmap_resource_picker_opens_a_bitmap_file_dialog() {
    verify_resource_picker("bitmap", "Import bitmap...", "Import SVG...", "png", "svg");
}

/// The Properties panel for a node of `def` in a material graph.
fn node_of(def: &str) -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = app.run("graph.node.add", json!({"def": def})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [id]})).unwrap();
    panel(app, def)
}

/// The real dock shares pointer handling among its controls. A standalone panel misses the
/// brief popup on the first pressed frame, as does checking only after the button comes up.
#[test]
fn inherited_dropdowns_stay_closed_on_press_and_allow_picks_once_absolute() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    app.ui.windows.home = false;
    let id = app.run("graph.node.add", json!({"def":"bitmap"})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [id]})).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1440.0)).build_eframe(move |cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
        app
    });
    h.run_steps(6);
    // The first three are inherited. The bitmap's Stretch resize mode disables the entire Alignment row.
    for label in ["Output format", "Pixel ratio", "Tiling mode", "Alignment"] {
        let field = h.get_by_role_and_label(Role::ComboBox, label);
        assert!(field.accesskit_node().is_disabled(), "{label} should be disabled");
        let pos = field.rect().center();
        h.event(egui::Event::PointerMoved(pos));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
            assert!(h.query_by_role_and_label(Role::ListBox, label).is_none(), "{label} opened while disabled");
        }
    }

    h.get_by_role_and_label(Role::Button, "Tiling mode inheritance: Relative to parent").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::MenuItemRadio, "Absolute").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, "Tiling mode").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::ListBoxOption, "No tiling").click();
    h.run_steps(3);
    assert_eq!(h.state().session.graph().unwrap().node(materialcraft_engine::core::NodeId(id)).unwrap().base.tiling, [false, false]);
}

#[test]
fn section_bands_keep_titles_and_disclosures_readable_in_each_theme() {
    use craft_ui::contract::ShowContainer as _;
    use craft_ui::layout_components::Stack;
    use craft_ui::runtime::env::Env;

    let ctx = egui::Context::default();
    MaterialCraftApp::install_headless_runtime(&ctx, None).unwrap();
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    for (pair, mode) in crate::appearance::brightness_choices() {
        app.ui.prefs.appearance.theme = Some(pair);
        app.ui.prefs.appearance.mode = Some(mode);
        eframe::App::raw_input_hook(&mut app, &ctx, &mut egui::RawInput::default());
        let mut ratios = None;
        // The token check has no renderer to consume the font atlas upload.
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let themes = crate::appearance::inspector_themes(ui, &app.ui.prefs);
            Stack::new().theme(themes.header).show(ui, |ui, _| {
                let env = Env::of(ui);
                let colors = &env.tokens.color;
                let contrast = |ink| craft_theme::contrast_ratio(ink, colors.surface.background);
                let dock = craft_theme::contrast_ratio(colors.text.normal, crate::appearance::dock_title_fill(&env));
                ratios = Some((dock, contrast(colors.text.normal), contrast(colors.text.muted)));
            });
        })
        .textures_delta
        .clear();
        let (dock, title, disclosure) = ratios.unwrap();
        assert!(dock >= 4.5 && title >= 4.5 && disclosure >= 3.0, "{mode:?} dock {dock}, title {title}, disclosure {disclosure}");
    }
}

fn divider_rows(h: &Harness<'_, MaterialCraftApp>, bounds: egui::Rect) -> Vec<f32> {
    fn rules(shape: &egui::Shape, width: f32, rows: &mut Vec<f32>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| rules(shape, width, rows)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().for_each(|part| rules(&part.shape, width, rows)),
            egui::Shape::LineSegment { points: [a, b], .. } if a.y == b.y && (a.x - b.x).abs() > width * 0.8 => rows.push(a.y),
            _ => {}
        }
    }

    let mut rows = Vec::new();
    for part in &h.output().shapes {
        rules(&part.shape, bounds.width(), &mut rows);
    }
    rows.retain(|y| bounds.y_range().contains(*y));
    rows
}

fn graphite_blur() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("graph.node.add", json!({"def": "blur"})).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(WIDTH, 1200.0))
        .with_context_setup(|ctx| {
            MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
            craft_ui::shell::embed::before_input(ctx, |_| craft_ui::runtime::frame::FrameInput::new(crate::appearance::root_env(&Default::default())));
        })
        .build_ui_state(|ui, app: &mut MaterialCraftApp| super::show(app, ui), app);
    h.run();
    h
}

fn slider_marks(h: &Harness<'_, MaterialCraftApp>, bounds: egui::Rect) -> Vec<(egui::Rect, egui::Color32)> {
    fn collect(shape: &egui::Shape, bounds: egui::Rect, out: &mut Vec<(egui::Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|part| collect(part, bounds, out)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().for_each(|part| collect(&part.shape, bounds, out)),
            egui::Shape::Rect(r) if bounds.contains(r.rect.center()) && (r.rect.width() - r.rect.height()).abs() <= 1.0 => {
                out.push((r.rect, r.fill));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for entry in &h.output().shapes {
        collect(&entry.shape, bounds, &mut out);
    }
    out
}

#[test]
fn a_slider_readout_uses_the_numeric_face_at_rest() {
    fn readout(shape: &egui::Shape, field: egui::Rect) -> Option<&egui::epaint::TextShape> {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|part| readout(part, field)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().find_map(|part| readout(&part.shape, field)),
            egui::Shape::Text(text) if field.contains(text.galley.rect.translate(text.pos.to_vec2()).center()) => Some(text),
            _ => None,
        }
    }
    let h = graphite_blur();
    let field = h.get_by_role_and_label(Role::SpinButton, "Intensity").rect();
    let number = h.output().shapes.iter().find_map(|entry| readout(&entry.shape, field)).expect("painted value");
    assert!(number.galley.job.sections.iter().all(|part| part.format.font_id.family == egui::FontFamily::Monospace));
}

#[test]
fn a_slider_loses_its_accent_while_linked() {
    let mut h = graphite_blur();
    let height = h.get_by_role_and_label(Role::Slider, "Height");
    assert!(height.accesskit_node().is_disabled());
    let thumb =
        |h: &Harness<'_, MaterialCraftApp>, bounds| slider_marks(h, bounds).into_iter().map(|(_, ink)| ink).find(|ink| ink.a() == u8::MAX).expect("thumb");
    let linked = thumb(&h, height.rect());
    h.get_by_role_and_label(Role::Button, "Link width and height").click();
    h.run();
    let height = h.get_by_role_and_label(Role::Slider, "Height");
    assert!(!height.accesskit_node().is_disabled());
    let unlocked = thumb(&h, height.rect());
    assert!(unlocked.b() > unlocked.r());
    assert!(linked.r().abs_diff(linked.b()) < unlocked.r().abs_diff(unlocked.b()) / 4);
}

#[test]
fn hovering_a_slider_changes_the_thumb_fill_without_adding_a_ring() {
    let mut h = graphite_blur();
    let slider = h.get_by_role_and_label(Role::Slider, "Intensity");
    let bounds = slider.rect();
    let idle = slider_marks(&h, bounds);
    slider.hover();
    h.run();
    let hovered = slider_marks(&h, bounds);
    assert_eq!(idle.len(), hovered.len(), "hover added an extra mark");
    assert!(idle.iter().zip(&hovered).any(|((a, old), (b, new))| a == b && old != new && *new == egui::Color32::WHITE));

    h.event(egui::Event::PointerButton { pos: bounds.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    let pressed = slider_marks(&h, bounds);
    assert_eq!(idle.len(), pressed.len());
    assert!(pressed.iter().any(|(_, ink)| *ink == egui::Color32::WHITE));
}

#[test]
fn focusing_a_slider_number_replaces_its_underline_without_moving_the_control() {
    let mut h = graphite_blur();
    let field = h.get_by_role_and_label(Role::SpinButton, "Intensity");
    let bounds = field.rect();
    let underline = bounds.with_min_y(bounds.center().y + bounds.height() / 4.0);
    assert!(!divider_rows(&h, underline).is_empty());

    field.focus();
    h.run();

    let focused = h.get_all(By::new().label("Intensity")).find(|node| matches!(node.accesskit_node().role(), Role::SpinButton | Role::TextInput)).unwrap();
    assert!(focused.is_focused());
    assert_eq!(focused.rect(), bounds);
    assert!(divider_rows(&h, underline).is_empty());
}

#[test]
fn graph_attributes_have_space_before_physical_size_and_no_variable_dividers() {
    let h = panel(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()), "attributes");
    let attributes = h.get_by_role_and_label(Role::Group, "Attributes").rect();
    let group = h.get_by_role_and_label(Role::TextInput, "Group").rect();
    let physical = h.get_by_role_and_label(Role::Heading, "PHYSICAL SIZE (CM)").rect();
    let last_axis = h.get_by_role_and_label(Role::Slider, "Z physical size").rect();
    assert!(physical.top() > group.bottom());
    assert!(attributes.contains(last_axis.center()));
    assert!(divider_rows(&h, attributes).is_empty());
}

#[test]
fn section_bands_touch_and_only_adjacent_variables_have_dividers() {
    let h = node_of("normal");
    let base = h.get_by_role_and_label(Role::Group, "Base parameters").rect();
    assert!(h.get_by_role_and_label(Role::Button, "BASE PARAMETERS").rect().left() > base.left());
    let specific = h.get_by_role_and_label(Role::Group, "Specific parameters").rect();
    let inputs = h.get_by_role_and_label(Role::Group, "Value inputs").rect();
    let header = |name| h.get_by_role_and_label(Role::Heading, name).rect();
    let dock_height = craft_ui::style::StyleCx::with_root(&h.ctx, |cx| cx.tokens.size.panel_header);
    for (top, title) in [(base.top(), "BASE PARAMETERS"), (base.bottom(), "SPECIFIC PARAMETERS"), (specific.bottom(), "VALUE INPUTS")] {
        let band = header(title);
        assert!((band.top() - top).abs() < 1.0, "{title} starts at {}, expected {top}", band.top());
        assert!((band.height() - dock_height).abs() < 1.0, "{title} height differs from the dock title");
    }

    let base_lines = divider_rows(&h, base);
    let specific_lines = divider_rows(&h, specific);
    assert_eq!(base_lines.len(), 5, "six base variables, including two with paired axes");
    assert_eq!(specific_lines.len(), 2, "three specific variables");
    assert!(divider_rows(&h, inputs).is_empty());
    let intensity = h.get_by_role_and_label(Role::Slider, "Intensity").rect();
    let next = h.get_by_role_and_label(Role::Button, "Parameter actions: Normal format").rect();
    let space_above = specific_lines[0] - intensity.bottom();
    let space_below = next.top() - specific_lines[0];
    assert!(space_above > 0.0 && (space_above - space_below).abs() < 1.0);
}

#[test]
fn a_missing_function_result_is_announced_from_the_base_header_until_recooked() {
    use materialcraft_engine::core::{FunctionGraph, Value};

    let mut h = node_of("value_processor");
    let id = h.state().session.selection[0];
    h.state_mut().session.cook();
    h.run();
    let warning = h.state().session.cooked.nodes[&id].error.clone().unwrap();
    let warning = crate::i18n::tr(&warning);
    let base = h.get_by_role_and_label(Role::Group, "Base parameters");
    let button = base.get_by_role_and_label(Role::Button, warning);
    assert!(button.rect().center().x > base.rect().center().x);
    button.focus();
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, warning).is_focused());
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().status, warning);

    let target = json!({"kind": "parameter", "node": id, "parameter": "function"});
    let function = FunctionGraph::constant(Value::Int(1));
    h.state_mut().run("graph.function.set", json!({"target": target, "function": function})).unwrap();
    h.state_mut().session.cook();
    h.run();
    assert!(h.state().session.cooked.nodes[&id].error.is_none());
    assert!(h.query_by_role_and_label(Role::Button, warning).is_none());
}

#[test]
fn composite_editors_include_their_color_alpha_and_interpolation_controls() {
    let mut blend = node_of("blend");
    let id = blend.state().session.selection[0];
    let alpha = |app: &MaterialCraftApp| app.session.graph().unwrap().node(id).unwrap().params.get("alpha").and_then(|v| v.as_bool()).unwrap_or(true);
    let original = alpha(blend.state());
    blend.get_by_role_and_label(Role::CheckBox, "Alpha blending").click();
    blend.run();
    assert_ne!(alpha(blend.state()), original);
    blend.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(alpha(blend.state()), original);

    for (def, name) in [("bitmap", "Color space"), ("gradient_map", "Interpolation")] {
        let panel = node_of(def);
        let option = panel.get_by_role_and_label(Role::ComboBox, name);
        assert!(!option.accesskit_node().is_disabled(), "{def} needs an editable {name}");
    }
}

#[test]
fn a_node_header_can_add_a_typed_input_or_prepare_an_exposure_without_committing_it() {
    use materialcraft_engine::core::ValueType;

    let mut h = node_of("blur");
    let id = h.state().session.selection[0];
    h.get_by_role_and_label(Role::Button, "Add value input").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.get_by_role_and_label(Role::MenuItem, "Float2").click();
    h.run();
    assert!(h.state().session.graph().unwrap().node(id).unwrap().input_values.values().any(|kind| *kind == ValueType::Float2));
    h.state_mut().run("edit.undo", json!({})).unwrap();
    h.run();
    assert!(h.state().session.graph().unwrap().node(id).unwrap().input_values.is_empty());

    h.get_by_role_and_label(Role::Button, "Expose as new graph input").click();
    h.run();
    h.get_by_role_and_label(Role::MenuItem, "Intensity").click();
    h.run();
    assert!(h.state().expose_parameter_dialog.is_some());
    assert!(h.state().session.graph().unwrap().exposed.is_empty());
}

#[test]
fn both_gradient_editors_set_the_same_addressing_flag() {
    for def in ["gradient_map", "gradient_dynamic"] {
        let mut h = node_of(def);
        let id = h.state().session.selection[0];
        for (label, repeat) in [("Repeat", true), ("Clamp", false)] {
            h.get_by_label(label).click();
            h.run();
            let node = h.state().session.graph().unwrap().node(id).unwrap();
            assert_eq!(node.params["repeat"].as_bool(), Some(repeat), "{def} {label}");
        }
    }
}

#[test]
fn editing_node_pixel_height_preserves_pixel_width_and_output_dimensions() {
    let mut h = node_of("uniform");
    let id = h.state().session.selection[0];
    let base = |app: &MaterialCraftApp| app.session.graph().unwrap().node(id).unwrap().base.clone();
    let before = base(h.state());
    h.get_by_role_and_label(Role::SpinButton, "Pixel height").click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("2.375".into()));
    h.key_press(egui::Key::Enter);
    h.run();

    let after = base(h.state());
    assert_eq!(after.pixel_size, [before.pixel_size[0], 2.375]);
    assert_eq!(after.size, before.size);
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(base(h.state()), before);
}

#[test]
fn combined_grayscale_weights_replace_the_overridden_channel_sliders_until_reset() {
    use materialcraft_engine::core::{FunctionGraph, Value};
    let mut h = node_of("grayscale_conversion");
    let id = h.state().session.selection[0];
    let function = FunctionGraph::constant(Value::Float4([0.3, 0.2, 0.4, 0.1]));
    h.state_mut().run("graph.node.function", json!({"id": id.0, "param": "weights", "function": function})).unwrap();
    h.run();
    assert!(h.query_by_role_and_label(Role::Button, "Parameter actions: RGBA weights").is_some());
    assert!(h.query_by_role_and_label(Role::Slider, "Red weight").is_none());

    h.state_mut().run("graph.node.reset", json!({"id": id.0, "param": "weights"})).unwrap();
    h.run();
    assert!(h.query_by_role_and_label(Role::Slider, "Red weight").is_some());
}

#[test]
fn curve_drag_through_a_rounded_level_updates_live_and_undoes_once() {
    use materialcraft_engine::core::{Curve, CurvePoint, NodeId, Value};
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = NodeId(app.run("graph.node.add", json!({"def": "curve"})).unwrap()["id"].as_u64().unwrap());
    let middle = CurvePoint { right: Some([0.7, 0.55]), ..CurvePoint::new(0.5, 0.5) };
    let initial = Value::Curve(Curve { points: vec![CurvePoint::new(0.0, 0.0), middle, CurvePoint::new(1.0, 1.0)] });
    app.run("graph.node.param", json!({"id": id.0, "param": "curve", "value": initial})).unwrap();
    app.run("graph.select", json!({"ids": [id.0]})).unwrap();
    let mut h = panel(app, "curve-drag");
    let point = |label| h.get_by_role_and_label(Role::GraphicsObject, label).rect().center();
    let (first, start, last) = (point("Point 1 of 3"), point("Point 2 of 3"), point("Point 3 of 3"));
    let at = |level| egui::pos2(start.x, first.y + (last.y - first.y) * level);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.event(egui::Event::PointerMoved(start));
    h.step();
    h.event(button(start, true));
    h.step();

    // A normalized f32 value of 0.253 scales back to slightly below 253
    for level in [0.3, 0.253, 0.24] {
        h.event(egui::Event::PointerMoved(at(level)));
        h.step();
        let Value::Curve(curve) = &h.state().session.graph().unwrap().node(id).unwrap().params["curve"] else { panic!("expected curve") };

        assert_eq!(curve.points[1].y, level);
        assert_eq!(curve.points[1].right, middle.right);
    }
    h.event(button(at(0.24), false));
    h.step();

    assert_ne!(h.state().session.graph().unwrap().node(id).unwrap().params["curve"], initial);
    h.state_mut().run("edit.undo", json!({})).unwrap();

    assert_eq!(h.state().session.graph().unwrap().node(id).unwrap().params["curve"], initial);
}

#[test]
fn the_value_input_shows_its_default_in_a_group_without_an_image_usage() {
    let harness = node_of("input_value");

    assert!(harness.query_all_by_label("Specific parameters").count() > 0, "value controls sit in the port-specific group");
    assert!(harness.query_all_by_label("Default value").count() > 0, "the default value row is shown");
    let track = harness.get_by_role_and_label(Role::Slider, "Value");

    assert_eq!((track.accesskit_node().min_numeric_value(), track.accesskit_node().max_numeric_value()), (Some(0.0), Some(1.0)));
    assert!(harness.query_all_by_label("Component Usage").count() == 0, "an image usage does not apply to a value");
    assert!(harness.query_by_role_and_label(Role::TextInput, "Identifier").is_some(), "the Attributes group exposes the port identifier");
}

#[test]
fn a_value_input_can_switch_to_text_and_undo_to_its_numeric_widget() {
    let mut h = node_of("input_value");
    let id = h.state().session.selection[0];
    h.get_by_role_and_label(Role::ComboBox, "Value type").click();
    h.run();
    h.get_by_role_and_label(Role::ListBoxOption, "String").click();
    h.run();

    let node = h.state().session.graph().unwrap().node(id).unwrap();
    assert!(matches!(node.params.get("default"), Some(materialcraft_engine::core::Value::Text(_))));
    assert!(h.query_by_role_and_label(Role::TextInput, "Value").is_some());
    h.state_mut().run("edit.undo", json!({})).unwrap();
    h.run();
    assert!(h.query_by_role_and_label(Role::Slider, "Value").is_some());
}

#[test]
fn the_value_input_track_uses_its_authored_range() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("graph.exposed.add", json!({"id": "amount", "label": "Amount", "default": 0.25, "min": -7.0, "max": 42.0})).unwrap();
    app.run("graph.node.add", json!({"def": "input_value", "params": {"identifier": "amount"}})).unwrap();
    let harness = panel(app, "input_value");
    let track = harness.get_by_role_and_label(Role::Slider, "Value");

    assert_eq!((track.accesskit_node().min_numeric_value(), track.accesskit_node().max_numeric_value()), (Some(-7.0), Some(42.0)));
}

#[test]
fn a_value_input_shows_no_image_base_parameters() {
    assert!(node_of("transformation").query_all_by_label("Base parameters").count() > 0, "an image node shows its base parameters");
    assert!(node_of("input_value").query_all_by_label("Base parameters").count() == 0, "a value input makes no image");
}

#[test]
fn a_dot_shows_no_image_base_parameters() {
    assert!(node_of("transformation").query_all_by_label("Base parameters").count() > 0, "an image node shows its base parameters");
    assert!(node_of("dot").query_all_by_label("Base parameters").count() == 0, "a reroute makes no image of its own");
}

#[test]
fn a_directional_filter_can_measure_its_dial_in_a_docked_panel() {
    let harness = node_of("directional_warp");

    assert!(harness.query_by_role_and_label(Role::Slider, "Intensity").is_some());
}

fn input_with_widget(code: u32, default: &str, name: &str, options: &[(&str, &str)]) -> Harness<'static, MaterialCraftApp> {
    let options: String = options.iter().map(|(key, value)| format!(r#"<option><name v="{key}"/><value v="{value}"/></option>"#)).collect();
    let xml = format!(
        r#"<package><content><graph><identifier v="Controls"/><paraminputs><paraminput>
        <identifier v="amount"/><uid v="31"/><isConnectable v="1"/><type v="{code}"/><defaultValue>{default}</defaultValue>
        <defaultWidget><name v="{name}"/><options>{options}</options></defaultWidget></paraminput></paraminputs>
        <compNodes><compNode><uid v="32"/><compImplementation><compInputBridge><entry v="31"/></compInputBridge></compImplementation>
        </compNode></compNodes></graph></content></package>"#
    );
    let package = materialcraft_engine::formats::sbs::read_sbs(xml.as_bytes(), "controls.sbs", &|_| None).unwrap().pkg;
    let id = package.graphs[0].nodes[0].id;
    let mut app = MaterialCraftApp::headless(materialcraft_engine::Session::new(package), UiState::default());
    app.run("graph.select", json!({"ids": [id.0]})).unwrap();
    panel(app, name)
}

#[test]
fn connectable_slider_shows_the_authored_track_and_precision_with_a_soft_limit() {
    let harness = input_with_widget(256, r#"<constantValueFloat1 v="3.125"/>"#, "slider", &[("min", "-2"), ("max", "4"), ("step", "0.125"), ("clamp", "0")]);
    let track = harness.get_by_role_and_label(Role::Slider, "Value");

    assert_eq!((track.accesskit_node().min_numeric_value(), track.accesskit_node().max_numeric_value()), (Some(-2.0), Some(4.0)));
    assert!(harness.get_all(By::new().label("Value")).any(|control| control.value().as_deref() == Some("3.125")));
}

#[test]
fn connectable_integer_menu_shows_the_label_of_its_stored_value() {
    let harness = input_with_widget(16, r#"<constantValueInt1 v="40"/>"#, "dropdownlist", &[("parameters", "1;10;Fast;40;Fine detail")]);
    let dropdown = harness.get_by_role_and_label(Role::ComboBox, "Value");

    assert_eq!(dropdown.value().as_deref(), Some("Fine detail"));
    assert!(harness.query_all_by_role(Role::Slider).next().is_none());
}

#[test]
fn a_connectable_numeric_input_field_does_not_gain_a_slider() {
    let harness = input_with_widget(16, r#"<constantValueInt1 v="7"/>"#, "inputfield", &[("min", "2"), ("max", "9"), ("clamp", "1")]);
    let field = harness.get_by_role_and_label(Role::SpinButton, "Value");

    assert_eq!(field.accesskit_node().numeric_value(), Some(7.0));
    assert!(harness.query_all_by_role(Role::Slider).next().is_none());
}

#[test]
fn sharpen_offers_both_alpha_modes_before_an_image_is_connected() {
    let harness = node_of("sharpen");
    for mode in ["Preserve alpha", "Sharpen alpha"] {
        let entry = harness.get(By::new().label(mode));

        assert!(!entry.accesskit_node().is_disabled());
    }
}

#[test]
fn uniform_base_parameters_show_each_caption_once_and_the_parent_scale_for_both_axes() {
    let mut h = node_of("uniform");
    for label in ["Random seed", "Pixel ratio", "Width", "Height"] {
        assert_eq!(h.query_all(By::new().role(Role::Label).label(label)).count(), 1, "{label}");
    }
    for label in ["Width", "Height", "Random seed"] {
        assert!(h.query_by_role_and_label(Role::Slider, label).is_some(), "{label}");
    }
    assert_eq!(h.query_all(By::new().role(Role::Label).label("Parent x 1")).count(), 2);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Pixel ratio").is_some());
    let base = h.get_by_role_and_label(Role::Group, "Base parameters");

    assert!(base.query_by_role_and_label(Role::Label, "Value").is_none());

    let id = h.state().session.selection[0];
    h.state_mut().run("graph.node.base", json!({"id":id.0,"param":"randomseed","value":1000})).unwrap();
    h.run();

    assert_eq!(h.get_by_role_and_label(Role::Slider, "Random seed").accesskit_node().numeric_value(), Some(1000.0));
    let randomize = h.get_by_role_and_label(Role::Button, "New random seed");
    let actions = h.get_by_role_and_label(Role::Button, "Parameter actions: Random seed").rect();

    assert!(randomize.rect().right() <= actions.left() && randomize.rect().y_range().intersects(actions.y_range()));
    randomize.click();
    h.run();

    assert_ne!(h.state().session.graph().unwrap().node(id).unwrap().base.seed, 1000);
}

#[test]
fn port_table_titles_are_plain_text_and_the_metadata_action_fits_the_section_band() {
    let mut h = node_of("output");
    let add = h.get_by_role_and_label(Role::Button, "Add metadata");
    let band = h.get_by_role_and_label(Role::Heading, "CONDITIONS").rect();

    assert!(add.rect().height() <= band.height() + 1.0, "add {:?}, band {band:?}", add.rect());
    add.click();
    h.run();
    for caption in ["Components", "Usage", "Color space", "Type", "Key", "Value"] {
        let text = h.get_by_role_and_label(Role::Label, caption);

        assert!(!text.accesskit_node().data().supports_action(egui::accesskit::Action::Click), "{caption}");
        text.click_secondary();
        h.run();

        assert!(h.query_all_by_role(Role::Menu).next().is_none(), "{caption}");
    }
    assert!(h.query_by_role_and_label(Role::ComboBox, "Metadata type").is_some());
}

#[test]
fn output_properties_edit_ordered_channel_assignments_and_visibility() {
    let mut h = node_of("output");
    let id = h.state().session.selection[0];

    assert!(h.query_by_role_and_label(Role::ComboBox, "Components").is_none());
    let rows = json!([{"name":"height","components":"R","colorSpace":"raw"},{"name":"roughness","components":"G"}]);
    h.state_mut().run("graph.node.output_settings", json!({"id":id.0,"usages":rows,"visibleIf":"gate"})).unwrap();
    h.run();

    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Visible if").value().as_deref(), Some("gate"));
    let warning = "The visibility condition could not be evaluated. Check the expression and its input names.";

    assert!(h.query_all_by_label(warning).next().is_some());
    h.get_by_role_and_label(Role::ComboBox, "Components 2").click();
    h.run();
    h.get_by_label("B").click();
    h.run();

    assert_eq!(h.state().session.graph().unwrap().node(id).unwrap().usage_bindings()[1].components.as_deref(), Some("B"));
    assert!(h.query_by_role_and_label(Role::ComboBox, "Color space").is_some());
    h.get_by_role_and_label(Role::TextInput, "Visible if").click();
    h.step();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.step();
    h.event(egui::Event::Text("true".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.run();

    assert_eq!(h.state().session.graph().unwrap().node(id).unwrap().port_metadata.as_ref().unwrap().visible_if, "true");
    assert!(h.query_all_by_label(warning).next().is_none());
    let bindings = |h: &Harness<'_, MaterialCraftApp>| h.state().session.graph().unwrap().node(id).unwrap().usage_bindings();

    let start = h.get_by_role_and_label(Role::ComboBox, "Components 2").rect();
    let end = h.get_by_role_and_label(Role::ComboBox, "Components").rect();
    let grip_x = start.left() - (start.height() * 0.5);
    let press = egui::pos2(grip_x, start.center().y);
    let drop_at = egui::pos2(grip_x, end.top() + 1.0);
    let pointer = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.event(egui::Event::PointerMoved(press));
    h.step();
    h.event(pointer(press, true));
    h.step();
    h.event(egui::Event::PointerMoved(press + egui::vec2(0.0, -10.0)));
    h.step();
    h.event(egui::Event::PointerMoved(drop_at));
    h.step();
    h.event(pointer(drop_at, false));
    h.run();

    assert_eq!(bindings(&h)[0].name, "roughness");
    assert_eq!(bindings(&h)[1].color_space.as_deref(), Some("raw"));
    h.get_by_role_and_label(Role::Button, "Remove usage 2").click();
    h.run();

    assert_eq!(bindings(&h).len(), 1);
    h.get_by_role_and_label(Role::Button, "Add item").click();
    h.run();

    assert_eq!(bindings(&h)[1].name, "any");
    assert!(h.query_by_role_and_label(Role::ComboBox, "Component Usage 2").is_some());
}

#[test]
fn levels_switches_between_histogram_channels_and_the_numeric_parameters() {
    let mut h = node_of("levels");

    assert!(h.query_by_role_and_label(Role::ComboBox, "Histogram channel").is_some());
    assert!(h.query_by_role_and_label(Role::CheckBox, "Clamp intermediate values").is_none());
    h.get_by_label("Values").click();
    h.run();

    assert!(h.query_by_role_and_label(Role::ComboBox, "Histogram channel").is_none());
    assert!(h.query_by_role_and_label(Role::CheckBox, "Clamp intermediate values").is_some());
    h.get_by_label("Histogram").click();
    h.run();

    assert!(h.query_by_role_and_label(Role::ComboBox, "Histogram channel").is_some());
}

#[test]
fn atomic_material_inspectors_show_the_groups_their_node_uses() {
    for def in materialcraft_engine::nodes::catalog().iter().filter(|d| d.atomic) {
        let h = node_of(def.id);
        let shown = |label: &str| h.query_all_by_label(label).next().is_some();
        let port = matches!(def.id, "output" | "input_value" | "input_color" | "input_grayscale");

        assert_eq!(shown("Base parameters"), !matches!(def.id, "output" | "input_value" | "dot"), "{}", def.id);
        assert_eq!(shown("Value inputs"), !matches!(def.id, "output" | "input_value" | "dot"), "{}", def.id);
        assert_eq!(shown("Integration attributes"), port, "{}", def.id);
        if port {
            assert!(h.query_by_role_and_label(Role::Button, "Remove usage").is_none(), "{}", def.id);
        }
        assert!(!shown("Node label"), "{}", def.id);
    }
}

#[test]
fn reference_properties_open_with_parameters_and_keep_the_reference_name() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let reference = app.run("graph.instance.add", json!({"package":"sbs://materials/pbr/bricks_001.sbs","graph":"bricks_001"})).unwrap();
    app.run("graph.select", json!({"ids":[reference["id"]]})).unwrap();
    let h = panel(app, "reference");
    assert!(h.query_by_role_and_label(Role::TextInput, "Node label").is_none());
    assert!(h.query_by_role_and_label(Role::Group, "BASE PARAMETERS").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Open graph").is_some());
    assert!(super::title(h.state()).contains("Bricks"));
}

//! Classic preferences, with Apply alongside the standard dialog actions.

mod page_rail;
use page_rail::PageRail;

use std::cell::RefCell;

use craft_behavior::{ColumnWidth, Proposal};
use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, CaptionAlign, Container as _, FormLabelColumn, LabelGap, Pad, PadEdges, Props as _, Show as _, ShowContainer as _};
use craft_ui::dialog::{Dialog, TitleSlot};
use craft_ui::layout_components::{Grid, Stack};
use craft_ui::notices::{Notice, NoticeLayout};
use craft_ui::patterns::preferences::{MIN_SIZE, PreferencesDraft, PreferencesLayout, PreferencesPage, PreferencesState, PreferencesWords};
use craft_ui::runtime::env::{Env, ListItemMotion, WordRows, WordsOverride, with_env, with_values};
use craft_ui::runtime::memory::SaveKey;
use craft_ui::runtime::overlay::CloseReason;
use craft_ui::runtime::words::CommonWords;
use craft_ui::sections::{DialogRole, FooterButton};
use craft_ui::style::{StyleCx, SurfaceKind};
use egui::{Rect, Shape, Ui, Vec2, pos2, vec2};

use super::{PrefsDraft, preferences_page};
use crate::appearance::dialog;

/// Reserve Classic's own search control in a left-aligned header below the window title.
/// Only the header runs here. The preferences page fills its slot, including focus and suggestions.
fn search_header(ui: &mut Ui, env: &Env) -> Option<TitleSlot> {
    let control = StyleCx::of_env(ui.ctx(), env).control();
    let label = &env.words::<PreferencesWords>().search_label;
    let columns = vec![ColumnWidth::Fixed(control.field + control.gap), ColumnWidth::fill(1.0)];
    let bar = dialog::header_row(ui, env);
    let padding = (bar.height() - control.height) * 0.5;
    let mut header = ui.new_child(egui::UiBuilder::new().id_salt("preferences-search").max_rect(bar.shrink2(vec2(0.0, padding))));
    let row = Grid::of_columns(columns).label(label.clone()).fill_width().pad(Pad::Control).pad_edges(PadEdges::Inline).show(&mut header, |ui, cx| {
        with_values(
            ui,
            |values| {
                values.set(craft_ui::dialog::DialogHeaderLook::Ruled);
            },
            |ui| {
                Dialog::new(label.clone()).modeless().closable(false).title_room(control.field).header(ui, cx);
                Dialog::title_slot(cx, ui)
            },
        )
    });

    // The Classic list supplies its own padding inside the frame. Align its first row with the divider
    ui.add_space(bar.bottom() - env.tokens.space.gap.tight - ui.cursor().top());
    row.inner.flatten()
}

fn page_margin(env: &Env) -> f32 {
    env.tokens.space.pad.dialog + env.tokens.space.pad.regular - env.tokens.stroke.thin
}

/// Keep Classic's search results, keyboard focus and scroll tracking. Its category list
/// and groups always paint a Frame surface. Replace just those outlines in this page
/// with rules in the existing gaps, leaving field and button surfaces intact.
fn flatten_frames(ui: &Ui, env: &Env, first: egui::layers::ShapeIdx, page: Rect, divider: Option<f32>, footer: f32) -> Option<PageRail> {
    let layer = ui.layer_id();
    let style = StyleCx::of_env(ui.ctx(), env);
    let frame = style.surface(SurfaceKind::Frame);
    let height = style.tree_row_height();
    let color = crate::appearance::panel_divider(env);
    let craft_ui::style::SurfaceEdge::Border(border) = frame.edge else { return None };
    let edge = env.tokens.stroke.thin;
    let gap = &env.tokens.space.gap;
    let rtl = env.direction.is_rtl();
    let pad = &env.tokens.space.pad;
    let bleed = page_margin(env);

    // The settings column reserves Craft's scrollbar lane when its content overflows
    let scrollbar = style.scroll_bar().thickness + edge;
    let mut rail: Option<PageRail> = None;
    let mut top = page.top();
    ui.ctx().graphics_mut(|layers| {
        let Some(list) = layers.get_mut(layer) else { return };

        for index in first.0 + 1..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |entry| {
                if let Some(rail) = rail
                    && rail.list.intersects(entry.clip_rect)
                    && rail.widen(&mut entry.shape)
                {
                    entry.clip_rect = Rect::from_x_y_ranges(rail.pane.x_range(), entry.clip_rect.y_range());
                    return;
                }

                let Shape::Vec(surface) = &mut entry.shape else { return };
                let [Shape::Rect(outline)] = surface.as_slice() else { return };
                if outline.fill != frame.fill || outline.corner_radius != frame.radius || outline.stroke.color != border.color {
                    return;
                }

                let rect = outline.rect;
                let mut clip = page.with_min_y(divider.unwrap_or(top));

                // The rail is first and fills the height beside the scrolling settings
                let rule = if rail.is_none()
                    && rect.width() < page.width() * 0.5
                    && (rect.bottom() - page.bottom()).abs() <= edge
                    && (if rtl { rect.right() - page.right() } else { rect.left() - page.left() }).abs() <= edge
                {
                    top = rect.top();
                    let x = if rtl { rect.left() - gap.section * 0.5 } else { rect.right() + gap.section * 0.5 };
                    let span = if rtl { x + edge * 0.5..=page.right() + bleed } else { page.left() - bleed..=x - edge * 0.5 };

                    // Only the rail runs through the margin below the scrolling page
                    clip = clip.with_max_y(footer);
                    rail = Some(PageRail { list: rect.shrink(gap.tight), pane: Rect::from_x_y_ranges(span, rect.top()..=footer), height, stroke: edge });
                    Rect::from_x_y_ranges(x - edge * 0.5..=x + edge * 0.5, divider.unwrap_or(top)..=footer)
                } else {
                    let Some(rail) = rail else { return };

                    // Only a full settings group spans the gap beside the rail and the outer edge
                    let list = rail.list.expand(gap.tight);
                    let (start, end) = if rtl { (page.left(), list.left() - gap.section) } else { (list.right() + gap.section, page.right()) };
                    if (rect.left() - start).abs() > if rtl { scrollbar } else { edge } || (rect.right() - end).abs() > if rtl { edge } else { scrollbar } {
                        return;
                    }

                    if rect.top() <= top + gap.row {
                        entry.shape = Shape::Noop;
                        return;
                    }

                    // GroupBox already reserves regular padding inside its frame
                    // Align the line with its fields and leave the same lead-in as Properties
                    let fields = rect.shrink(pad.regular);
                    let y = fields.top() - crate::appearance::field_divider_inset(&env.tokens);
                    Rect::from_center_size(pos2(fields.center().x, y), vec2(fields.width(), edge))
                };

                // The divider lies outside the old outline's clip
                entry.clip_rect = clip;
                entry.shape = Shape::rect_filled(rule, 0, color);
            });
        }
    });
    rail
}

pub(super) fn show(ui: &mut Ui, state: &mut PreferencesState, model: PrefsDraft<'_>) -> bool {
    // Craft's Classic opening dimensions are private to PreferencesWindow
    const CLASSIC_SIZE: Vec2 = vec2(1030.0, 660.0);
    let env = Env::of(ui);
    let words = env.words::<PreferencesWords>();
    let common = env.words::<CommonWords>();
    let buttons = [
        FooterButton::new(words.apply.clone(), DialogRole::Other).stays_open(true).enabled(model.differs()).key("apply"),
        FooterButton::new(common.cancel.clone(), DialogRole::Cancel).key("cancel"),
        FooterButton::new(common.ok.clone(), DialogRole::Accept).key("ok"),
    ];

    // The page and button callbacks run in sequence over the same draft
    let session = RefCell::new((model, state));
    let mut open = true;
    let window = Dialog::new(words.title.clone())
        .collection_body()
        .opened(Bind::bound(&mut open))
        .resizable(true)
        .remember(SaveKey::new("materialcraft.preferences"))
        .overlay(|overlay| overlay.size(CLASSIC_SIZE).min_size(MIN_SIZE));
    let window = dialog::actions::grouped(
        ui,
        window,
        buttons,
        true,
        |ui| {
            // Keep the shared action group on the trailing side of the footer
            Stack::new().show(ui, |_, _| {});
        },
        |_, cx| {
            let (model, state) = &mut *session.borrow_mut();

            // Apply replaces the draft even if the pointer is still down
            super::history::record(cx, model);
            state.error = model.apply().err();
            state.error.is_none()
        },
    );
    let shown = dialog::Window::Preferences.show(ui, window, |ui, cx| {
        let (model, state) = &mut *session.borrow_mut();
        super::history::take(ui, cx, model, state);

        // A separate validation line keeps the footer actions reachable
        let graphite = crate::appearance::is_graphite(&env);
        let search = graphite.then(|| search_header(ui, &env)).flatten();

        let stack = if graphite { dialog::inset_sides() } else { Stack::new() };
        let mut divider = None;
        let draw = |ui: &mut Ui, _: &mut craft_ui::contract::BodyCx<'_>| {
            // The page fills the room left by search and the footer, with its own scrolling settings
            let room = ui.available_rect_before_wrap();
            let measuring = ui.is_sizing_pass() || craft_ui::runtime::measure::active(ui.ctx());
            if measuring && room.is_finite() {
                ui.expand_to_include_rect(room);
                return;
            }

            // Classic puts its search field inside the page when it has no header slot
            let search_height = if search.is_some() { 0.0 } else { StyleCx::of_env(ui.ctx(), &env).control().height + env.tokens.space.gap.row };

            // Leave a section gap below the last control, even at the scroll limit
            let viewport = if search.is_some() { room.with_max_y((room.bottom() - env.tokens.space.gap.section).max(room.top())) } else { room };

            // Reserve space below the scrolling bindings for Reset outside search
            let reset = state.selected == preferences_page::SHORTCUTS && model.app.ui.preferences.shortcut_tab.resettable() && state.search.trim().is_empty();
            let reset_height = if reset { Button::new(words.reset_section.clone()).measure_in(ui, Proposal::Ideal).y + env.tokens.space.gap.row } else { 0.0 };
            model.page_height = (viewport.height() - search_height - reset_height).max(0.0);

            let first = (graphite && !measuring).then(|| ui.painter().add(Shape::Noop));
            let page = PreferencesPage::new(Bind::bound(state)).layout(PreferencesLayout::Classic);
            let align = |values: &mut craft_ui::runtime::env::AppValues| {
                values.set(CaptionAlign::Start);
            };
            let result = if let Some(slot) = search {
                // Match the Properties field inset after accounting for group padding
                let pad = &env.tokens.space.pad;
                let extra = pad.dialog + pad.regular - pad.control;
                let bounds = if env.direction.is_rtl() { viewport.with_min_x(viewport.left() - extra) } else { viewport.with_max_x(viewport.right() + extra) };
                let mut columns = ui.new_child(egui::UiBuilder::new().id_salt("preferences columns").max_rect(bounds));
                let height = crate::toolbar::row_height(&env.tokens);
                let top = slot.rect().center().y + height * 0.5;
                divider = Some(top - env.tokens.stroke.thin * 0.5);
                let clip = ui.clip_rect().expand2(vec2(extra, 0.0));
                columns.set_clip_rect(clip.with_min_y(clip.top().max(top)).with_max_y(clip.bottom().min(viewport.bottom())));

                // The field is still in the body, so retain the ordinary localized placeholder
                let key = craft_i18n::Word::keyed("preferences.titleSearchPlaceholder", "Search Preferences");
                let rows = WordRows::new().row(key, words.search_placeholder.as_str());

                // Leave the rest of the row for the control and translated help
                const MAX_LABEL_SHARE: f32 = 0.25;
                let column = StyleCx::of_env(ui.ctx(), &env).control().field.min(columns.available_width() * MAX_LABEL_SHARE);
                let result = with_env(
                    &mut columns,
                    |scope| {
                        scope.words = Some(WordsOverride::Overlay(rows));
                        scope.values.set(ListItemMotion::Immediate);
                        scope.values.set(craft_ui::sections::SectionHeaderLook::Row);
                        align(&mut scope.values);
                        scope.values.set(LabelGap::Section);
                        scope.values.set(FormLabelColumn::at_least(column));
                        if crate::appearance::is_porcelain(&env) {
                            scope.values.set(crate::sidebar::selection_tint(crate::appearance::graphite::palette(&env).accent.tree_selection));
                        }
                    },
                    |ui| page.search_in(slot).show(ui, model),
                );
                ui.advance_cursor_after_rect(result.response.rect.intersect(room));
                result
            } else {
                with_values(ui, align, |ui| page.show(ui, model))
            };

            if let Some(first) = first
                && let Some(rail) = flatten_frames(ui, &env, first, result.response.rect, divider, room.bottom())
            {
                rail.margins(ui, &env, first, &result, state);
                let page = room.expand2(vec2(page_margin(&env), 0.0)).with_min_y(divider.unwrap_or(rail.pane.top()));
                rail.shortcut_rules(ui, &env, page, model.shortcut_rules);
            }

            if result.escaped {
                cx.request_close();
            }
            if let Some(error) = &state.error {
                Notice::new(Tone::Bad, error.clone()).layout(NoticeLayout::Inline).show(ui);
            }
        };
        let ctx = ui.ctx().clone();
        let (body, running) = craft_ui::runtime::edit::watch_gestures(&ctx, || stack.fill().show(ui, draw));
        if !running && !ui.is_sizing_pass() {
            super::history::record(cx, model);
        }
        if let Some(y) = divider {
            dialog::rule(ui, body.output.rect, y);
        }
    });

    if let Some(reason) = shown.output.closed {
        if reason != CloseReason::Activated {
            session.borrow_mut().0.cancel();
        }
        return true;
    }

    false
}

#[test]
fn flattening_preferences_preserves_nested_frames_and_text_highlights() {
    let mut harness = egui_kittest::Harness::builder()
        .with_context_setup(|ctx| {
            crate::MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
        })
        .build_ui(|ui| {
            let env = Env::of(ui);
            let style = StyleCx::of_env(ui.ctx(), &env);
            let frame = style.surface(SurfaceKind::Frame);
            let color = crate::appearance::panel_divider(&env);
            let page = Rect::from_min_size(pos2(20.0, 20.0), vec2(600.0, 400.0));
            let rail = page.with_max_x(200.0);
            let field = Rect::from_min_size(pos2(260.0, page.top()), vec2(140.0, 24.0));
            let highlight = Rect::from_min_size(rail.min + vec2(15.0, 8.0), vec2(120.0, 10.0));
            let first = ui.painter().add(Shape::Noop);
            let outline = |rect| {
                Shape::Vec(vec![Shape::Rect(egui::epaint::RectShape::new(
                    rect,
                    frame.radius,
                    frame.fill,
                    egui::Stroke::new(env.tokens.stroke.thin, color),
                    egui::StrokeKind::Inside,
                ))])
            };
            ui.painter().add(outline(rail));
            let nested = ui.painter().add(outline(field));
            let selection = ui.painter().rect_filled(highlight, 0, color);

            flatten_frames(ui, &env, first, page, None, page.bottom()).unwrap();

            ui.ctx().graphics_mut(|layers| {
                let list = layers.get_mut(ui.layer_id()).unwrap();
                list.mutate_shape(nested, |entry| assert_eq!(entry.shape, outline(field)));
                list.mutate_shape(selection, |entry| assert_eq!(entry.shape.visual_bounding_rect(), highlight));
            });
        });
    harness.run();
}

#[cfg(test)]
mod tests {
    use crate::{MaterialCraftApp, UiState};
    use egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};

    fn preferences(page: &str) -> Harness<'static, MaterialCraftApp> {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.ui.windows.preferences = true;
        app.ui.preferences_page = page.into();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 960.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
                craft_ui::shell::embed::before_input(ctx, |_| craft_ui::runtime::frame::FrameInput::new(crate::appearance::root_env(&Default::default())));
            })
            .build_ui_state(
                |ui, app: &mut MaterialCraftApp| {
                    if app.ui.windows.preferences {
                        super::super::show(app, ui);
                    }
                },
                app,
            );
        harness.run_steps(4);
        harness
    }

    #[test]
    fn cancelling_preferences_discards_the_staged_brightness() {
        let mut harness = preferences("general");
        let shown = |h: &Harness<'_, MaterialCraftApp>| h.get_by_role_and_label(Role::ComboBox, "Brightness").value().unwrap();
        let original = shown(&harness);
        let other = crate::appearance::brightness_labels().into_iter().find(|name| *name != original).unwrap();
        harness.get_by_role_and_label(Role::ComboBox, "Brightness").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::ListBoxOption, other).click();
        harness.run_steps(4);
        assert_eq!(shown(&harness), other);

        harness.get_by_role_and_label(Role::Button, "Cancel").click();
        harness.run_steps(4);
        assert!(!harness.state().ui.windows.preferences);
        harness.state_mut().ui.windows.preferences = true;
        harness.run_steps(4);
        assert_eq!(shown(&harness), original);
    }

    #[test]
    fn idle_general_sliders_accept_a_drag_and_follow_reset() {
        use egui_kittest::kittest::NodeT as _;

        let mut harness = preferences("general");
        let name = "Undo history (steps)";
        let shown = |h: &Harness<'_, MaterialCraftApp>| h.get_by_role_and_label(Role::Slider, name).accesskit_node().numeric_value().unwrap();
        let original = shown(&harness);
        let track = harness.get_by_role_and_label(Role::Slider, name).rect();
        let start = track.center();
        let end = start + egui::vec2(track.width() * 0.25, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.hover_at(start);
        harness.step();
        harness.event(button(start, true));
        harness.step();
        harness.hover_at(end);
        harness.step();
        harness.event(button(end, false));
        harness.run_steps(4);

        let staged = harness.state().ui.preferences.draft.as_ref().unwrap().prefs.history.undo_limit;
        assert!(shown(&harness) > original);
        assert_eq!(shown(&harness), f64::from(staged));
        assert_eq!(f64::from(harness.state().ui.prefs.history.undo_limit), original);

        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        harness.run_steps(4);
        assert_eq!(shown(&harness), original, "one Undo should revert the whole drag");
        harness.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        harness.run_steps(4);
        assert_eq!(shown(&harness), f64::from(staged));

        harness.get_by_role_and_label(Role::Button, "Reset Section").scroll_to_me();
        harness.run_steps(6);
        harness.get_by_role_and_label(Role::Button, "Reset Section").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::Slider, name).scroll_to_me();
        harness.run_steps(6);
        assert_eq!(shown(&harness), original);

        harness.get_by_role_and_label(Role::TextInput, "Search settings").click();
        harness.run_steps(2);
        harness.event(egui::Event::Text("Undo history".into()));
        harness.run_steps(4);
        assert!(harness.query_by_role_and_label(Role::ComboBox, "Language").is_none());
        harness.get_by_role_and_label(Role::Slider, name).focus();
        harness.run_steps(3);
        harness.key_press(egui::Key::ArrowRight);
        harness.run_steps(3);
        assert!(shown(&harness) > original);
        assert_eq!(f64::from(harness.state().ui.prefs.history.undo_limit), original);
    }

    #[test]
    // The full dialog needs separate frames for the held drag, keyboard Apply and history steps
    fn apply_during_drag_keeps_the_slider_undoable() {
        let mut harness = preferences("general");
        let limit = |h: &Harness<'_, MaterialCraftApp>| h.state().ui.preferences.draft.as_ref().unwrap().prefs.history.undo_limit;
        let before = limit(&harness);
        let track = harness.get_by_role_and_label(Role::Slider, "Undo history (steps)").rect();
        let start = track.center();
        let end = start + egui::vec2(track.width() * 0.25, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };

        harness.hover_at(start);
        harness.step();
        harness.event(button(start, true));
        harness.step();
        harness.hover_at(end);
        harness.run_steps(4);
        let dragged = limit(&harness);
        assert!(dragged > before);
        assert_eq!(harness.state().ui.prefs.history.undo_limit, before);

        harness.get_by_role_and_label(Role::Button, "Apply").focus();
        harness.run_steps(2);
        harness.key_press(egui::Key::Space);
        harness.run_steps(4);
        assert_eq!(harness.state().ui.prefs.history.undo_limit, dragged);

        harness.event(button(end, false));
        harness.run_steps(4);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        harness.run_steps(4);

        assert_eq!(limit(&harness), before);
        assert_eq!(harness.state().ui.prefs.history.undo_limit, dragged);

        harness.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        harness.run_steps(4);
        assert_eq!(limit(&harness), dragged);
    }

    #[test]
    fn reset_follows_the_page_while_apply_stays_in_the_footer_and_changes_stay_staged() {
        use egui_kittest::kittest::NodeT as _;

        let mut harness = preferences("general");
        let apply = harness.get_by_role_and_label(Role::Button, "Apply").rect();
        harness.get_by_role_and_label(Role::Button, "Reset Section").scroll_to_me();
        harness.run_steps(6);
        let reset = harness.get_by_role_and_label(Role::Button, "Reset Section").rect();
        #[cfg(not(target_arch = "wasm32"))]
        let last = harness.get_by_role_and_label(Role::Slider, "Cores reserved for the UI").rect();
        #[cfg(target_arch = "wasm32")]
        let last = harness.get_by_role_and_label(Role::SpinButton, "Cook cache limit (MiB, 0 = off)").rect();
        let divider = apply.top() - craft_ui::runtime::env::Env::of_root(&harness.ctx).tokens.space.gap.section;
        assert!(last.bottom() < reset.top() && reset.height() > 0.0 && reset.bottom() < divider, "{reset:?} between {last:?} and footer at {divider}");
        let samples = harness.state().ui.prefs.initial_view3d().samples;
        for page in ["3D View", "Library", "Graph", "Projects"] {
            harness.get_by_role_and_label(Role::ListItem, page).click();
            harness.run_steps(5);

            let reset = harness.get_by_role_and_label(Role::Button, "Reset Section").rect();
            let category = harness.get_by_role_and_label(Role::ListItem, page).rect();
            assert!(reset.left() > category.right() && reset.height() > 0.0 && reset.bottom() < apply.top(), "{page}: {reset:?}");
            assert_eq!(harness.get_by_role_and_label(Role::Button, "Apply").rect(), apply, "{page}");
            if page == "3D View" {
                let count = harness.get_by_role_and_label(Role::Slider, "Sample count");

                assert_eq!(count.accesskit_node().numeric_value(), Some(f64::from(samples)));
            }
        }
        let original = harness.state().ui.prefs.initial_view3d().environment;
        let &(id, file) = materialcraft_engine::view_cmds::ENVIRONMENTS.iter().find(|(id, _)| *id != original).unwrap();
        harness.get_by_role_and_label(Role::ComboBox, "Default environment").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::ListBoxOption, file).click();
        harness.run_steps(4);

        assert_eq!(harness.state().ui.preferences.draft.as_ref().unwrap().prefs.initial_view3d().environment, id);
        assert_eq!(harness.state().ui.prefs.initial_view3d().environment, original);
        harness.get_by_role_and_label(Role::Button, "Reset Section").click();
        harness.run_steps(4);

        assert_eq!(harness.state().ui.preferences.draft.as_ref().unwrap().prefs.initial_view3d().environment, original);
    }

    #[test]
    fn shortcut_reset_fits_below_the_bindings_only_on_editable_tabs() {
        let mut harness = preferences("shortcuts");
        let apply = harness.get_by_role_and_label(Role::Button, "Apply").rect();
        for (tab, resettable) in [("Application shortcuts", true), ("Node creation shortcuts", false), ("Mouse", true), ("Reference", false)] {
            harness.get_by_role_and_label(Role::Tab, tab).click();
            harness.run_steps(5);
            let reset = harness.query_by_role_and_label(Role::Button, "Reset Section");
            assert_eq!(reset.is_some(), resettable, "{tab}");
            if let Some(reset) = reset {
                let rect = reset.rect();
                let filter = harness.get_by_role_and_label(Role::TextInput, "Search by shortcut").rect();
                assert!(filter.bottom() < rect.top() && rect.height() > 0.0 && rect.bottom() < apply.top(), "{tab}: {rect:?}");
            }
        }
    }

    #[test]
    fn classic_page_selection_keeps_materialcraft_edits_staged() {
        let mut harness = preferences("general");
        let initial = harness.state().ui.prefs.invert_zoom;
        let search = harness.get_by_role_and_label(Role::TextInput, "Search settings").rect();
        let general = harness.get_by_role_and_label(Role::ListItem, "General").rect();

        assert!(search.bottom() <= general.top() && search.x_range().contains(general.center().x), "search {search:?} above categories {general:?}");
        let heading = harness.get_by_role_and_label(Role::Heading, "Preferences").rect();
        let inset = search.top() - heading.bottom();
        assert!(inset > 0.0 && (general.top() - search.bottom() - inset).abs() <= 1.0, "center {search:?} between {heading:?} and {general:?}");
        let invert = harness.get_by_role_and_label(Role::CheckBox, "Invert zoom in views");
        let brightness = harness.get_by_role_and_label(Role::ComboBox, "Brightness").rect();
        let check = invert.rect();

        assert!(check.x_range().contains(brightness.left()) && check.width() >= check.height(), "uncropped checkbox {check:?} aligned with {brightness:?}");
        invert.click();
        harness.run_steps(3);

        assert!(harness.query_by_role_and_label(Role::Button, "Prev").is_none());
        assert!(harness.query_by_role_and_label(Role::Button, "Next").is_none());
        harness.get_by_role_and_label(Role::ListItem, "Projects").click();
        harness.run_steps(3);

        assert_eq!(harness.state().ui.preferences_page, "projects");
        harness.get_by_role_and_label(Role::ListItem, "General").click();
        harness.run_steps(3);

        assert_eq!(harness.state().ui.preferences_page, "general");
        assert_eq!(harness.state().ui.prefs.invert_zoom, initial);
        let apply = harness.get_by_role_and_label(Role::Button, "Apply").rect();

        assert!(apply.top() >= general.bottom(), "actions belong below the page and category rail");
        for label in ["Cancel", "OK"] {
            let button = harness.get_by_role_and_label(Role::Button, label).rect();

            assert!(button.y_range().contains(apply.center().y), "{label} and Apply should share the footer");
        }
        harness.get_by_role_and_label(Role::Button, "Reset Section").scroll_to_me();
        harness.run_steps(4);

        assert_eq!(harness.get_by_role_and_label(Role::Button, "Apply").rect(), apply, "actions stay pinned when the page scrolls");
        harness.get_by_role_and_label(Role::Button, "Apply").click();
        harness.run_steps(3);

        assert_ne!(harness.state().ui.prefs.invert_zoom, initial);
        assert!(harness.state().ui.windows.preferences);
    }
}

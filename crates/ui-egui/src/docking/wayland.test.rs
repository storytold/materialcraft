use super::*;
use craft_host::target::{Backend, Os, ShellInfo};
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, ViewportCommand, ViewportId, ViewportInfo};
use std::{cell::RefCell, collections::HashSet, rc::Rc};
use title_actions::{PanelTitleAction, PanelTitleTarget, invoke};

/// Wayland provides a size but no desktop coordinates, even for a maximized main window.
#[test]
fn every_panel_gets_its_own_movable_window_without_desktop_positions() {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    crate::app_icons::register();
    let shell = ShellInfo::default().os(Os::Linux).backend(Backend::Wayland);
    let spec = craft_ui::InstallSpec::new(shell, Arc::new(craft_window::system::NoWindows)).looks(crate::toolbar::looks());
    craft_ui::install(&ctx, spec).unwrap();
    crate::appearance::ui_font_stack().install(&ctx);

    let input = Rc::new(RefCell::new(Vec::<Event>::new()));
    let moves = Rc::new(RefCell::new(HashSet::new()));
    let events = input.clone();
    let moved = moves.clone();
    Context::set_immediate_viewport_renderer(move |ctx, child| {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(480.0, 400.0));
        let mut raw = RawInput { viewport_id: child.ids.this, screen_rect: Some(screen), events: events.borrow().clone(), ..Default::default() };
        raw.viewports.insert(child.ids.this, ViewportInfo { parent: Some(child.ids.parent), ..Default::default() });
        let output = ctx.run_ui(raw, child.viewport_ui_cb);
        for (id, viewport) in &output.viewport_output {
            if viewport.commands.contains(&ViewportCommand::StartDrag) {
                moved.borrow_mut().insert(*id);
            }
        }
        output.drop_without_applying_deltas();
    });

    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
    let frame = |app: &mut MaterialCraftApp| {
        let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 960.0))), ..Default::default() };
        raw.viewports.entry(ViewportId::ROOT).or_default().maximized = Some(true);
        eframe::App::raw_input_hook(app, &ctx, &mut raw);
        ctx.run_ui(raw, |ui| show(app, ui)).drop_without_applying_deltas();
    };

    app.ui.dock.focus(Panel::Console);
    app.run("view.2d", serde_json::json!({"information": true, "histogram": true})).unwrap();
    frame(&mut app);
    let tools = || Panel::ALL.into_iter().filter(|p| *p != Panel::Graph);
    for panel in tools() {
        assert!(invoke(&mut app, PanelTitleTarget::Panel(panel), PanelTitleAction::Undock));
    }

    for _ in 0..3 {
        frame(&mut app);
    }

    let mut windows = HashSet::new();
    for panel in tools() {
        let shown = app.ui.dock.bodies.iter().filter(|(p, ..)| *p == panel).collect::<Vec<_>>();
        assert_eq!(shown.len(), 1, "{panel:?}");
        let &(_, viewport, _, body) = shown[0];
        assert_ne!(viewport, ViewportId::ROOT, "{panel:?}");
        assert!(body.is_positive() && windows.insert(viewport), "{panel:?}");
    }

    let pos = egui::pos2(80.0, app.ui.dock.body_rect(Panel::Properties).unwrap().top() / 2.0);
    let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for event in [Event::PointerMoved(pos), press(true), Event::PointerMoved(pos + vec2(30.0, 0.0)), press(false)] {
        *input.borrow_mut() = vec![event];
        frame(&mut app);
    }
    assert_eq!(*moves.borrow(), windows);

    input.borrow_mut().clear();
    assert!(invoke(&mut app, PanelTitleTarget::Properties, PanelTitleAction::Undock));
    frame(&mut app);
    assert!(app.ui.dock.bodies.iter().any(|&(p, id, ..)| p == Panel::Properties && id == ViewportId::ROOT));
}

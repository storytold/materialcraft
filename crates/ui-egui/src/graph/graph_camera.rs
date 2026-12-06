use egui::{Pos2, Rect, Ui, Vec2};

pub(crate) struct GraphCamera {
    pub(crate) origin: Pos2,
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
}

impl GraphCamera {
    pub(crate) fn to_screen(&self, position: Pos2) -> Pos2 {
        self.origin + (position.to_vec2() - self.pan) * self.zoom
    }

    pub(crate) fn to_graph(&self, position: Pos2) -> Pos2 {
        ((position - self.origin) / self.zoom + self.pan).to_pos2()
    }

    pub(crate) fn state(&self) -> crate::state::GraphCamera {
        crate::state::GraphCamera { pan: self.pan.into(), zoom: self.zoom }
    }

    pub(crate) fn fit(view: Rect, destination: Rect) -> Self {
        if !destination.is_finite() || destination.width() <= 0.0 {
            let state = crate::state::GraphCamera::default();
            return Self { origin: view.min, pan: state.pan.into(), zoom: state.zoom };
        }

        let destination = destination.expand(40.0);
        let zoom = (view.width() / destination.width()).min(view.height() / destination.height()).clamp(0.1, 1.5);
        let pan = destination.center().to_vec2() - view.size() * 0.5 / zoom;
        Self { origin: view.min, pan, zoom }
    }

    /// Navigate by scrolling over the view: a two-finger trackpad scroll moves the view, and the mouse
    /// wheel, a pinch or a scroll with Ctrl (Cmd on macOS) zooms around the pointer. `zoom_direction` is -1
    /// for inverted zoom.
    pub(crate) fn zoom_from_input(&mut self, ui: &Ui, view: Rect, zoom_direction: f32) {
        const PINCH_TO_SCROLL_POINTS: f32 = 200.0;
        const ZOOM_PER_SCROLL_POINT: f32 = 0.0025;

        self.zoom = self.zoom.clamp(crate::state::GraphCamera::ZOOM.0, crate::state::GraphCamera::ZOOM.1);
        if !ui.rect_contains_pointer(view) {
            return;
        }

        let Some(pointer) = ui.input(|input| input.pointer.hover_pos()).filter(|pointer| view.contains(*pointer)) else { return };

        // egui keeps smoothing a scroll after its events, so a trackpad scroll goes on panning, not zooming
        let trackpad_id = egui::Id::unique("graph-camera-trackpad-scroll");
        let (finger_motion, wheel_turned) = ui.input(|input| finger_scroll(&input.events));
        let trackpad = finger_motion.is_some() || !wheel_turned && ui.data(|data| data.get_temp::<bool>(trackpad_id)).unwrap_or(false);
        ui.data_mut(|data| data.insert_temp(trackpad_id, trackpad));
        if let Some(motion) = finger_motion.filter(|motion| motion.is_finite()) {
            self.pan -= motion / self.zoom;
        }

        let wheel = if trackpad { 0.0 } else { ui.input(|input| input.smooth_scroll_delta.y) };
        let scroll = zoom_direction * (wheel + ui.input(|input| input.zoom_delta().ln()) * PINCH_TO_SCROLL_POINTS);
        if scroll.is_finite() && scroll != 0.0 {
            let before = self.to_graph(pointer);
            self.zoom = (self.zoom * (scroll * ZOOM_PER_SCROLL_POINT).exp()).clamp(crate::state::GraphCamera::ZOOM.0, crate::state::GraphCamera::ZOOM.1);
            self.pan = before.to_vec2() - (pointer - self.origin) / self.zoom;
        }
    }

    pub(crate) fn pan_started(ui: &Ui, view: Rect) -> bool {
        ui.rect_contains_pointer(view)
            && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Middle) || input.pointer.primary_pressed() && input.modifiers.alt)
    }

    pub(crate) fn frame_key(ui: &Ui, view: Rect) -> bool {
        ui.rect_contains_pointer(view)
            && !crate::framework::widget_has_keyboard(ui.ctx())
            && ui.input(|input| input.key_pressed(egui::Key::F) && input.modifiers.is_none())
    }
}

/// The motion of this pass's finger scrolls on a trackpad, and whether a mouse wheel turned. A scroll with
/// Ctrl (Cmd on macOS) is left to egui, which turns it into a zoom.
fn finger_scroll(events: &[egui::Event]) -> (Option<Vec2>, bool) {
    let mut motion = None;
    let mut wheel = false;
    for event in events {
        let egui::Event::MouseWheel { unit, delta, source, modifiers, .. } = event else { continue };
        if modifiers.command {
            continue;
        }

        if is_finger_scroll(*source, *unit) {
            *motion.get_or_insert(Vec2::ZERO) += *delta;
        } else {
            wheel = true;
        }
    }
    (motion, wheel)
}

/// Where the platform does not say what scrolls, desktop trackpads report points and mouse wheels lines.
/// Browsers report points for both, so the web keeps the wheel's zoom unless a trackpad is named.
fn is_finger_scroll(source: egui::MouseWheelSource, unit: egui::MouseWheelUnit) -> bool {
    match source {
        egui::MouseWheelSource::Trackpad | egui::MouseWheelSource::Momentum => true,
        egui::MouseWheelSource::Unknown => !cfg!(target_arch = "wasm32") && unit == egui::MouseWheelUnit::Point,
        _ => false,
    }
}

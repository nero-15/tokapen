mod controls;
mod icons;
mod layout;
use layout::Layout;

use super::{
    Scene, State, history,
    model::{Answer, Gate, Pen},
};
use crate::{PhotocraftApp, canvas};
use egui::{Align2, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

pub(super) const PANEL: Color32 = Color32::from_rgb(239, 246, 247);
pub(super) const INK: Color32 = Color32::from_rgb(24, 59, 75);
pub(super) const EDGE: Color32 = Color32::from_rgb(71, 112, 128);
const SELECTED: Color32 = Color32::from_rgb(205, 231, 235);
pub(super) const SUN: Color32 = Color32::from_rgb(255, 212, 106);
const WHITE: Color32 = Color32::WHITE;
pub(super) const COLORS: [[u8; 3]; 14] = [
    [92, 198, 238],
    [222, 60, 65],
    [247, 139, 43],
    [141, 150, 157],
    [255, 201, 154],
    [141, 80, 46],
    [26, 30, 34],
    [44, 93, 209],
    [152, 207, 65],
    [245, 138, 183],
    [140, 79, 190],
    [255, 224, 47],
    [255, 255, 255],
    [26, 155, 97],
];
const NAMES: [&str; 14] =
    ["みずいろ", "あか", "だいだい", "はいいろ", "うすだいだい", "ちゃいろ", "くろ", "あお", "きみどり", "ももいろ", "むらさき", "きいろ", "しろ", "みどり"];

fn check_color(i: usize) -> Color32 {
    if matches!(i, 1 | 5 | 6 | 7 | 10) { WHITE } else { INK }
}

fn hit(ui: &Ui, r: Rect, label: &str) -> Response {
    let response = ui.interact(r, ui.make_persistent_id(("tokapen", label)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    response
}

fn tile(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool) -> Response {
    let response = hit(ui, r, label);
    let s = (r.height() / 80.).min(1.);
    let face = if response.is_pointer_button_down_on() { SELECTED } else { fill };
    ui.painter().rect(
        r,
        (16. * s) as u8,
        face,
        Stroke::new(
            if selected {
                4.
            } else if response.hovered() {
                3.
            } else {
                1.6
            },
            if selected { INK } else { EDGE },
        ),
        StrokeKind::Inside,
    );
    response
}

pub(super) fn button(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool) -> Response {
    let response = tile(ui, r, label, fill, selected);
    let size = (r.height() * 0.41).min(r.width() / (label.chars().count() as f32 + 0.7)).min(26.);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size), INK);
    response
}

enum Action {
    Gallery,
    Undo,
    Redo,
    Print,
    ConfirmErase,
    Tool(Pen),
    Color(usize),
    Width(usize),
}

impl State {
    pub(super) fn draw(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let bounds = ui.max_rect();
        if !bounds.is_positive() {
            return Ok(());
        }
        let layout = Layout::new(bounds);
        let action = controls::show(app, ui, &self.kit, &layout);
        // Finish the current stroke before changing tools or leaving the drawing surface.
        if let Some(action) = action.filter(|_| app.live_stroke.is_none()) {
            self.dispatch(app, ui.ctx(), action)?;
            ui.ctx().request_repaint();
            if !matches!(self.scene, Scene::Drawing) || self.printer.is_open() {
                return Ok(());
            }
        }
        self.paper_view(app, ui, layout);
        Ok(())
    }

    fn dispatch(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context, action: Action) -> Result<(), String> {
        match action {
            Action::Gallery => {
                self.store.flush(app)?;
                self.store.refresh()?;
                self.scene = Scene::Gallery;
            }
            Action::Undo => history(app, false),
            Action::Redo => history(app, true),
            Action::Print => {
                self.store.flush(app)?;
                self.printer.open(app, ctx);
            }
            Action::ConfirmErase => self.scene = Scene::Erase,
            Action::Tool(pen) => {
                self.kit.select(pen);
                self.kit.apply(app)?;
            }
            Action::Color(i) => {
                self.kit.color(i);
                self.kit.apply(app)?;
            }
            Action::Width(i) => {
                self.kit.set_width(i);
                self.kit.apply(app)?;
            }
        }
        Ok(())
    }

    fn paper_view(&mut self, app: &mut PhotocraftApp, ui: &mut Ui, layout: Layout) {
        let pane = layout.paper;
        let s = layout.scale;
        canvas::document_area::each_pass(app, ui.ctx());
        app.stylus.use_pressure = false;
        let Some(idx) = app.session.active_index() else {
            self.scene = Scene::Gallery;
            return;
        };
        let size = app.session.documents()[idx].doc.size;
        let (w, h) = (size.width as f32, size.height as f32);
        let mut view = app.ui.views[idx].clone();
        view.clear_pending();
        view.rotation = 0.;
        view.center = [w / 2., h / 2.];
        view.zoom = super::model::fit(pane.width() - 40. * s, pane.height() - 40. * s, w, h) * ui.ctx().pixels_per_point();
        let host = canvas::CanvasHost::main_front(app, idx);
        app.last_canvas_rect = pane;
        app.last_canvas_layer = ui.layer_id();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pane));
        child.set_clip_rect(pane);
        canvas::canvas_view(app, &mut child, host, pane, view, true);
    }
}

pub(super) fn erase(ui: &Ui) -> Option<bool> {
    let c = ui.max_rect().center();
    let s = (ui.max_rect().width() / 560.).min(ui.max_rect().height() / 220.).min(1.);
    ui.painter().text(c - vec2(0., 72.) * s, Align2::CENTER_CENTER, "ぜんぶ けす？", FontId::proportional(36. * s), INK);
    for (i, label) in ["やめる", "けす"].into_iter().enumerate() {
        let rect = Rect::from_center_size(c + vec2(-120. + 240. * i as f32, 44.) * s, vec2(200., 86.) * s);
        if button(ui, rect, label, WHITE, i == 0).clicked() {
            return Some(i == 1);
        }
    }
    None
}

pub(super) fn gate(ui: &Ui, gate: &mut Gate) -> Option<Answer> {
    let r = ui.max_rect();
    let s = (r.height() / 590.).min(r.width() / 480.).min(1.);
    let c = r.center();
    if gate.missed() {
        ui.painter().text(c + vec2(0., 253.) * s, Align2::CENTER_CENTER, "もういちど", FontId::proportional(22. * s), INK);
    }
    let number = if gate.number == 0 { "？".into() } else { gate.number.to_string() };
    ui.painter().text(
        c - vec2(0., 215.) * s,
        Align2::CENTER_CENTER,
        format!("{} × {} = {}", gate.left, gate.right, number),
        FontId::proportional(42. * s),
        INK,
    );
    for (i, label) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "けす", "0", "OK"].into_iter().enumerate() {
        let center = c + vec2((i % 3) as f32 * 108. - 108., (i / 3) as f32 * 96. - 110.) * s;
        if button(ui, Rect::from_center_size(center, vec2(96., 82.) * s), label, if i == 11 { SELECTED } else { WHITE }, false).clicked() {
            match i {
                9 => gate.number /= 10,
                11 => return Some(gate.enter(gate.number)),
                _ => gate.number = (gate.number % 10) * 10 + ((i + 1) % 11) as u8,
            }
        }
    }
    let back = Rect::from_min_size(r.min + vec2(16., 16.) * s, vec2(134., 68.) * s);
    if button(ui, back, "もどる", WHITE, false).clicked() {
        return Some(Answer::Exit);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clear_button_only_opens_confirmation_and_preserves_the_drawing() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.scene = Scene::Drawing;
        app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        app.run("paint.stroke", serde_json::json!({"points":[[10,10,1],[30,30,1]],"size":5})).unwrap();
        let revision = app.session.active().unwrap().revision;
        let ctx = app.ctx().clone();
        state.dispatch(&mut app, &ctx, Action::ConfirmErase).unwrap();
        assert!(matches!(state.scene, Scene::Erase));
        assert_eq!(app.session.active().unwrap().revision, revision);
    }

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    #[test]
    fn text_outlines_and_selection_marks_have_contrast() {
        let ratio = |a, b| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for panel in [WHITE, PANEL, SELECTED, SUN] {
            assert!(ratio(INK, panel) >= 4.5);
            assert!(ratio(EDGE, panel) >= 3.);
        }
        for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
            assert!(ratio(check_color(i), Color32::from_rgb(r, g, b)) >= 3.);
        }
    }
}

use super::{
    Scene, State, history,
    model::{Answer, Gate, Pen},
};
use crate::{PhotocraftApp, canvas};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

pub(super) const PANEL: Color32 = Color32::from_rgb(239, 246, 247);
const INK: Color32 = Color32::from_rgb(24, 59, 75);
const EDGE: Color32 = Color32::from_rgb(71, 112, 128);
const SELECTED: Color32 = Color32::from_rgb(205, 231, 235);
const SUN: Color32 = Color32::from_rgb(255, 212, 106);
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

fn glyph(p: &Painter, center: Pos2, s: f32, kind: usize) {
    let at = |x: f32, y: f32| center + vec2(x, y) * s;
    let box_at = |x, y, w, h| Rect::from_center_size(at(x, y), vec2(w, h) * s);
    let line = Stroke::new(3. * s, INK);
    let rect = |x, y, w, h, c| {
        p.rect(box_at(x, y, w, h), 4, c, line, StrokeKind::Middle);
    };
    match kind {
        0 => {
            rect(-3., -3., 34., 29., SELECTED);
            rect(3., 3., 34., 29., WHITE);
            p.circle_filled(at(11., -4.), 3.5 * s, SUN);
            p.add(Shape::line(vec![at(-12., 11.), at(-4., 2.), at(3., 9.), at(8., 5.), at(17., 12.)], line));
        }
        1 | 2 => {
            let d = if kind == 1 { 1. } else { -1. };
            let mut curve = vec![at(-18. * d, -6.), at(4. * d, -6.)];
            for i in 0..=20 {
                let a = i as f32 * std::f32::consts::PI / 20.;
                curve.push(at((4. + 11. * a.sin()) * d, 5. - 11. * a.cos()));
            }
            curve.push(at(-4. * d, 16.));
            p.add(Shape::line(curve, Stroke::new(4. * s, INK)));
            p.add(Shape::line(vec![at(-8. * d, -16.), at(-18. * d, -6.), at(-8. * d, 4.)], Stroke::new(4. * s, INK)));
        }
        _ => {
            rect(0., -10., 28., 19., WHITE);
            rect(0., 1., 42., 19., SELECTED);
            rect(0., 12., 28., 15., WHITE);
            p.circle_filled(at(14., 0.), 2. * s, INK);
            p.line_segment([at(-8., 11.), at(8., 11.)], Stroke::new(1.5 * s, INK));
        }
    }
}

fn tool_icon(p: &Painter, c: Pos2, s: f32, pen: Pen) {
    let at = |x, y| c + vec2(x, y) * s;
    let line = Stroke::new(2.5 * s, INK);
    let poly = |points: &[(f32, f32)], fill| {
        p.add(Shape::convex_polygon(points.iter().map(|&(x, y)| at(x, y)).collect(), fill, line));
    };
    let body = |x, w, h, fill| {
        p.rect(Rect::from_center_size(at(x, 0.), vec2(w, h) * s), 4, fill, line, StrokeKind::Middle);
    };
    match pen {
        Pen::Ink | Pen::Chalk => {
            let chalk = pen == Pen::Chalk;
            let h = if chalk { 12. } else { 9. };
            let color = if chalk { Color32::from_rgb(236, 144, 135) } else { Color32::from_rgb(149, 203, 217) };
            poly(&[(12., -h), (24., -h), (39., -2.), (39., 2.), (24., h), (12., h)], if chalk { color } else { Color32::from_rgb(249, 222, 186) });
            body(-7., 59., 2. * h, color);
            p.line_segment([at(-23., -h), at(-23., h)], line);
            if chalk {
                p.line_segment([at(10., -h), at(10., h)], line);
            } else {
                p.circle_filled(at(37., 0.), 4. * s, INK);
            }
        }
        Pen::Soft => {
            poly(&[(-40., 0.), (-35., -4.), (10., -7.), (10., 7.), (-35., 4.)], Color32::from_rgb(154, 205, 156));
            body(10., 13., 17., WHITE);
            poly(&[(17., -7.), (24., -12.), (33., -10.), (43., 1.), (29., 10.), (22., 10.), (17., 6.)], Color32::from_rgb(175, 111, 78));
        }
        Pen::Eraser => {
            body(0., 57., 31., WHITE);
            body(-9., 39., 32., Color32::from_rgb(183, 210, 237));
            p.line_segment([at(-20., 0.), at(1., 0.)], line);
        }
        Pen::Bucket => {
            poly(&[(-23., 1.), (-1., -19.), (18., 0.), (-5., 20.)], SELECTED);
            p.line_segment([at(-22., 1.), at(17., 1.)], line);
            p.line_segment([at(-8., -21.), at(0., -5.)], line);
            p.circle_filled(at(22., 12.), 6. * s, Color32::from_rgb(56, 148, 183));
        }
    }
}

impl State {
    pub(super) fn draw(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let r = ui.max_rect();
        let s = (r.width() / 1120.).min(r.height() / 768.).clamp(0.35, 1.3);
        let x = r.left();
        let y = r.top();
        let top = y + 96. * s;
        let right = r.right() - 240. * s;
        let left = x + 152. * s;
        let pane = Rect::from_min_max(pos2(left, top), pos2(right, r.bottom()));
        let mut changed = false;
        let mut action = None;
        for (i, label) in ["さくひん", "もどす", "すすむ", "ぷりんと"].into_iter().enumerate() {
            let px = if i == 3 { r.right() - 188. * s } else { x + (16. + i as f32 * 180.) * s };
            let rect = Rect::from_min_size(pos2(px, y + 8. * s), vec2(164., 80.) * s);
            let enabled = app.session.active().is_some_and(|d| match i {
                1 => d.history.can_undo(),
                2 => d.history.can_redo(),
                _ => true,
            });
            let response = tile(
                ui,
                rect,
                label,
                if i == 3 {
                    SUN
                } else if enabled {
                    WHITE
                } else {
                    PANEL
                },
                false,
            );
            let c = rect.center();
            let mut p = ui.painter().clone();
            if !enabled {
                p.set_opacity(0.53);
            }
            glyph(&p, c - vec2(50., 0.) * s, s, i);
            p.text(c + vec2(25., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(23. * s), INK);
            if enabled && response.clicked() {
                action = Some(i);
            }
        }
        let names = ["ぺん", "くれよん", "ふで", "けしごむ", "ばけつ"];
        for (i, pen) in [Pen::Ink, Pen::Chalk, Pen::Soft, Pen::Eraser, Pen::Bucket].into_iter().enumerate() {
            let active = self.kit.pen == pen;
            let rect = Rect::from_min_size(pos2(x + (if active { 20. } else { 8. }) * s, top + (16. + i as f32 * 108.) * s), vec2(124., 92.) * s);
            if tile(ui, rect, names[i], if active { SELECTED } else { WHITE }, active).clicked() {
                self.kit.select(pen);
                changed = true;
            }
            tool_icon(ui.painter(), rect.center() - vec2(0., 14.) * s, s, pen);
            ui.painter().text(rect.center() + vec2(0., 26.) * s, Align2::CENTER_CENTER, names[i], FontId::proportional(20. * s), INK);
        }
        let clear = Rect::from_min_size(pos2(x + 12. * s, r.bottom() - 86. * s), vec2(128., 68.) * s);
        if button(ui, clear, "ぜんぶけす", WHITE, false).clicked() {
            action = Some(4);
        }
        for (i, [a, b, c]) in COLORS.into_iter().enumerate() {
            let center = pos2(right + (80. + 80. * (i % 2) as f32) * s, top + (48. + 80. * (i / 2) as f32) * s);
            let rect = Rect::from_center_size(center, vec2(64., 64.) * s);
            let response = hit(ui, rect, NAMES[i]);
            if response.clicked() {
                self.kit.color(i);
                changed = true;
            }
            let radius = if response.hovered() { 31. } else { 28. };
            let p = ui.painter();
            p.circle(center, radius * s, Color32::from_rgb(a, b, c), Stroke::new(1.5 * s, INK));
            if i == self.kit.shade && self.kit.pen != Pen::Eraser {
                p.circle_stroke(center, 35. * s, Stroke::new(3. * s, INK));
                let check = check_color(i);
                p.add(Shape::line(vec![center + vec2(-11., 0.) * s, center + vec2(-3., 9.) * s, center + vec2(13., -10.) * s], Stroke::new(5. * s, check)));
            }
        }
        for (i, label) in ["ほそい", "ふつう", "ふとい"].into_iter().enumerate() {
            let center = pos2(right + (40. + 80. * i as f32) * s, top + 615. * s);
            let rect = Rect::from_center_size(center, vec2(64., 64.) * s);
            let selected = i == self.kit.width();
            if tile(ui, rect, label, if selected { SELECTED } else { WHITE }, selected).clicked() {
                self.kit.set_width(i);
                changed = true;
            }
            ui.painter().circle_filled(center, [4., 9., 15.][i] * s, INK);
        }
        if changed {
            self.kit.apply(app)?;
        }
        match action {
            Some(0) => {
                self.store.flush(app)?;
                self.store.refresh()?;
                self.scene = Scene::Gallery;
            }
            Some(1) => history(app, false),
            Some(2) => history(app, true),
            Some(3) => {
                self.store.flush(app)?;
                self.printer.open(app, ui.ctx());
            }
            Some(4) => self.scene = Scene::Erase,
            _ => {}
        }
        if action.is_some() || changed {
            ui.ctx().request_repaint();
        }
        canvas::document_area::each_pass(app, ui.ctx());
        app.stylus.use_pressure = false;
        let Some(idx) = app.session.active_index() else {
            self.scene = Scene::Gallery;
            return Ok(());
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
        Ok(())
    }
}

pub(super) fn erase(ui: &Ui) -> Option<bool> {
    let c = ui.max_rect().center();
    let s = (ui.max_rect().width() / 560.).min(1.);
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

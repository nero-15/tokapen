use super::{
    pieces::{self, Pose, Stack},
    *,
};
use egui::{Mesh, Shape, StrokeKind};

/// Focus can leave and return within a single frame. Do not let an old
/// release finish a tap, move a piece or commit an edit after that boundary.
#[derive(Default)]
struct Gesture {
    interrupted: bool,
    pane: Option<Rect>,
}
impl Gesture {
    fn allow(&mut self, ui: &Ui, pane: Rect) -> bool {
        let changed = self.pane.replace(pane).is_some_and(|last| last != pane);
        ui.input(|i| {
            if !i.focused
                || (changed && (i.pointer.primary_down() || i.pointer.primary_released()))
                || i.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(false)))
                || (i.pointer.primary_down() && !i.pointer.has_pointer())
            {
                self.interrupted = true;
            } else if i.pointer.primary_pressed() || (!i.pointer.primary_down() && !i.pointer.primary_released()) {
                self.interrupted = false;
            }
            !self.interrupted
        })
    }
}

#[derive(Default)]
pub(super) struct Cutting {
    gesture: Gesture,
    tracing: bool,
    rect: bool,
    photo: bool,
    points: Vec<Pos2>,
    preview: Option<(u64, TextureHandle)>,
    crop: Option<(pieces::Cut, TextureHandle)>,
}

pub(super) fn polygon(rect: bool, points: &[Pos2]) -> Vec<Pos2> {
    if !rect || points.len() < 2 {
        return points.to_vec();
    }
    let r = Rect::from_two_pos(points[0], points[points.len() - 1]);
    vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

impl Cutting {
    pub fn show(&mut self, app: &PhotocraftApp, ui: &Ui, l: &Layout) -> Result<Option<Page>, String> {
        let st = app.session.active().ok_or(FAIL)?;
        let doc = &st.doc;
        let id = st.active_layer.ok_or(FAIL)?;
        if self.preview.as_ref().is_none_or(|(r, _)| *r != st.revision) {
            self.preview = Some((st.revision, texture(ui.ctx(), doc, 1050)));
            self.crop = None;
        }
        let size = dims(doc);
        let r = fit(l.pane, size);
        let scale = r.width() / size.x;
        if !self.gesture.allow(ui, r) {
            if self.tracing {
                self.points.clear();
                self.tracing = false;
            }
            if let Some((_, base)) = &self.preview {
                image(ui, base, r);
            }
            l.title(ui, "もういちど おしてね");
            return Ok(None);
        }
        if l.btn(ui, 2, "じゆう", !self.rect) {
            *self = Self::default();
        }
        if l.btn(ui, 3, "しかく", self.rect) {
            *self = Self { rect: true, ..Default::default() };
        }
        for (i, label) in ["せんだけ", "しゃしんも"].into_iter().enumerate() {
            if l.half(ui, 4, i, 2, label, self.photo == (i == 1)) && self.photo != (i == 1) {
                self.photo = i == 1;
                self.crop = None;
            }
        }
        if self.crop.is_none() {
            l.title(ui, "うごかす ところを かこんでね");
            if let Some((_, base)) = &self.preview {
                image(ui, base, r);
            }
            let response = ui.interact(r, ui.make_persistent_id("collage-cut"), Sense::click_and_drag());
            self.tracing = response.is_pointer_button_down_on();
            if self.tracing || response.drag_stopped() {
                if let Some(pos) = response.interact_pointer_pos() {
                    if ui.input(|i| i.pointer.primary_pressed()) {
                        self.points.clear();
                    }
                    let point = ((r.clamp(pos) - r.min) / scale).to_pos2();
                    if self.points.len() < 4096 && self.points.last().is_none_or(|last| last.distance(point) * scale > 1.) {
                        self.points.push(point);
                    }
                }
            }
            let poly = polygon(self.rect, &self.points);
            if poly.len() > 1 {
                let path = poly.iter().map(|p| r.min + p.to_vec2() * scale).collect::<Vec<_>>();
                ui.painter().add(Shape::closed_line(path.clone(), Stroke::new(5., WHITE)));
                ui.painter().add(Shape::closed_line(path, Stroke::new(2., INK)));
            }
            if l.btn(ui, 5, "きりぬく", true) {
                let cut = pieces::cut(doc, id, &poly, self.photo)?;
                let t = texture(ui.ctx(), &cut.piece, 720);
                self.crop = Some((cut, t));
                ui.ctx().request_repaint();
            }
        } else if let Some((crop, t)) = &self.crop {
            l.title(ui, if self.photo { "しゃしんを ふくむ シール" } else { "この かたちで いい？" });
            let area = fit(l.pane.shrink(14. * l.s), t.size_vec2());
            ui.painter().rect_filled(area, 5., Color32::from_rgb(203, 227, 228));
            image(ui, t, area);
            if !self.photo {
                for (row, name, moving) in [(5, "うごかす", true), (6, "コピー", false)] {
                    if l.btn(ui, row, name, false) {
                        let mut place = Placement::new(ui.ctx(), crop.piece.clone(), false);
                        place.origin = Some(crop.center);
                        if moving {
                            place.hole = Some((st.revision, crop.hole.clone()));
                        }
                        return Ok(Some(Page::Place(Box::new(place))));
                    }
                }
                if l.btn(ui, 8, "およがせる", false) {
                    let mut sea = play::Sea::default();
                    sea.add(t.clone());
                    return Ok(Some(Page::Sea(sea)));
                }
            }
            if l.btn(ui, 7, "シールにする", true) {
                files::register(&book(self.photo), &crop.piece).map_err(|_| FAIL)?;
                return Ok(Some(Page::Menu));
            }
            if l.btn(ui, 9, "かこみなおす", false) {
                self.crop = None;
                self.points.clear();
            }
        }
        Ok(None)
    }
}

struct Layers {
    revision: u64,
    base: TextureHandle,
    ink: Option<TextureHandle>,
}

pub(super) struct Placement {
    gesture: Gesture,
    piece: Document,
    picture: TextureHandle,
    stack: Stack,
    origin: Option<Pos2>,
    hole: Option<(u64, Document)>,
    layers: Option<Layers>,
    pose: Option<Pose>,
    drag: Option<(Pose, Pos2, bool)>,
}

impl Placement {
    pub fn new(ctx: &Context, piece: Document, photo: bool) -> Self {
        Self {
            gesture: Gesture::default(),
            picture: texture(ctx, &piece, 930),
            piece,
            stack: if photo { Stack::Behind } else { Stack::Ink },
            origin: None,
            hole: None,
            layers: None,
            pose: None,
            drag: None,
        }
    }
    fn update_pose(&mut self, ui: &Ui, l: &Layout, r: Rect, size: Vec2) -> Pose {
        let zoom = r.width() / size.x;
        let small = dims(&self.piece);
        let home = (size.x / small.x).min(size.y / small.y) * 0.46;
        let initial =
            Pose { center: self.origin.unwrap_or((size * 0.5).to_pos2()), scale: if self.origin.is_some() { 1. } else { home }, angle: 0., flip: false };
        let mut p = self.pose.unwrap_or(initial);
        let quad = p.quad(small).map(|q| r.min + q.to_vec2() * zoom);
        let response = ui.interact(l.pane, ui.make_persistent_id("collage-place"), Sense::click_and_drag());
        if !self.gesture.allow(ui, r) {
            if let Some((before, _, _)) = self.drag.take() {
                p = before;
            }
            self.pose = Some(p);
            return p;
        } else if let Some(pos) = response.interact_pointer_pos() {
            let pointer = ((pos - r.min) / zoom).to_pos2();
            if response.clicked() {
                p.center = pointer;
            }
            if response.drag_started() {
                let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                let corner = quad.iter().any(|c| c.distance(press) < 24. * l.s);
                self.drag = Some((p, ((press - r.min) / zoom).to_pos2(), corner));
            }
            if let Some((start, from, corner)) = self.drag {
                if corner {
                    p.scale = start.scale * pointer.distance(start.center) / from.distance(start.center).max(1.);
                } else {
                    p.center = start.center + (pointer - from);
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        for (i, (name, v)) in [("←", vec2(-1., 0.)), ("→", vec2(1., 0.)), ("↑", vec2(0., -1.)), ("↓", vec2(0., 1.))].into_iter().enumerate() {
            if l.half(ui, 3 + i / 2, i % 2, 2, name, false) {
                p.center += v * (6. * l.s / zoom);
            }
        }
        if l.half(ui, 5, 0, 2, "−", false) {
            p.scale /= 1.18;
        }
        if l.half(ui, 5, 1, 2, "＋", false) {
            p.scale *= 1.18;
        }
        if l.half(ui, 6, 0, 2, "↶", false) {
            p.angle -= std::f32::consts::PI / 12.;
        }
        if l.half(ui, 6, 1, 2, "↷", false) {
            p.angle += std::f32::consts::PI / 12.;
        }
        if l.btn(ui, 7, "うらがえす", p.flip) {
            p.flip = !p.flip;
        }
        if l.btn(ui, 8, "まんなか", false) {
            p.center = (size * 0.5).to_pos2();
        }
        if l.btn(ui, 9, "もとにもどす", false) {
            p = initial;
        }
        p.center = Rect::from_min_size(Pos2::ZERO, size).clamp(p.center);
        p.scale = p.scale.clamp(home.min(1.) * 0.1, (home * 5.).max(1.));
        self.pose = Some(p);
        p
    }

    pub fn show(&mut self, app: &mut PhotocraftApp, ui: &Ui, l: &Layout) -> Result<bool, String> {
        let st = app.session.active().ok_or(FAIL)?;
        let id = st.active_layer.ok_or(FAIL)?;
        let size = dims(&st.doc);
        let r = fit(l.pane, size);
        let zoom = r.width() / size.x;
        let pose = self.update_pose(ui, l, r, size);
        if !self.gesture.interrupted && self.stack != Stack::Ink {
            for (i, (name, stack)) in [("うしろに", Stack::Behind), ("はりつけ", Stack::Front)].into_iter().enumerate() {
                if l.half(ui, 2, i, 2, name, self.stack == stack) && stack != self.stack {
                    self.stack = stack;
                    self.layers = None;
                }
            }
        }
        let base = match &self.hole {
            Some((rev, d)) if *rev == st.revision => d,
            Some(_) => return Ok(true),
            None => &st.doc,
        };
        if self.layers.as_ref().is_none_or(|v| v.revision != st.revision) {
            let mut bg = base.clone();
            let ink = if self.stack == Stack::Behind {
                let i = bg.layers.iter().position(|layer| layer.id == id).ok_or(FAIL)?;
                let mut top = base.clone();
                top.layers.drain(..i);
                bg.layers.truncate(i);
                Some(texture(ui.ctx(), &top, 1050))
            } else {
                None
            };
            self.layers = Some(Layers { revision: st.revision, base: texture(ui.ctx(), &bg, 1050), ink });
        }
        let quad = pose.quad(dims(&self.piece)).map(|q| r.min + q.to_vec2() * zoom);
        if quad.iter().any(|p| !r.contains(*p)) {
            l.title(ui, "かみの そとは きれるよ");
        } else {
            l.title(ui, "おく ところを おしてね。かどで おおきさを かえるよ");
        }
        let layers = self.layers.as_ref().ok_or(FAIL)?;
        image(ui, &layers.base, r);
        let mut mesh = Mesh::with_texture(self.picture.id());
        mesh.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);
        for v in &mut mesh.vertices {
            let i = match (v.uv.x > 0.5, v.uv.y > 0.5) {
                (false, false) => 0,
                (true, false) => 1,
                (true, true) => 2,
                (false, true) => 3,
            };
            v.pos = quad[i];
        }
        ui.painter().with_clip_rect(r).add(mesh);
        if let Some(t) = &layers.ink {
            image(ui, t, r);
        }
        let painter = ui.painter().with_clip_rect(l.pane);
        painter.add(Shape::closed_line(quad.to_vec(), Stroke::new(1.5, EDGE)));
        for c in quad {
            painter.circle(c, 9. * l.s, SUN, Stroke::new(2., INK));
        }
        painter.rect_stroke(r, 0., Stroke::new(1., EDGE), StrokeKind::Inside);
        if l.btn(ui, 10, "きめる", true) && !self.gesture.interrupted {
            let base = self.hole.as_ref().map_or(st.doc.as_ref(), |(_, hole)| hole);
            let updated = pieces::apply(base.clone(), id, &self.piece, pose, self.stack)?;
            app.session
                .edit("はりつけ", move |doc, _| {
                    *doc = updated;
                    Ok(())
                })
                .map_err(|_| FAIL)?;
            ui.ctx().request_repaint();
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
#[path = "arrange/tests.rs"]
mod tests;

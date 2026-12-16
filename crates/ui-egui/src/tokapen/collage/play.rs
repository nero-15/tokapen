use super::*;
use std::time::Duration;

pub(super) fn fish() -> Result<Document, String> {
    shape(None)
}

/// The template only sees the active ink surface. A photo, even when it is
/// visible through a stroke, must never become part of the swimming fish.
pub(super) fn decorated(doc: &Document, id: photocraft_doc::LayerId) -> Result<Document, String> {
    if !pieces::valid(doc, id) {
        return Err(FAIL.into());
    }
    let mut ink = Document::new("もよう", doc.size, photocraft_doc::ColorMode::Rgb, photocraft_doc::SampleType::U8);
    let mut layer = photocraft_doc::Layer::raster("もよう", doc.pixel_format());
    *layer.surface_mut().ok_or(FAIL)? = doc.layer(id).and_then(|l| l.surface()).ok_or(FAIL)?.clone();
    ink.layers.push(layer);
    let design = fit(Rect::from_min_size(Pos2::ZERO, dims(doc)), vec2(160., 96.));
    let r = photocraft_doc::Rect::new(design.left().round() as i32, design.top().round() as i32, design.right().round() as i32, design.bottom().round() as i32);
    if r.is_empty() {
        return Err(FAIL.into());
    }
    let pixels = photocraft_compose::render_reduced_rect(&ink, r, 640, 384).to_rgba8();
    shape(Some(&pixels.pixels))
}

fn shape(ink: Option<&[u8]>) -> Result<Document, String> {
    let mut data = Vec::with_capacity(640 * 384 * 4);
    for j in 0..384 {
        for i in 0..640 {
            let x = i as f32 / 4.;
            let dy = j as f32 / 4. - 48.;
            let mut p: [u8; 4] = if (x - 124.).hypot(dy + 10.) < 6. {
                [26, 56, 75, 255]
            } else if ((x - 92.) / 62.).powi(2) + (dy / 43.).powi(2) < 1. {
                if (60.0..72.).contains(&x) || (85.0..97.).contains(&x) { [255, 239, 177, 255] } else { [250, 119, 90, 255] }
            } else if x >= 4. && dy.abs() < 0.87 * (50. - x) {
                [255, 164, 72, 255]
            } else {
                [0; 4]
            };
            if p[3] > 0
                && let Some(bytes) = ink
            {
                let offset = (j * 640 + i) * 4;
                let alpha = bytes[offset + 3] as u32;
                for k in 0..3 {
                    p[k] = ((bytes[offset + k] as u32 * alpha + p[k] as u32 * (255 - alpha) + 127) / 255) as u8;
                }
            }
            data.extend_from_slice(&p);
        }
    }
    pieces::raster(640, 384, &data)
}

#[derive(Default)]
pub(super) struct Sea {
    actors: Vec<Actor>,
    running: bool,
}
struct Actor {
    texture: TextureHandle,
    pos: Pos2,
    velocity: f32,
    target: Option<Pos2>,
    depth: f32,
}

impl Sea {
    pub fn add(&mut self, texture: TextureHandle) {
        let i = self.actors.len();
        let pos = pos2(0.2 + 0.28 * (i % 3) as f32, 0.18 + 0.19 * ((i * 3) % 4) as f32);
        let velocity = (0.07 + (i % 5) as f32 * 0.025) * if i % 2 == 0 { 1. } else { -1. };
        self.actors.push(Actor { texture, pos, velocity, target: None, depth: pos.y });
        self.running = false;
    }

    pub fn show(&mut self, state: &mut State, ui: &Ui, l: &Layout) -> Result<Option<Page>, String> {
        if l.btn(ui, 2, if self.running { "とめる" } else { "およがせる" }, true) {
            self.running = !self.running;
        }
        if self.actors.len() < 12 && l.btn(ui, 3, "もういっぴき", false) {
            let mut picker = Picker::new(state, Purpose::Swim)?;
            picker.sea = Some(std::mem::take(self));
            return Ok(Some(Page::Pick(picker)));
        }
        l.title(ui, "わたしの すいぞくかん");
        let r = l.pane;
        let p = ui.painter().with_clip_rect(r);
        for i in 0..48 {
            let y = r.top() + r.height() * i as f32 / 48.;
            p.rect_filled(
                Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), r.height() / 48. + 1.)),
                0.,
                Color32::from_rgb(151 - 2 * i, 228 - i * 2, 241 - i),
            );
        }
        for i in 0..30 {
            let x = r.left() + r.width() * (i as f32 / 29.);
            let y = r.bottom() - r.height() * 0.04;
            p.circle_filled(pos2(x, y + r.height() * 0.07), r.height() * (0.054 + 0.01 * (i % 4) as f32), Color32::from_rgb(245, 218, 156));
        }
        let dt = ui.input(|i| i.stable_dt.min(0.08));
        for (i, a) in self.actors.iter_mut().enumerate() {
            if self.running {
                if let Some(target) = a.target {
                    a.pos += (target - a.pos) * (dt * 3.);
                    if a.pos.distance(target) < 0.01 {
                        a.target = None;
                        a.depth = a.pos.y;
                    }
                } else {
                    a.pos.x += a.velocity * dt;
                    if !(0.10..=0.90).contains(&a.pos.x) {
                        a.velocity = -a.velocity;
                        a.pos.x = a.pos.x.clamp(0.10, 0.90);
                    }
                    a.pos.y = a.depth + 0.035 * (a.pos.x * 13.).sin();
                }
            }
            let card = Rect::from_center_size(r.min + a.pos.to_vec2() * r.size(), r.size() * 0.22);
            let target = fit(card, a.texture.size_vec2());
            let mut uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
            if a.velocity < 0. {
                uv.min.x = 1.;
                uv.max.x = 0.;
            }
            p.image(a.texture.id(), target, uv, WHITE);
            if ui.interact(card, ui.make_persistent_id(("swim", i)), Sense::click()).clicked() {
                a.target = Some(pos2(0.5, 0.68));
                a.velocity = a.velocity.abs() * if a.pos.x < 0.5 { 1. } else { -1. };
            }
        }
        if self.running {
            ui.ctx().request_repaint_after(Duration::from_millis(24));
        }
        Ok(None)
    }
}

// Parameterize by arc length. A self-intersection has two distinct times.
pub(super) fn along(points: &[Pos2], t: f32) -> Pos2 {
    let Some(&last) = points.last() else { return Pos2::ZERO };
    let mut remaining = points.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * t.clamp(0., 1.);
    if t >= 1. {
        return last;
    }
    for w in points.windows(2) {
        let d = w[0].distance(w[1]);
        if d > 0. && remaining <= d {
            return w[0] + (w[1] - w[0]) * (remaining / d);
        }
        remaining -= d;
    }
    last
}

pub(super) struct Route {
    picture: TextureHandle,
    points: Vec<Pos2>,
    progress: f32,
    speed: usize,
    round: bool,
    running: bool,
}

impl Route {
    pub fn new(picture: TextureHandle) -> Self {
        Self { picture, points: Vec::new(), progress: 0., speed: 1, round: false, running: false }
    }
    pub fn show(&mut self, ui: &Ui, l: &Layout) {
        l.title(ui, "みちをかく");
        let r = l.pane;
        ui.painter().rect_filled(r, 14., WHITE);
        for (i, text) in ["ゆっくり", "ふつう", "はやい"].into_iter().enumerate() {
            if l.btn(ui, 2 + i, text, self.speed == i) {
                self.speed = i;
            }
        }
        for (i, text) in ["かたみち", "おうふく"].into_iter().enumerate() {
            if l.btn(ui, 5 + i, text, self.round == (i == 1)) {
                self.round = i == 1;
                self.progress = 0.;
                self.running = false;
            }
        }
        if l.btn(ui, 8, "かきなおす", false) {
            self.points.clear();
            self.progress = 0.;
            self.running = false;
        }
        if self.points.len() >= 2 && l.btn(ui, 7, if self.running { "とめる" } else { "はしる" }, true) {
            if self.progress >= 1. {
                self.progress = 0.;
            }
            self.running = !self.running;
        }
        let field = r.shrink2(r.size() * 0.09);
        let hit = ui.interact(r, ui.make_persistent_id("draw-road"), Sense::click_and_drag());
        if let Some(point) = hit.interact_pointer_pos()
            && hit.is_pointer_button_down_on()
        {
            if ui.input(|i| i.pointer.primary_pressed()) {
                self.points.clear();
                self.progress = 0.;
                self.running = false;
            }
            let uv = ((field.clamp(point) - field.min) / field.size()).to_pos2();
            if self.points.len() < 4096 && self.points.last().is_none_or(|p| p.distance(uv) > 0.001) {
                self.points.push(uv);
            }
        }
        let path = self.points.iter().map(|p| field.min + field.size() * p.to_vec2()).collect::<Vec<_>>();
        if path.len() > 1 {
            ui.painter().add(egui::Shape::line(path.clone(), Stroke::new(4. * l.s, EDGE)));
        } else {
            ui.painter().text(field.center_top(), Align2::CENTER_TOP, "ここに みちを かいてね", FontId::proportional(22. * l.s), INK);
        }
        if self.running {
            let step = ui.input(|i| i.stable_dt.min(0.08)) * [0.10, 0.19, 0.32][self.speed];
            self.progress += (if self.round { 0.5 } else { 1. }) * step;
            if self.progress >= 1. {
                self.progress = 1.;
                self.running = false;
            }
            ui.ctx().request_repaint_after(Duration::from_millis(24));
        }
        let t = if self.round { 1. - (2. * self.progress - 1.).abs() } else { self.progress };
        let center = if path.is_empty() { field.center() } else { along(&path, t) };
        image(ui, &self.picture, fit(Rect::from_center_size(center, r.size() * 0.17), self.picture.size_vec2()));
    }
}

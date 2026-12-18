//! Opening the home screen never creates a document or reads the adult file history.
use super::{
    backgrounds, gallery,
    model::Pen,
    screen::{self, EDGE, INK, SELECTED, SUN},
    store::Store,
};
use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui, vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    New,
    Resume,
    Album,
    Gallery,
    Adult,
    Import,
    Vehicles,
    Reference,
    Pen(Pen),
    Open(PathBuf),
    Background(usize),
}

pub(super) fn image(ui: &Ui, texture: &egui::TextureHandle, rect: Rect) {
    let size = texture.size_vec2();
    let factor = (rect.width() / size.x).min(rect.height() / size.y);
    if factor > 0. {
        let dst = Rect::from_center_size(rect.center(), size * factor);
        egui::Image::new((texture.id(), dst.size())).corner_radius(9).paint_at(ui, dst);
    }
}
fn brand(ui: &Ui, logo: bool, bounds: Rect) {
    let (name, data): (&str, &[u8]) = if logo {
        ("logo", include_bytes!("../../../../assets/app-icon/logo.svg"))
    } else {
        ("mascot", include_bytes!("../../../../assets/app-icon/mascot.svg"))
    };
    if let Some(t) = backgrounds::cached(ui.ctx(), name, || egui_extras::image::load_svg_bytes(data, &Default::default()).ok()) {
        image(ui, &t, bounds);
    }
}
pub(super) fn tile(ui: &Ui, r: Rect, id: &str, label: &str, active: bool, fill: Color32) -> egui::Response {
    let resp = screen::state_hit(ui, r, id, label, active, None);
    let hover = active && (resp.hovered() || resp.has_focus());
    let edge = if hover { Stroke::new(2.5, EDGE) } else { Stroke::new(1., Color32::from_rgb(202, 222, 235)) };
    ui.painter().rect(r, 12, if resp.is_pointer_button_down_on() { SELECTED } else { fill }, edge, StrokeKind::Inside);
    resp
}
pub(super) fn button(ui: &Ui, r: Rect, id: &str, label: &str, fill: Color32, size: f32) -> bool {
    let hit = tile(ui, r, id, label, true, fill);
    let fit = ((r.width() - 8.) / label.chars().count().max(1) as f32).min(r.height() * 0.54);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size.min(fit).max(9.)), INK);
    hit.clicked()
}

struct Layout {
    area: Rect,
    narrow: bool,
    s: f32,
}
impl Layout {
    fn new(area: Rect) -> Self {
        let narrow = area.width() < 800.;
        let s = (area.height() / 768.).min(area.width() / if narrow { 520. } else { 1120. }).clamp(0.48, 1.5);
        Self { area, narrow, s }
    }
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let unit = self.area.size() / vec2(if self.narrow { 520. } else { 1366. }, 768.);
        Rect::from_min_size(self.area.min + unit * vec2(x, y), unit * vec2(w, h))
    }
    fn new_button(&self) -> Rect {
        if self.narrow { self.at(20., 190., 219., 62.) } else { self.at(365., 208., 232., 62.) }
    }
    fn photo_button(&self) -> Rect {
        if self.narrow { self.at(20., 263., 219., 48.) } else { self.at(614., 208., 218., 62.) }
    }
    fn preview(&self) -> Rect {
        if self.narrow { self.at(258., 147., 242., 164.) } else { self.at(914., 94., 328., 208.) }
    }
    fn row(&self, index: usize, n: usize, y: f32, h: f32) -> Rect {
        let margin = if self.narrow { 16. } else { 44. };
        let w = ((if self.narrow { 520. } else { 1366. }) - 2. * margin) / n as f32;
        self.at(margin + index as f32 * w + 4., y, w - 8., h)
    }
}

pub(super) fn show(ui: &mut Ui, store: &mut Store, current: Option<&Path>, can_resume: bool) -> Option<Action> {
    let a = ui.max_rect();
    if a.width() < 200. || a.height() < 245. {
        return None;
    }
    let l = Layout::new(a);
    let s = l.s;
    let rect = |x, y, w, h| l.at(x, y, w, h);
    let p = ui.painter();
    let white = Color32::WHITE;
    let full = if l.narrow { 520. } else { 1366. };
    let mut result = None;
    let title = |r: Rect, name: &str, sz: f32| {
        let font = FontId::proportional(sz * s);
        p.text(r.left_center(), Align2::LEFT_CENTER, name, font.clone(), INK);
        p.text(r.left_center() + vec2(0.65 * s, 0.), Align2::LEFT_CENTER, name, font, INK);
    };
    p.rect_filled(a, 0, Color32::from_rgb(245, 250, 253));
    p.rect_filled(rect(0., 0., full, 72.), 0, white);
    p.rect_filled(rect(0., 72., full, 259.), 0, Color32::from_rgb(226, 244, 255));
    if l.narrow {
        brand(ui, true, rect(14., 15., 147., 42.));
        title(rect(20., 86., 470., 52.), "今日は、何を描く？", 29.);
        brand(ui, false, rect(46., 130., 158., 58.));
    } else {
        brand(ui, true, rect(40., 12., 198., 47.));
        brand(ui, false, rect(77., 85., 251., 231.));
        title(rect(364., 110., 500., 77.), "今日は、何を描く？", 38.);
        p.line_segment([rect(368., 181., 1., 1.).min, rect(521., 176., 1., 1.).min], Stroke::new(4. * s, Color32::from_rgb(115, 200, 237)));
        p.rect_filled(rect(1021., 85., 106., 26.), 3, SUN);
    }
    let (gallery, add, adult) = if l.narrow {
        (rect(169., 14., 79., 44.), rect(255., 14., 126., 44.), rect(388., 14., 119., 44.))
    } else {
        (rect(318., 13., 126., 46.), rect(952., 13., 182., 46.), rect(1152., 13., 175., 46.))
    };
    if button(ui, gallery, "home.gallery", "作品", white, 18. * s) {
        result = Some(Action::Gallery);
    }
    if !l.narrow && button(ui, rect(456., 13., 164., 46.), "home.photos", "写真と背景", white, 18. * s) {
        result = Some(Action::Album);
    }
    if gallery::adult_hold(ui, add, "home.import", "写真を追加　2秒長押し") {
        result = Some(Action::Import);
    }
    if gallery::adult_hold(ui, adult, "home.adult", "大人用　2秒長押し") {
        result = Some(Action::Adult);
    }
    if button(ui, l.new_button(), "home.new", "新しく描く", SUN, 23. * s) {
        result = Some(Action::New);
    }
    if button(ui, l.photo_button(), "home.album", "写真に描く", white, 22. * s) {
        result = Some(Action::Album);
    }
    let recent = current.and_then(|dir| store.entries.iter().position(|e| dir == e.dir)).unwrap_or(0);
    let hero = l.preview();
    let (id, label) = if can_resume { ("home.resume", "つづきから") } else { ("home.reference", "お手本を見て描く") };
    let resume = tile(ui, Rect::from_min_max(hero.min, hero.max + vec2(0., 14. * s)), id, label, true, white);
    if let Some(entry) = store.entries.get_mut(recent) {
        if let Some(t) = gallery::preview(ui.ctx(), entry) {
            image(ui, t, hero.shrink(7. * s));
        } else {
            p.text(hero.center(), Align2::CENTER_CENTER, "見本を表示できません", FontId::proportional(14. * s), INK);
        }
    } else if let Some(t) = backgrounds::whale(ui.ctx()) {
        image(ui, &t, hero.shrink(8. * s));
    }
    if !l.narrow {
        p.rect_filled(rect(1021., 84., 106., 23.), 3, Color32::from_rgb(255, 224, 148));
    }

    let pill = Rect::from_center_size(hero.center_bottom() - vec2(0., 6. * s), vec2((203. * s).min(hero.width()), 40. * s));
    p.rect_filled(pill, 19, INK);
    p.text(pill.center(), Align2::CENTER_CENTER, label, FontId::proportional(16. * s), white);
    if resume.clicked() {
        result = Some(if can_resume { Action::Resume } else { Action::Reference });
    }
    let margin = if l.narrow { 20. } else { 48. };
    let history = store.entries.len() > 1;
    title(rect(margin, 344., 300., 41.), if history { "最近の作品" } else { "好きな筆で描く" }, 24.);
    if history {
        let count = if l.narrow { 3 } else { 6 };
        for (slot, (i, entry)) in store.entries.iter_mut().enumerate().filter(|(i, _)| *i != recent).take(count).enumerate() {
            let r = l.row(slot, count, 397., 137.);
            let label = gallery::name(entry, i);
            if tile(ui, r, &format!("home.art.{slot}"), &label, true, white).clicked() {
                result = Some(Action::Open(entry.dir.clone()));
            }
            if let Some(t) = gallery::preview(ui.ctx(), entry) {
                image(ui, t, r.shrink(4.));
            }
            p.with_clip_rect(r.translate(vec2(0., r.height()))).text(
                r.center_bottom() + vec2(0., 5.),
                Align2::CENTER_TOP,
                label,
                FontId::proportional(15. * s),
                INK,
            );
        }
    } else {
        for (i, pen) in [Pen::Ink, Pen::Chalk, Pen::Rainbow, Pen::Dots, Pen::Star, Pen::Confetti].into_iter().enumerate() {
            let r = if l.narrow { l.row(i % 3, 3, 390. + (i / 3) as f32 * 84., 77.) } else { l.row(i, 6, 391., 148.) };
            let label = screen::pen_name(pen, false);
            if tile(ui, r, &format!("home.pen.{i}"), label, true, white).clicked() {
                result = Some(Action::Pen(pen));
            }
            screen::icons::tool_icon(p, r.center() - vec2(0., 14. * s), if l.narrow { 0.69 * s } else { 1.28 * s }, pen);
            p.text(r.center_bottom() - vec2(0., 10. * s), Align2::CENTER_BOTTOM, label, FontId::proportional(17. * s), INK);
        }
    }
    title(rect(margin, 570., 220., 45.), "乗り物に描く", 23.);
    if button(ui, rect(full - margin - 180., 570., 180., 45.), "home.vehicles", "乗り物 10枚を見る", SELECTED, 16. * s) {
        result = Some(Action::Vehicles);
    }
    let n = if l.narrow { 3 } else { 7 };
    for (i, index) in [20, 24, 27, 21, 28, 22, 25].into_iter().take(n).enumerate() {
        let r = l.row(i, n, 628., 120.);
        if tile(ui, r, &format!("home.background.{index}"), backgrounds::NAMES[index], true, white).clicked() {
            result = Some(Action::Background(index));
        }
        if let Some(t) = backgrounds::thumbnail(ui.ctx(), index) {
            image(ui, &t, r.shrink(3.));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn main_actions_do_not_move_or_overlap_on_small_screens() {
        for (w, h) in [(1366., 768.), (960., 540.), (800., 600.), (500., 800.)] {
            let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h));
            let l = Layout::new(area);
            let cards = [l.new_button(), l.photo_button(), l.preview()];
            for (i, r) in cards.iter().enumerate() {
                assert!(area.contains_rect(*r));
                assert!(cards[..i].iter().all(|other| !other.intersects(*r)));
            }
            for n in [3, 6, 7] {
                assert!(area.contains_rect(l.row(n - 1, n, 628., 120.)));
            }
        }
    }
}

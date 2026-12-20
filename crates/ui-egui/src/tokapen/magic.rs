//! Transient trial surfaces and child-only guides. Only accepting or finishing
//! a stroke can ever call Session::edit.
use super::{EDGE, INK, PANEL, SELECTED, WHITE, button, state_hit};
use crate::tokapen::{
    State,
    model::{Kit, Pen},
};
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, vec2};
use photocraft_color::PixelFormat;
use photocraft_doc::Rect as Area;
use photocraft_paint::StrokePoint;
use photocraft_raster::Surface;
#[path = "magic/canvas.rs"]
mod canvas;
#[path = "magic/engine.rs"]
mod engine;
#[path = "magic/hint.rs"]
mod hint;
#[path = "magic/pattern.rs"]
mod pattern;
#[path = "magic/pixels.rs"]
mod pixels;
#[cfg(test)]
#[path = "magic/tests.rs"]
mod tests;

use Pen::*;
type Group = [(Pen, &'static str); 3];
const GROUPS: [Group; 10] = [
    [(Neon, "ねおん"), (Stardust, "ほしくず"), (Pearl, "しんじゅ")],
    [(Road, "どうろ"), (Rails, "せんろ"), (Feet, "あしあと")],
    [(Band, "おび"), (Flutter, "ひらひら"), (Ribbon, "りぼん")],
    [(Grass, "くさ"), (Fur, "けなみ"), (Foam, "あわ")],
    [(Four, "４つ"), (Six, "６つ"), (Eight, "８つ")],
    [(Spectrum, "にじ"), (Sky, "ほしぞら"), (Cover, "ぬりなおす")],
    [(Water, "みずをたす"), (Wash, "すいさい"), (Dry, "かわかす")],
    [(Round, "まる"), (CutStar, "ほし"), (Leaf, "はっぱ")],
    [(Pull, "のばす"), (Swirl, "うずまき"), (Wave, "なみ")],
    [(Snap, "ぴたっ"), (Snap, "ぴたっ"), (Snap, "ぴたっ")],
];
const TABS: [&str; 12] =
    ["ひかる", "ころころ", "りぼんのせかい", "もこもこ", "まんげきょう", "けずる", "じわっと", "かたぬき", "くるくる", "かたち", "どっとえ", "ひんと"];

pub(crate) struct Studio {
    pub(crate) stencil: Option<Pen>,
    sheet: Option<Pen>,
    center: Vec2,
    radius: f32,
    warp_strength: [f32; 3],
    direct_warp: bool,
    gesture: canvas::Gesture,
    pending_warp: Option<((photocraft_doc::DocId, photocraft_doc::LayerId, u64), Surface)>,
    warp_copy: Option<photocraft_doc::DocId>,
    pattern: pattern::Tile,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            sheet: None,
            stencil: None,
            center: Vec2::splat(0.5),
            radius: 0.25,
            warp_strength: [0.65; 3],
            direct_warp: false,
            gesture: Default::default(),
            pending_warp: None,
            warp_copy: None,
            pattern: Default::default(),
        }
    }
}
impl Studio {
    pub(in crate::tokapen) fn active(&self) -> bool {
        self.gesture.source.is_some() || self.pending_warp.is_some()
    }
    pub(in crate::tokapen) fn available(&self, pen: Pen) -> bool {
        match pen {
            Spectrum | Sky => self.sheet == Some(pen),
            Cover => self.sheet.is_some(),
            _ => true,
        }
    }
    fn strength(&self, pen: Pen) -> f32 {
        match pen {
            Pull => self.warp_strength[0],
            Swirl => self.warp_strength[1],
            Wave => self.warp_strength[2],
            _ => 0.65,
        }
    }
    fn set_stencil(&mut self, shape: Pen, width: usize) {
        self.stencil = Some(shape);
        self.radius = [0.12, 0.25, 0.42][width];
    }
    pub(crate) fn cancel_gesture(&mut self) {
        self.gesture = Default::default();
        self.pending_warp = None;
    }
}

#[derive(Default)]
pub(crate) struct Pad {
    texture: Option<TextureHandle>,
    cards: Vec<TextureHandle>,
    points: Vec<StrokePoint>,
    choice: Option<Pen>,
    tab: Option<usize>,
    width: Option<usize>,
    strength: Option<f32>,
    tile: Option<pattern::Editor>,
    hint: hint::Hint,
    remove: bool,
    resume: bool,
    direct: bool,
}

fn uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.))
}
fn texture(ui: &Ui, surface: &Surface, area: Area) -> TextureHandle {
    let size = [area.width() as usize, area.height() as usize];
    let mut data = vec![[0; 4]; size[0] * size[1]];
    surface.read_rgba8_into(area, &mut data);
    ui.ctx().load_texture("tokapen-magic", egui::ColorImage::from_rgba_unmultiplied(size, data.as_flattened()), egui::TextureOptions::LINEAR)
}
fn tab_for(pen: Pen) -> usize {
    GROUPS.iter().position(|g| g.iter().any(|item| item.0 == pen)).unwrap_or(0)
}
pub(super) fn reading(pen: Pen) -> &'static str {
    GROUPS.iter().flatten().find(|item| item.0 == pen).map_or("", |item| item.1)
}
fn sample(index: usize) -> Vec<StrokePoint> {
    (0..=48)
        .map(|i| {
            let t = i as f64 / 48.;
            let (x, y) = match index {
                1 => (240. + 65. * (t * std::f64::consts::TAU).cos(), 80. + 65. * (t * std::f64::consts::TAU).sin()),
                2 => (50. + 380. * t, 116. - 72. * t),
                _ => (40. + 400. * t, 80. + 39. * (t * std::f64::consts::TAU).sin()),
            };
            StrokePoint::new(x, y, 0.4 + 0.6 * t as f32)
        })
        .collect()
}
/// A visual index uses a fixed swatch, independent of paper / undo / current colour.
/// Cache the real brush rendering per context rather than rasterizing every frame.
pub(in crate::tokapen) fn thumbnail(ui: &Ui, pen: Pen, r: Rect) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let id = egui::Id::unique(("tokapen.shelf", pen as usize));
    let existing = ui.ctx().data_mut(|d| d.get_temp::<TextureHandle>(id));
    let tex = existing.unwrap_or_else(|| {
        let mut kit = Kit::default();
        kit.mixed = Some([42, 126, 181]);
        let points = if pen == Bucket { vec![StrokePoint::new(240., 80., 1.)] } else { sample(0) };
        let image = preview(ui, &kit, pen, &points);
        ui.ctx().data_mut(|d| d.insert_temp(id, image.clone()));
        image
    });
    ui.painter().image(tex.id(), r, uv(), WHITE);
}

fn preview(ui: &Ui, kit: &Kit, pen: Pen, points: &[StrokePoint]) -> TextureHandle {
    let area = Area::new(0, 0, 480, 160);
    let mut surface = Surface::new(PixelFormat::RGBA8);
    let mut studio = Studio::default();
    let mut brush = kit.adjusted(pen);
    let w = kit.pad.width.unwrap_or(kit.magic_width(pen));
    brush.size = crate::tokapen::brushes::settings(pen, w).size * 0.34;
    let [r, g, b] = kit.rgb().map(|v| v as f32 / 255.);
    brush.color = [r, g, b, 1.];
    match pen {
        Bucket => {
            // Use the same region solver and fill as the document on a small
            // enclosed sample. A tap either side of the line fills that side.
            let mut border = kit.adjusted(Ink);
            border.color = [0.12, 0.24, 0.36, 1.];
            border.size = 6.;
            engine::draw(&mut surface, &studio, Ink, &border, &sample(1), area);
            let mut pixels = vec![[0; 4]; (area.width() * area.height()) as usize];
            surface.read_rgba8_into(area, &mut pixels);
            let seed = points.last().map_or((240, 80), |point| (point.x as i32, point.y as i32));
            if let Some(region) = crate::tokapen::bucket::region(pixels, area, seed) {
                photocraft_algo::paint::bucket_fill_region_src(&mut surface, &region, 1., None, false, |_, _| brush.color);
            }
        }
        Eraser => {
            surface.fill_rect(area, &[0.2, 0.58, 0.8, 1.]);
            engine::draw(&mut surface, &studio, pen, &brush, points, area);
        }
        Spectrum | Sky | Cover | Water | Wash | Dry => {
            let mut wet = Surface::new(PixelFormat::GRAY8);
            if matches!(pen, Spectrum | Sky) {
                surface.fill_rect(area, &pixels::BLACK);
            }
            if pen == Cover {
                surface.fill_rect(area, &[0.98, 0.67, 0.31, 1.]);
            }
            if matches!(pen, Water | Dry) {
                if pen == Dry {
                    wet.fill_rect(area, &[1.]);
                }
                pixels::paint(&mut surface, &mut wet, pen, &brush, points, area);
                for x in (0..480).step_by(7) {
                    for y in (0..160).step_by(7) {
                        if wet.rgba(x, y)[0] > 0.1 {
                            surface.fill_rect(Area::new(x, y, x + 4, y + 4), &[0.2, 0.6, 1., 1.]);
                        }
                    }
                }
            } else {
                pixels::paint(&mut surface, &mut wet, pen, &brush, points, area);
            }
        }
        Pull | Swirl | Wave => {
            for i in 0..12 {
                surface.fill_rect(Area::new(i * 40, 0, i * 40 + 20, 160), &brush.color);
            }
            let center = points[points.len() / 2];
            pixels::warp(&mut surface, pen, &[center, *points.last().unwrap()], brush.size * 0.5, kit.pad.strength.unwrap_or(kit.studio.strength(pen)), area);
        }
        Round | CutStar | Leaf => {
            studio.set_stencil(pen, w);
            brush.size = 165.;
            engine::draw(&mut surface, &studio, Ink, &brush, points, area);
        }
        _ => engine::draw(&mut surface, &studio, pen, &brush, points, area),
    }
    texture(ui, &surface, area)
}
// A bucket press owns custom gestures, so the host's brush drag never updates
// the stylus pose. Use its current tablet or touch sample on the pad and paper.
// A mouse pass must also clear the preceding pen contact.
pub(in crate::tokapen) fn record_pressure(app: &mut crate::PhotocraftApp, ui: &Ui, enabled: bool) -> f32 {
    let frame = craft::ui::runtime::pointer::frame(ui.ctx());
    app.stylus.use_pressure = enabled;
    app.stylus.set_pressure_curve(&app.session.prefs().tools.pressure_curve);
    app.stylus.record_pointer(frame.time * 1000., frame.sample);
    app.stylus.pressure()
}

pub(in crate::tokapen) fn trial(ui: &Ui, r: Rect, kit: &mut Kit, pen: Pen, pressure: f32) {
    let response = ui.interact(r, ui.make_persistent_id("tokapen-magic-pad"), Sense::click_and_drag());
    let pad = &mut kit.pad;
    if pad.points.is_empty() {
        pad.points = sample(0);
    }
    if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(p) = response.interact_pointer_pos().filter(|p| r.contains(*p))
    {
        let at = (p - r.min) / r.size();
        if ui.input(|i| i.pointer.primary_pressed()) || response.clicked() && pad.points.len() > 1 {
            pad.points.clear();
        }
        if pad.points.len() < 512 && (pad.points.is_empty() || ui.input(|i| i.pointer.delta() != Vec2::ZERO)) {
            pad.points.push(StrokePoint::new(at.x as f64 * 480., at.y as f64 * 160., if pressure.is_finite() { pressure.clamp(0., 1.) } else { 1. }));
            pad.texture = None;
        }
    }
    if pad.texture.is_none() {
        kit.pad.texture = Some(preview(ui, kit, pen, &kit.pad.points));
    }
    let background = if kit.rgb().iter().all(|v| *v > 224) { EDGE } else { WHITE };
    ui.painter().rect(r, 12, background, Stroke::new(1.5, EDGE), StrokeKind::Inside);
    if let Some(tex) = &kit.pad.texture {
        ui.painter().image(tex.id(), r, uv(), WHITE);
    }
}

pub(super) fn show(ui: &Ui, kit: &mut Kit, pressure: f32) -> Option<bool> {
    let bounds = ui.max_rect();
    let s = (bounds.width() / 880.).min(bounds.height() / 640.).min(1.35);
    let at = |x, y| bounds.center() + vec2(x, y) * s;
    let p = ui.painter();
    let mut tab = kit.pad.tab.unwrap_or_else(|| tab_for(kit.magic_pen));
    for (i, label) in TABS.iter().enumerate() {
        let r = Rect::from_center_size(at((i % 6) as f32 * 144. - 360., (i / 6) as f32 * 55. - 281.), vec2(138., 50.) * s);
        let selected = tab == i;
        let clicked = state_hit(ui, r, &format!("magic.tab.{i}"), label, true, Some(selected)).clicked();
        p.rect(
            r,
            9,
            if selected { SELECTED } else { WHITE },
            Stroke::new(if selected { 2.5 * s } else { s }, if selected { INK } else { EDGE }),
            StrokeKind::Inside,
        );
        super::icons::magic_icon(p, r.center() - vec2(51., 0.) * s, s, i);
        p.text(r.center() + vec2(15., 0.) * s, Align2::CENTER_CENTER, *label, FontId::proportional((96. / label.chars().count() as f32).min(19.) * s), INK);
        if clicked && tab != i {
            tab = i;
            let tile = kit.pad.tile.take();
            kit.pad = Pad { tab: Some(i), choice: GROUPS.get(i).map(|g| g[0].0), tile, ..Default::default() };
            ui.ctx().request_repaint();
        }
    }
    if tab == 11 {
        return hint::show(ui, kit, s);
    }
    if tab == 10 {
        return pattern::show(ui, kit, s);
    }
    let group = GROUPS[tab];
    let mut chosen = kit.pad.choice.unwrap_or(kit.magic_pen);
    if kit.pad.cards.is_empty() {
        kit.pad.cards = group.iter().enumerate().map(|(i, item)| preview(ui, kit, item.0, &sample(if tab == 9 { i } else { 0 }))).collect();
    }
    for (i, (pen, name)) in group.into_iter().enumerate() {
        let label = if tab == 9 {
            ["とめる", "まるく", "まっすぐ"][i]
        } else if kit.kana {
            name
        } else {
            super::pen_name(pen, false)
        };
        let c = at((i as f32 - 1.) * 270., -137.);
        let r = Rect::from_center_size(c, vec2(254., 108.) * s);
        let active = chosen == pen && tab != 9;
        let id = if pen == Snap { format!("magic.effect.snap.{i}") } else { format!("magic.effect.{pen:?}").to_ascii_lowercase() };
        if state_hit(ui, r, &id, label, pen != Cover || kit.studio.sheet.is_some(), Some(active)).clicked() {
            if chosen != pen {
                kit.pad.strength = None;
                kit.pad.width = None;
            }
            chosen = pen;
            kit.pad.choice = Some(pen);
            kit.pad.texture = None;
            kit.pad.points = sample(if tab == 9 { i } else { 0 });
            ui.ctx().request_repaint();
        }
        p.rect(
            r,
            (16. * s) as u8,
            if active { SELECTED } else { WHITE },
            Stroke::new(if active { 3. * s } else { s }, if active { INK } else { EDGE }),
            StrokeKind::Inside,
        );
        let image = Rect::from_center_size(c - vec2(0., 15.) * s, vec2(195., 65.) * s);
        if kit.rgb().iter().all(|v| *v > 224) {
            p.rect_filled(image, 6, EDGE);
        }
        p.image(kit.pad.cards[i].id(), image, uv(), WHITE);
        if pen == Cover && kit.studio.sheet.is_none() {
            p.rect_filled(image, 4, egui::Color32::from_white_alpha(190));
            p.text(image.center(), Align2::CENTER_CENTER, "くろいかみで", FontId::proportional(21. * s), INK);
        }
        p.text(c + vec2(0., 32.) * s, Align2::CENTER_CENTER, label, FontId::proportional(22. * s), INK);
    }
    let description = match tab {
        4 => "まんなかの てんを うごかせるよ",
        5 if chosen != Cover => "あたらしい くろいかみで はじめるよ",
        5 => "くろく もどすよ",
        6 => "みずの ところに いろを ぬろう",
        7 => "かたの なかだけに かけるよ",
        8 => "えの コピーを へんけいするよ",
        9 => "かいたら そのまま すこし とめよう",
        _ => "ここに かいて みてね",
    };
    p.text(at(0., -58.), Align2::CENTER_CENTER, description, FontId::proportional(22. * s), INK);
    trial(ui, Rect::from_center_size(at(0., 48.), vec2(516., 172.) * s), kit, chosen, pressure);
    for (i, label) in ["ちいさく", "ふつう", "おおきく"].iter().enumerate() {
        let r = Rect::from_center_size(at(345., -8. + i as f32 * 59.), vec2(132., 53.) * s);
        if button(ui, r, label, WHITE, kit.pad.width.unwrap_or(kit.magic_width(chosen)) == i).clicked() {
            kit.pad.width = Some(i);
            kit.pad.texture = None;
            kit.pad.cards.clear();
            ui.ctx().request_repaint();
        }
    }
    if tab == 8 {
        for (i, (value, label)) in [(0.3, "よわく"), (0.65, "ふつうに"), (1., "つよく")].into_iter().enumerate() {
            let r = Rect::from_center_size(at(-345., -8. + i as f32 * 59.), vec2(132., 53.) * s);
            if button(ui, r, label, WHITE, kit.pad.strength.unwrap_or(kit.studio.strength(chosen)) == value).clicked() {
                kit.pad.strength = Some(value);
                kit.pad.texture = None;
                kit.pad.cards.clear();
                ui.ctx().request_repaint();
            }
            for k in 0..=i {
                p.circle_filled(r.left_center() + vec2(12. + 8. * k as f32, 16.) * s, 2.8 * s, EDGE);
            }
        }
    }
    if tab != 8
        && kit.studio.stencil.is_none()
        && !matches!(kit.magic_pen, Sky | Spectrum | Cover)
        && button(ui, Rect::from_center_size(at(-345., 42.), vec2(133., 69.) * s), "まえの まほう", WHITE, false).clicked()
    {
        kit.pad.choice = Some(kit.magic_pen);
        kit.pad.width = None;
        return Some(true);
    }
    if tab != 8
        && kit.studio.stencil.is_some()
        && button(ui, Rect::from_center_size(at(-345., 40.), vec2(138., 70.) * s), "かたをはずす", WHITE, false).clicked()
    {
        kit.pad.remove = true;
        return Some(true);
    }
    if kit.studio.sheet == Some(chosen) && button(ui, Rect::from_center_size(at(-346., 211.), vec2(147., 76.) * s), "つづける", WHITE, false).clicked() {
        kit.pad.choice = Some(chosen);
        kit.pad.resume = true;
        return Some(true);
    }
    for (accept, label) in [
        (false, "やめる"),
        (
            true,
            match tab {
                5 if chosen != Cover => "あたらしいかみ",
                7 => "かたをつかう",
                8 => "へんけいする",
                _ => "つかう",
            },
        ),
    ] {
        let r = Rect::from_center_size(at(if accept { 130. } else { -130. }, 211.), vec2(228., 76.) * s);
        if super::named_button(ui, r, label, if accept { SELECTED } else { PANEL }, accept, if accept { "magic.apply" } else { "magic.cancel" }).clicked() {
            if accept {
                kit.pad.choice = Some(chosen);
            }
            return Some(accept);
        }
    }
    None
}

impl State {
    pub(in crate::tokapen) fn prepare_trial(&mut self, pen: Pen) {
        self.kit.pad = Pad { choice: Some(pen), tab: Some(tab_for(pen)), ..Default::default() };
    }
    pub(in crate::tokapen) fn special_tab(&mut self, pattern: bool) {
        self.kit.pad = Pad { tab: Some(if pattern { 10 } else { 11 }), ..Default::default() };
        self.kit.magic_open = true;
    }
    pub(in crate::tokapen) fn select_brush(&mut self, app: &mut crate::PhotocraftApp, pen: Pen) -> Result<(), String> {
        if !self.kit.studio.available(pen) {
            return Err("先に黒い紙を選んでね".into());
        }
        // The toolbar never creates or replaces a document. A scratch brush
        // can only resume its own sheet, selected separately in New Paper.
        self.kit.pad = Pad { choice: Some(pen), resume: true, direct: true, ..Default::default() };
        self.finish_magic(app, true)
    }
    pub(in crate::tokapen) fn start_scratch(&mut self, app: &mut crate::PhotocraftApp, pen: Pen) -> Result<(), String> {
        if !matches!(pen, Spectrum | Sky) {
            return Err("紙を選んでください".into());
        }
        self.prepare_trial(pen);
        self.finish_magic(app, true)
    }
    pub(crate) fn finish_magic(&mut self, app: &mut crate::PhotocraftApp, accept: bool) -> Result<(), String> {
        let pad = std::mem::take(&mut self.kit.pad);
        self.kit.magic_open = false;
        if !accept {
            return Ok(());
        }
        if pad.remove {
            self.kit.studio.stencil = None;
            self.kit.studio.cancel_gesture();
            return self.kit.apply(app);
        }
        let chosen = pad.choice.unwrap_or(self.kit.magic_pen);
        let new_scratch = matches!(chosen, Spectrum | Sky) && !pad.resume;
        if !new_scratch && !self.kit.studio.available(chosen) && pad.tab != Some(10) {
            return Err("先に黒い紙を選んでね".into());
        }
        let width = pad.width.unwrap_or(self.kit.magic_width(chosen));
        if pad.tab == Some(10) || new_scratch {
            let pattern = pad.tile.map(|e| e.tile).unwrap_or_else(|| self.kit.studio.pattern.clone());
            let old = (self.kit.shade, self.kit.mixed, self.kit.pressure, self.kit.steady);
            self.new_paper(app)?;
            self.kit.shade = old.0;
            self.kit.mixed = old.1;
            self.kit.pressure = old.2;
            self.kit.steady = old.3;
            let dots = pad.tab == Some(10);
            app.session
                .edit("まほうの かみ", |doc, layer| {
                    let bounds = Area::from_size(doc.size);
                    let (surface, _) = photocraft_engine::channel_cmds::target_surface(doc, *layer, &serde_json::json!({}))?;
                    if dots {
                        pattern.fill(surface, bounds);
                        doc.channels.push(pattern.channel());
                    } else {
                        surface.fill_rect(bounds, &pixels::BLACK);
                        doc.channels.push(photocraft_doc::AlphaChannel::new(marker(chosen), Surface::new(PixelFormat::GRAY8)));
                    }
                    Ok(())
                })
                .map_err(|_| "かみを だせなかったよ")?;
            self.kit.studio.pattern = pattern;
            if !dots {
                self.kit.studio.sheet = Some(chosen);
                self.set_pen_group(crate::tokapen::model::PenGroup::All);
            }
            if dots {
                return self.kit.apply(app);
            }
        }
        let kit = &mut self.kit;
        if matches!(chosen, Round | CutStar | Leaf) {
            if kit.letter.is_some() {
                kit.select(Ink);
            }
            kit.studio.cancel_gesture();
            kit.studio.set_stencil(chosen, width);
            kit.set_magic_width(chosen, width);
            kit.magic_pen = chosen;
            if matches!(kit.pen, Bucket | Eraser | Water | Wash | Dry | Pull | Swirl | Wave | Spectrum | Sky | Cover) {
                kit.select(Ink);
            }
        } else {
            kit.studio.stencil = None;
            kit.studio.direct_warp = pad.direct;
            if let Some(strength) = pad.strength {
                match chosen {
                    Pull => kit.studio.warp_strength[0] = strength,
                    Swirl => kit.studio.warp_strength[1] = strength,
                    Wave => kit.studio.warp_strength[2] = strength,
                    _ => {}
                }
            }
            kit.select(chosen);
            kit.set_width(width);
        }
        kit.apply(app)?;
        self.studio.remember_pen(chosen);
        Ok(())
    }
}

// Reopened scratch sheets remember which deterministic pattern to uncover.
// Non-spot channels are stored in the native file and excluded from the composite.
fn marker(pen: Pen) -> &'static str {
    if pen == Sky { "とかぺん・ほしぞら" } else { "とかぺん・にじ" }
}
impl Kit {
    pub(crate) fn change_paper(&mut self, app: &crate::PhotocraftApp) {
        self.studio.cancel_gesture();
        self.studio.stencil = None;
        self.studio.warp_copy = None;
        if let Some(tile) = app.session.active().and_then(|st| st.doc.channels.iter().find_map(pattern::Tile::from_channel)) {
            self.studio.pattern = tile;
        }
        self.studio.center = Vec2::splat(0.5);
        self.sync_scratch(app);
    }
    // Undo can remove a scratch marker without replacing the document.
    pub(super) fn sync_scratch(&mut self, app: &crate::PhotocraftApp) -> bool {
        self.studio.sheet = app
            .session
            .active()
            .and_then(|st| [Spectrum, Sky].into_iter().find(|pen| st.doc.channels.iter().any(|c| c.name == marker(*pen) && c.spot.is_none())));
        if !self.studio.available(self.pen) {
            self.select(Ink);
            return true;
        }
        false
    }
}

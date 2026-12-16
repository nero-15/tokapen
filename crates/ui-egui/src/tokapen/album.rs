//! A local, adult-curated set of starting images. Child controls never invoke a file picker.
pub(super) mod files;
#[cfg(test)]
mod tests;

use super::{
    Scene, State, photo,
    screen::{self, EDGE, INK},
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, TextureHandle, Ui, pos2, vec2};
use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};
use std::{io, path::PathBuf};

const PAGE: usize = 6;
const FAILED: &str = "しゃしんを ひらけなかったよ";

pub(super) struct Album {
    pub(super) root: PathBuf,
    choice: Option<Choice>,
    ids: Option<Vec<u128>>,
    page: usize,
    previews: Vec<Option<TextureHandle>>,
}

impl Default for Album {
    fn default() -> Self {
        Self { choice: None, root: super::data_dir().map(|p| p.join("album")).unwrap_or_default(), ids: None, page: 0, previews: Vec::new() }
    }
}

// Original postcard for the first visit. Draw the boat, fish or clouds yourself.
pub(super) fn sample() -> Document {
    let size = Size::new(480, 339);
    let mut doc = Document::with_background("うみ", size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let mut pixels = Vec::with_capacity(480 * 339 * 4);
    for y in 0..339_i32 {
        for x in 0..480_i32 {
            let wave = (6. * (x as f32 / 41.).sin()) as i32;
            let color = if y > 280 + wave {
                [255, 226, 167]
            } else if y > 271 + wave {
                [255, 255, 245]
            } else if y > 228 - wave {
                [91, 211, 214]
            } else if y > 185 {
                [44, 170, 207]
            } else if (x - 376).pow(2) + (y - 72).pow(2) < 35 * 35 {
                [255, 191, 70]
            } else if (x - 65).pow(2) + (y - 241).pow(2) < 108 * 108 || (x - 157).pow(2) + (y - 238).pow(2) < 84 * 84 {
                [101, 188, 141]
            } else {
                [192, 235, 255]
            };
            pixels.extend_from_slice(&color);
            pixels.push(255);
        }
    }
    let rect = doc.bounds();
    doc.layers[0].surface_mut().unwrap().write_interleaved(rect, &pixels);
    doc
}

impl Album {
    fn reset(&mut self) {
        self.choice = None;
        self.page = 0;
        self.ids = None;
        self.previews.clear();
    }

    pub(super) fn register(&mut self, doc: &Document) -> io::Result<()> {
        files::register(&self.root, doc)?;
        self.reset();
        Ok(())
    }

    fn load(&mut self, ctx: &egui::Context) -> io::Result<()> {
        if self.ids.is_none() {
            self.ids = Some(files::list(&self.root)?);
        }
        if self.previews.is_empty() {
            let ids = self.ids.as_deref().unwrap_or_default();
            if ids.is_empty() {
                let thumb = photocraft_compose::thumbnail(&sample(), 320);
                let image = egui::ColorImage::from_rgba_unmultiplied([thumb.width as usize, thumb.height as usize], &thumb.pixels);
                self.previews.push(Some(ctx.load_texture("album-sample", image, egui::TextureOptions::LINEAR)));
            } else {
                for &id in ids.iter().skip(self.page * PAGE).take(PAGE) {
                    let texture = files::preview(&self.root, id).ok().map(|image| ctx.load_texture("album-preview", image, egui::TextureOptions::LINEAR));
                    self.previews.push(texture);
                }
            }
        }
        Ok(())
    }

    fn pages(&self) -> usize {
        self.ids.as_ref().map_or(0, Vec::len).div_ceil(PAGE).max(1)
    }

    fn change_page(&mut self, next: usize, ctx: &egui::Context) {
        self.page = next;
        self.previews.clear();
        ctx.request_repaint();
    }

    pub(super) fn manage(&mut self, ui: &mut Ui, pending: &mut Option<u128>) {
        if self.load(ui.ctx()).is_err() {
            ui.label("アルバムを読み込めません。保存先をご確認ください。");
            return;
        }
        let ids = self.ids.as_deref().unwrap_or_default();
        if ids.is_empty() {
            ui.label("未登録です。「この画像におえかき」で仕上がりを確認し、登録できます。");
            return;
        }
        ui.label("解除しても元の写真と作成済みの作品は残ります。");
        for (texture, &id) in self.previews.iter().zip(ids.iter().skip(self.page * PAGE)) {
            let mut remove = false;
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(texture) = texture {
                        ui.image((texture.id(), vec2(106., 75.)));
                    } else {
                        ui.label("表示できません");
                    }
                    if *pending == Some(id) {
                        if ui.button("やめる").clicked() {
                            *pending = None;
                        }
                        remove = ui.button("登録を解除する").clicked();
                    } else if ui.button("解除…").clicked() {
                        *pending = Some(id);
                    }
                })
            });
            if remove {
                if files::remove(&self.root, id).is_ok() {
                    self.reset();
                    *pending = None;
                    ui.ctx().request_repaint();
                } else {
                    ui.label("解除できませんでした。");
                }
                return;
            }
        }
        if self.pages() > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.page > 0, egui::Button::new("前へ")).clicked() {
                    self.change_page(self.page - 1, ui.ctx());
                }
                ui.label(format!("{} / {}", self.page + 1, self.pages()));
                if ui.add_enabled(self.page + 1 < self.pages(), egui::Button::new("次へ")).clicked() {
                    self.change_page(self.page + 1, ui.ctx());
                }
            });
        }
    }
}

struct Choice {
    id: Option<u128>,
    source: Document,
    mode: photo::Mode,
    preview: TextureHandle,
}

impl Choice {
    fn new(ctx: &egui::Context, id: Option<u128>, source: Document) -> Self {
        let preview = Self::texture(ctx, &source);
        Self { id, source, mode: photo::Mode::Photo, preview }
    }
    fn texture(ctx: &egui::Context, doc: &Document) -> TextureHandle {
        let t = photocraft_compose::thumbnail(doc, 900);
        ctx.load_texture(
            "album-choice",
            egui::ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.pixels),
            egui::TextureOptions::LINEAR,
        )
    }
    fn show(&mut self, ui: &Ui, s: f32) -> Result<bool, String> {
        let area = ui.max_rect();
        for (i, (name, mode)) in [("しゃしん", photo::Mode::Photo), ("ぬりえ", photo::Mode::Coloring)].into_iter().enumerate() {
            let tile = Rect::from_center_size(area.center_top() + vec2((i as f32 - 0.5) * 196., 46.) * s, vec2(172., 62.) * s);
            if screen::button(ui, tile, name, Color32::WHITE, self.mode == mode).clicked() && self.mode != mode {
                self.preview = if mode == photo::Mode::Photo {
                    Self::texture(ui.ctx(), &self.source)
                } else {
                    Self::texture(ui.ctx(), &photo::make_copy(&self.source, Size::new(1240, 877), mode).ok_or(FAILED)?)
                };
                self.mode = mode;
            }
        }
        let available = area.shrink2(vec2(16., 98.) * s);
        let size = self.preview.size_vec2();
        let paper = Rect::from_center_size(available.center(), size * (available.width() / size.x).min(available.height() / size.y));
        ui.painter().image(self.preview.id(), paper, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
        let confirm = Rect::from_center_size(area.center_bottom() - vec2(0., 48.) * s, vec2(300., 68.) * s);
        Ok(screen::button(ui, confirm, "このうえにかく", screen::SUN, false).clicked())
    }
}

impl State {
    fn choose_photo(&mut self, app: &mut PhotocraftApp, id: Option<u128>) -> Result<(), String> {
        let mode = self.album.choice.as_ref().map_or(photo::Mode::Photo, |choice| choice.mode);
        let doc = if let Some(id) = id {
            files::open(&self.album.root, id).map_err(|_| FAILED)?
        } else {
            photo::make_copy(&sample(), Size::new(3508, 2480), photo::Mode::Photo).ok_or(FAILED)?
        };
        let doc = if mode == photo::Mode::Coloring { photo::make_copy(&doc, doc.size, mode).ok_or(FAILED)? } else { doc };
        self.store.flush(app)?;
        self.adopt_photo(app, doc, None)?;
        self.album.reset();
        Ok(())
    }

    pub(super) fn show_album(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let area = ui.max_rect();
        let s = (area.width() / 900.).min(area.height() / 620.).min(1.3);
        let center = area.center_top() + vec2(0., 46. * s);
        let back = Rect::from_center_size(pos2(area.left() + 88. * s, center.y), vec2(140., 62.) * s);
        if screen::button(ui, back, "← もどる", Color32::WHITE, false).clicked() {
            self.error = None;
            if self.album.choice.take().is_none() {
                self.album.reset();
                self.scene = Scene::Home;
            }
            ui.ctx().request_repaint();
            return Ok(());
        }
        if let Some(choice) = &mut self.album.choice {
            if choice.show(ui, s)? {
                let id = choice.id;
                self.choose_photo(app, id)?;
                ui.ctx().request_repaint();
            }
            return Ok(());
        }
        ui.painter().text(center, Align2::CENTER_CENTER, "しゃしん", FontId::proportional(32. * s), INK);
        if self.album.load(ui.ctx()).is_err() {
            ui.painter().text(area.center(), Align2::CENTER_CENTER, FAILED, FontId::proportional(22. * s), INK);
            return Ok(());
        }
        let ids = self.album.ids.as_deref().unwrap_or_default();
        let grid = area.shrink2(vec2(32., 93.) * s);
        let cell = grid.size() / vec2(3., 2.);
        let mut selected = None;
        for (index, texture) in self.album.previews.iter().enumerate() {
            let id = ids.get(self.album.page * PAGE + index).copied();
            let point = if id.is_none() { grid.center() } else { grid.min + cell * vec2((index % 3) as f32 + 0.5, (index / 3) as f32 + 0.5) };
            let available = if id.is_none() { grid.size() * 0.85 } else { cell * 0.90 };
            let width = available.x.min(available.y * 3508. / 2480.);
            let rect = Rect::from_center_size(point, vec2(width, width * 2480. / 3508.));
            let response = ui.interact(rect, ui.make_persistent_id(("album", id)), Sense::click());
            let label = if id.is_some() { format!("しゃしん {}", self.album.page * PAGE + index + 1) } else { "みほん うみ".to_owned() };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, texture.is_some(), &label));
            let edge = if response.hovered() { INK } else { EDGE };
            ui.painter().rect(rect.expand(4. * s), 6., Color32::WHITE, egui::Stroke::new(2. * s, edge), egui::StrokeKind::Outside);
            if let Some(texture) = texture {
                ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
                if response.clicked() {
                    selected = Some(id);
                }
            } else {
                ui.painter().text(point, Align2::CENTER_CENTER, "ひらけないよ", FontId::proportional(18. * s), INK);
            }
        }
        let footer = area.center_bottom() - vec2(0., 46. * s);
        if self.album.pages() == 1 {
            let hint = if ids.is_empty() { "みほんの うみに かいてみよう" } else { "かきたい しゃしんを おしてね" };
            ui.painter().text(footer, Align2::CENTER_CENTER, hint, FontId::proportional(21. * s), INK);
        } else {
            let page = self.album.page;
            ui.painter().text(footer, Align2::CENTER_CENTER, format!("{} / {}", page + 1, self.album.pages()), FontId::proportional(21. * s), INK);
            for (x, text, next) in [(-116., "←", page.checked_sub(1)), (116., "→", (page + 1 < self.album.pages()).then_some(page + 1))] {
                let rect = Rect::from_center_size(footer + vec2(x * s, 0.), vec2(94., 64.) * s);
                if let Some(next) = next
                    && screen::button(ui, rect, text, Color32::WHITE, false).clicked()
                {
                    self.album.change_page(next, ui.ctx());
                }
            }
        }
        if let Some(id) = selected {
            let doc = if let Some(id) = id { files::open(&self.album.root, id).map_err(|_| FAILED)? } else { sample() };
            self.album.choice = Some(Choice::new(ui.ctx(), id, doc));
            ui.ctx().request_repaint();
        }
        Ok(())
    }
}

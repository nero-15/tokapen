//! Local images and built-in backgrounds. Only confirmed images enter the album.
mod choice;
pub(super) mod files;
#[cfg(test)]
mod tests;
mod view;

use super::{Scene, State, adult::import::Source, backgrounds, collage::Collage, photo, studio};
use crate::PhotocraftApp;
use choice::{Choice, Subject, Use};
use egui::{Context, TextureHandle, Ui, vec2};
use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};
use std::{io, path::PathBuf};

const PAGE: usize = 6;
const FAILED: &str = "画像を開けませんでした。別の絵を選んでください。";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Photos,
    Backgrounds,
}

pub(super) struct Album {
    pub(super) root: PathBuf,
    choice: Option<Choice>,
    tab: Tab,
    last_background: usize,
    topic: backgrounds::Topic,
    reveal_selection: bool,
    from_drawing: bool,
    import_from_home: bool,
    ids: Option<Vec<u128>>,
    page: usize,
    previews: Vec<Option<TextureHandle>>,
}

impl Default for Album {
    fn default() -> Self {
        Self {
            choice: None,
            tab: Tab::Photos,
            last_background: 0,
            topic: backgrounds::Topic::All,
            reveal_selection: false,
            from_drawing: false,
            import_from_home: false,
            root: super::data_dir().map(|p| p.join("album")).unwrap_or_default(),
            ids: None,
            page: 0,
            previews: Vec::new(),
        }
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
    pub(super) fn browse(&mut self, show_backgrounds: bool) {
        self.reset();
        self.from_drawing = false;
        self.import_from_home = false;
        if show_backgrounds {
            self.topic = backgrounds::Topic::All;
            self.reveal_selection = true;
            self.tab = Tab::Backgrounds;
        }
    }

    pub(super) fn reveal(&mut self, index: usize) {
        if let Some(&topic) = backgrounds::TOPICS.get(index) {
            self.topic = topic;
            self.reveal_selection = true;
        }
    }

    pub(super) fn choose_background(&mut self, ctx: &Context, index: usize) -> Result<(), String> {
        let name = *backgrounds::NAMES.get(index).ok_or(FAILED)?;
        let choice = Choice::new(ctx, self, Subject::Background(index), name.into())?;
        if self.topic != backgrounds::Topic::All && self.topic != backgrounds::TOPICS[index] {
            self.reveal(index);
        }
        self.last_background = index;
        self.tab = Tab::Backgrounds;
        self.choice = Some(choice);
        ctx.request_repaint();
        Ok(())
    }

    pub(super) fn return_scene(&self) -> Scene {
        if self.import_from_home { Scene::Home } else { Scene::Album }
    }

    pub(super) fn reset(&mut self) {
        self.tab = Tab::Photos;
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
            for &id in ids.iter().skip(self.page * PAGE).take(PAGE) {
                let texture = files::preview(&self.root, id).ok().map(|image| ctx.load_texture("album-preview", image, egui::TextureOptions::LINEAR));
                self.previews.push(texture);
            }
        }
        Ok(())
    }

    fn pages(&self) -> usize {
        self.ids.as_ref().map_or(0, Vec::len).div_ceil(PAGE).max(1)
    }

    fn change_page(&mut self, next: usize, ctx: &egui::Context) {
        self.page = next;
        self.choice = None;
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
            ui.label("未登録です。「フォルダから追加」で写真を選んでください。");
            return;
        }
        ui.label("解除しても元の写真と作成済みの作品は残ります。");
        for (texture, &id) in self.previews.iter().zip(ids.iter().skip(self.page * PAGE)) {
            let mut remove = false;
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(texture) = texture {
                        let size = texture.size_vec2();
                        ui.image((texture.id(), size * (106. / size.x).min(75. / size.y)));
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

impl State {
    pub(super) fn request_import(&mut self, app: &mut PhotocraftApp, ctx: &Context, source: Source) -> Result<(), String> {
        self.store.flush(app)?;
        self.persist_colors(app);
        let home = !matches!(self.scene, Scene::Album);
        if home {
            self.album.browse(false);
        }
        self.album.import_from_home = home;
        self.adult_menu = Default::default();
        self.adult_menu.open_import(app, source, true);
        self.scene = Scene::Adult;
        app.child_canvas = false;
        self.keys.clear();
        self.error = None;
        ctx.request_repaint();
        Ok(())
    }

    pub(super) fn browse_photos(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.store.flush(app)?;
        self.persist_colors(app);
        self.studio.page = studio::Page::Draw;
        self.album.browse(false);
        self.album.from_drawing = true;
        self.scene = Scene::Album;
        self.keys.clear();
        self.error = None;
        Ok(())
    }

    pub(super) fn leave_album(&mut self) {
        self.scene = if self.album.from_drawing { Scene::Drawing } else { Scene::Home };
        self.album.browse(false);
        self.error = None;
        self.keys.clear();
    }

    pub(super) fn start_reference(&mut self, app: &mut PhotocraftApp, ctx: &Context, source: Document) -> Result<(), String> {
        self.new_paper(app)?;
        self.open_collage_photo(ctx, source, None, true);
        Ok(())
    }

    fn open_collage_photo(&mut self, ctx: &Context, source: Document, id: Option<u128>, reference: bool) {
        self.collage = Collage::photo(ctx, source, id, reference);
        self.studio.page = studio::Page::Collage;
        self.scene = Scene::Drawing;
        self.keys.clear();
        self.error = None;
    }

    fn confirm_choice(&mut self, app: &mut PhotocraftApp, ctx: &Context) -> Result<(), String> {
        let choice = self.album.choice.as_ref().ok_or(FAILED)?;
        let id = choice.subject.photo();
        let plan = choice.plan;
        // Load the approved copy again in case its registration was withdrawn.
        let mut doc = plan.render(choice.subject.open(&self.album)?, Size::new(3508, 2480))?;
        if let Subject::Background(_) = choice.subject {
            doc.name = if plan.use_as == Use::Coloring { format!("{}・ぬりえ", choice.name) } else { choice.name.clone() };
        }
        match plan.use_as {
            Use::Paper | Use::Coloring => {
                self.store.flush(app)?;
                self.persist_colors(app);
                self.adopt_photo(app, doc, None)?;
            }
            Use::Sticker | Use::Reference => {
                if !self.album.from_drawing {
                    self.new_paper(app)?;
                } else {
                    self.resume(app)?;
                }
                self.open_collage_photo(ctx, doc, id, plan.use_as == Use::Reference);
            }
        }
        self.album.browse(false);
        ctx.request_repaint();
        Ok(())
    }
}

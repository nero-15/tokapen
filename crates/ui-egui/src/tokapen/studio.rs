//! Small, reversible tools that share a single entry on the drawing screen.
mod palette;
pub(super) mod sheets;
#[cfg(test)]
mod tests;
use super::{Scene, State, gallery, screen};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Key, Pos2, Rect, Ui, vec2};
use photocraft_doc::DocId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, PartialEq, Copy, Clone)]
pub(super) enum Page {
    #[default]
    Draw,
    Menu,
    Collage,
    Book,
    Copy,
    Zoom,
    Picker,
    Paper,
    Settings,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub left: bool,
    pub still: bool,
    pub pressure: bool,
    pub steady: bool,
}
impl Settings {
    fn path() -> Option<PathBuf> {
        super::data_dir().map(|d| d.join("tokapenData").join("drawing.json"))
    }
    fn load() -> Self {
        Self::path().and_then(|p| photocraft_format::read_file_limited(&p, 1024).ok()).and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default()
    }
    pub(super) fn save(&self) -> Result<(), String> {
        let error = "せっていを ほぞんできなかったよ";
        let p = Self::path().ok_or(error)?;
        let dir = p.parent().ok_or(error)?;
        std::fs::create_dir_all(dir).map_err(|_| error)?;
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(error.into());
        }
        photocraft_format::atomic_write_no_follow(&p, &serde_json::to_vec(self).map_err(|_| error)?).map_err(|_| error.into())
    }
}
#[derive(Default)]
pub(super) struct Studio {
    pub page: Page,
    pub settings: Settings,
    pub focus: Option<(usize, usize)>,
    pub key: Option<Key>,
    pub cancel: bool,
    pub unsaved: bool,
    pub(super) doc: Option<DocId>,
    zoom: Option<(f32, egui::Vec2)>,
    pending: egui::Vec2,
    preview: Option<egui::TextureHandle>,
    copy: Option<PathBuf>,
    recent: Vec<[u8; 3]>,
    pixels: Vec<[u8; 4]>,
    paper_choice: usize,
    pub grid: bool,
    editing: Settings,
}
impl Studio {
    pub(super) fn load() -> Self {
        Self { settings: Settings::load(), ..Default::default() }
    }
    fn reset(&mut self) {
        self.page = Page::Draw;
        self.preview = None;
        self.copy = None;
        self.pixels = vec![];
        self.key = None;
    }
}

fn action(ui: &Ui, r: Rect, label: &str, on: bool) -> bool {
    screen::button(ui, r, label, if on { screen::SELECTED } else { Color32::WHITE }, on).clicked()
}
fn top(ui: &Ui, title: &str) -> bool {
    let area = ui.max_rect();
    ui.painter().text(area.center_top() + vec2(36., 34.), Align2::CENTER_CENTER, title, FontId::proportional(21.), screen::INK);
    action(ui, Rect::from_min_size(area.min + vec2(8., 9.), vec2(98., 48.)), "もどる", false)
}
fn preview(ui: &Ui, texture: &egui::TextureHandle, area: Rect) -> Rect {
    let size = texture.size_vec2();
    let r = Rect::from_center_size(area.center(), size * (area.width() / size.x).min(area.height() / size.y));
    ui.painter().rect_filled(r, 2., Color32::WHITE);
    ui.painter().image(texture.id(), r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
    r
}
fn texture(ctx: &egui::Context, doc: &photocraft_doc::Document) -> egui::TextureHandle {
    let img = photocraft_compose::thumbnail(doc, 900);
    ctx.load_texture("studio", egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels), Default::default())
}
impl State {
    pub(super) fn prepare_studio(&mut self, app: &PhotocraftApp) {
        let doc = app.session.active().map(|st| st.doc.id);
        if self.studio.doc != doc {
            self.studio.reset();
            self.studio.doc = doc;
            self.kit.change_paper(app);
            self.studio.zoom = None;
            self.studio.grid = false;
            self.load_colors(app);
        }
        self.kit.pressure = self.studio.settings.pressure;
        self.kit.steady = self.studio.settings.steady;
    }
    pub(super) fn cancel_child(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        self.kit.studio.cancel_gesture();
        self.keys.clear();
        if self.exporter.is_open() {
            self.exporter.back();
        } else if self.printer.is_open() {
            self.printer.back();
        } else if self.replay.active() {
            self.replay.stop();
        } else if self.studio.page != Page::Draw {
            if !self.book.busy() && (self.studio.page != Page::Book || self.book.cancel()) {
                self.collage = Default::default();
                self.book = Default::default();
                self.studio.reset();
            }
        } else if self.kit.magic_open {
            self.kit.magic_open = false;
            self.finish_magic(app, false)?;
        } else if self.kit.mixing() {
            self.kit.mix(super::mix::Command::Cancel);
        } else {
            match self.scene {
                Scene::Erase => self.scene = Scene::Drawing,
                Scene::Gate(_) => self.scene = Scene::Gallery,
                Scene::Gallery if self.gallery_mode != gallery::Mode::Browse => self.gallery_mode = gallery::Mode::Browse,
                Scene::Album => {
                    self.album = Default::default();
                    self.go_home(app)?;
                }
                Scene::Gallery => self.go_home(app)?,
                _ => {
                    self.studio.focus = None;
                    self.studio.zoom = None;
                    self.kit.focused = false;
                }
            }
        }
        ctx.request_repaint();
        Ok(())
    }
    pub(super) fn open_copy(&mut self, path: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        let doc = self.store.snapshot(&path)?;
        self.studio.preview = Some(texture(ctx, &doc));
        self.studio.copy = Some(path);
        self.studio.page = Page::Copy;
        Ok(())
    }
    pub(super) fn show_studio(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let area = ui.max_rect();
        let button = |i: usize, total: usize, name: &str, on: bool| {
            let w = (area.width() / total as f32).min(218.);
            let c = area.center_bottom() + vec2(w * (i as f32 - (total - 1) as f32 / 2.), -40.);
            action(ui, Rect::from_center_size(c, vec2(w - 10., 54.)), name, on)
        };
        match self.studio.page {
            Page::Draw => (),
            Page::Book => {
                if self.show_book(app, ui)? {
                    self.book = Default::default();
                    self.studio.reset();
                }
            }
            Page::Collage => {
                if self.show_collage(app, ui)? {
                    self.collage = Default::default();
                    self.studio.reset();
                }
            }
            Page::Picker => self.pick_color(app, ui)?,
            Page::Paper => self.paper_choices(app, ui)?,
            Page::Copy => {
                if top(ui, "もとの えを のこすよ") {
                    self.studio.reset();
                    return Ok(());
                }
                if let Some(tex) = &self.studio.preview {
                    for (i, name) in ["もとのえ", "あたらしい え"].into_iter().enumerate() {
                        let c = area.center() + vec2((i as f32 - 0.5) * area.width() * 0.48, 0.);
                        let box_size = vec2(area.width() * 0.44, (area.height() - 260.).clamp(40., area.width().max(40.)));
                        let rect = preview(ui, tex, Rect::from_center_size(c, box_size));
                        ui.painter().text(rect.center_top() - vec2(0., 21.), Align2::CENTER_CENTER, name, FontId::proportional(18.), screen::INK);
                    }
                }
                if button(0, 1, "コピーして かく", true) {
                    let path = self.studio.copy.as_ref().ok_or("もういちど えらんでね")?;
                    self.store.duplicate(app, path)?;
                    self.replay = Default::default();
                    self.fill = None;
                    self.studio.reset();
                    self.resume(app)?;
                }
            }
            Page::Zoom => {
                if top(ui, "みたい ところを おそう") {
                    self.studio.reset();
                    return Ok(());
                }
                if let Some(tex) = &self.studio.preview {
                    let r = preview(ui, tex, area.shrink2(vec2(14., 86.)));
                    let hit = ui.interact(r, ui.scope_id().with("zoom-location"), egui::Sense::click_and_drag());
                    if let Some(pos) = hit.interact_pointer_pos() {
                        self.studio.pending = ((pos - r.min) / r.size()).clamp(egui::Vec2::ZERO, vec2(1., 1.));
                    }
                    for (scale, color) in [(2., screen::INK), (4., screen::SUN)] {
                        let size = r.size() / scale;
                        let center = r.shrink2(size * 0.5).clamp(r.min + self.studio.pending * r.size());
                        ui.painter().rect_stroke(Rect::from_center_size(center, size), 4., (3., color), egui::StrokeKind::Inside);
                    }
                }
                for (i, name) in ["ぜんたい", "2ばい", "4ばい"].into_iter().enumerate() {
                    if button(i, 3, name, false) {
                        self.studio.zoom = if i == 0 { None } else { Some((i as f32 * 2., self.studio.pending)) };
                        self.studio.reset();
                    }
                }
            }
            Page::Settings => {
                if top(ui, "つかいかた") {
                    self.studio.reset();
                    return Ok(());
                }
                let prefs = &mut self.studio.editing;
                for (i, (value, label)) in [
                    (&mut prefs.left, "いろを ひだりに"),
                    (&mut prefs.still, "うごきを へらす"),
                    (&mut prefs.pressure, "ペンの つよさ"),
                    (&mut prefs.steady, "てぶれを へらす"),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = Rect::from_center_size(area.center() + vec2(0., (i as f32 - 1.5) * 70.), vec2(area.width().min(380.) - 20., 58.));
                    if action(ui, r, &format!("{}　{}", label, if *value { "オン" } else { "オフ" }), *value) {
                        *value = !*value;
                    }
                }
                if button(0, 1, "きめる", true) {
                    self.studio.editing.save()?;
                    self.studio.settings = self.studio.editing.clone();
                    self.prepare_studio(app);
                    self.kit.apply(app)?;
                    self.studio.reset();
                }
            }
            Page::Menu => {
                if top(ui, "もっと あそぶ") {
                    self.studio.reset();
                    return Ok(());
                }
                let names = [
                    "むしめがね",
                    "しゃしん・シール",
                    "えほん・かざる",
                    "せんを かく",
                    "いろを ぬる",
                    "かみを かえる",
                    "いろをひろう",
                    "もういちまい",
                    "せってい",
                    "ぜんたい",
                ];
                let w = (area.width() * 0.46).min(300.);
                let h = ((area.height() - 100.) / 5.).min(84.);
                for (i, name) in names.into_iter().enumerate() {
                    let rect = Rect::from_center_size(area.center() + vec2((i % 2) as f32 * w - w / 2., ((i / 2) as f32 - 2.) * h + 24.), vec2(w - 9., h - 9.));
                    let ink = self.color_layer(app);
                    if !action(ui, rect, name, matches!((i, ink), (3, false) | (4, true))) {
                        continue;
                    }
                    match i {
                        0 => self.open_zoom(app, ui.ctx())?,
                        1 => {
                            self.collage = Default::default();
                            self.studio.page = Page::Collage;
                        }
                        2 => {
                            self.store.flush(app)?;
                            self.store.refresh()?;
                            self.book = Default::default();
                            self.studio.page = Page::Book;
                        }
                        3 | 4 => {
                            self.switch_layer(app, i == 4)?;
                            self.studio.reset();
                        }
                        5 => {
                            self.studio.page = Page::Paper;
                            self.studio.paper_choice = 0;
                        }
                        6 => self.open_picker(app, ui.ctx())?,
                        7 => {
                            self.store.flush(app)?;
                            let path = app
                                .session
                                .active()
                                .and_then(|st| st.path.as_deref())
                                .and_then(|name| std::path::Path::new(name).parent())
                                .ok_or("えを かいてから おしてね")?;
                            self.open_copy(path.to_owned(), ui.ctx())?;
                        }
                        8 => {
                            self.studio.editing = self.studio.settings.clone();
                            self.studio.page = Page::Settings;
                        }
                        _ => {
                            self.studio.zoom = None;
                            self.studio.reset();
                        }
                    }
                    break;
                }
            }
        }
        Ok(())
    }
    fn open_zoom(&mut self, app: &PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        self.studio.preview = Some(texture(ctx, &app.session.active().ok_or("かみを えらんでね")?.doc));
        self.studio.pending = self.studio.zoom.map_or(vec2(0.5, 0.5), |z| z.1);
        self.studio.page = Page::Zoom;
        Ok(())
    }
    pub(super) fn zoom_controls(&mut self, app: &mut PhotocraftApp, ui: &Ui, pane: &mut Rect, s: f32) -> bool {
        let color = self.color_layer(app);
        if self.studio.zoom.is_none() && !color && !self.studio.grid {
            return false;
        }
        let top = pane.top();
        let height = (46. * s).max(32.);
        pane.set_top(top + height);
        let mut x = pane.left() + 2.;
        let mut chip = |label: &str, width: f32| {
            let r = Rect::from_min_size(egui::pos2(x, top), vec2(width, height - 2.));
            x += width + 4.;
            action(ui, r, label, false)
        };
        if color && chip("いろ → せん", 102.) {
            if let Err(e) = self.switch_layer(app, false) {
                self.error = Some(e);
            }
            return true;
        }
        if let Some((n, c)) = self.studio.zoom {
            if chip("ぜんたい", 86.) {
                self.studio.zoom = None;
                return true;
            }
            if chip(&format!("×{}　{}% {}%", n, (c.x * 100.) as i32, (c.y * 100.) as i32), 128.) {
                if let Err(e) = self.open_zoom(app, ui.ctx()) {
                    self.error = Some(e);
                }
                return true;
            }
        }
        if self.studio.grid && chip("ますめを けす", 104.) {
            self.studio.grid = false;
            return true;
        }
        false
    }
    pub(super) fn paper_transform(&self, pane: Rect, s: f32, w: f32, h: f32) -> (Rect, [f32; 2], f32) {
        let (factor, anchor) = if self.studio.page == Page::Draw { self.studio.zoom } else { None }.unwrap_or((1., vec2(0.5, 0.5)));
        let zoom = super::model::fit(pane.width() - 16. * s, pane.height() - 16. * s, w, h) * factor;
        let half = (pane.size() / zoom * 0.5).min(vec2(w, h) * 0.5);
        let c = (vec2(w, h) * anchor).clamp(half, vec2(w, h) - half);
        (Rect::from_min_size(pane.center() - c * zoom, vec2(w, h) * zoom), [c.x, c.y], zoom)
    }
}

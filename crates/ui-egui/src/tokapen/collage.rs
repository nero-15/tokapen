//! Temporary work surfaces for photo placement, tracing and silent play.
//! The editor owns its document throughout. A pending placement only holds a snapshot.
mod arrange;
mod guides;
mod pieces;
mod play;
#[cfg(test)]
mod tests;

use super::{
    State,
    album::{self, files},
    screen::{EDGE, INK, SUN, button},
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, Context, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2, pos2, vec2};
use photocraft_doc::{DocId, Document};
use std::path::PathBuf;

const FAIL: &str = "もういちど ためしてね";
const WHITE: Color32 = Color32::WHITE;
fn dims(d: &Document) -> Vec2 {
    vec2(d.size.width as f32, d.size.height as f32)
}
fn fit(area: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(area.center(), size * (area.width() / size.x).min(area.height() / size.y))
}
fn image(ui: &Ui, texture: &TextureHandle, r: Rect) {
    ui.painter().image(texture.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);
}
fn texture(ctx: &Context, doc: &Document, limit: u32) -> TextureHandle {
    let t = photocraft_compose::thumbnail(doc, limit);
    ctx.load_texture("tokapen-piece", egui::ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.pixels), egui::TextureOptions::LINEAR)
}
fn book(with_photo: bool) -> PathBuf {
    super::data_dir().map(|root| root.join(if with_photo { "photo-stickers" } else { "stickers" })).unwrap_or_default()
}

#[derive(Default)]
pub(super) struct Collage {
    page: Page,
    owner: Option<DocId>,
    saved_path: Option<String>,
    right: bool,
    message: Option<String>,
}

#[derive(Default)]
enum Page {
    #[default]
    Menu,
    Pick(Picker),
    Cut(arrange::Cutting),
    Place(Box<arrange::Placement>),
    Guide(guides::Guide),
    Sea(play::Sea),
    Route(play::Route),
}

struct Layout {
    s: f32,
    pane: Rect,
    side: Rect,
    top: Rect,
}

impl Layout {
    fn new(rect: Rect, right: bool) -> Self {
        let s = (rect.width() / 870.).min(rect.height() / 640.).min(1.35);
        let mut side = rect.shrink(8. * s);
        let mut pane = side;
        if right {
            side.set_left(side.right() - 177. * s);
            pane.set_right(side.left() - 10. * s);
        } else {
            side.set_right(side.left() + 177. * s);
            pane.set_left(side.right() + 10. * s);
        }
        let top = Rect::from_min_size(pane.min, vec2(pane.width(), 54. * s));
        pane.set_top(top.bottom() + 6. * s);
        Self { s, pane, side, top }
    }
    fn btn(&self, ui: &Ui, row: usize, label: &str, selected: bool) -> bool {
        self.half(ui, row, 0, 1, label, selected)
    }
    fn half(&self, ui: &Ui, row: usize, col: usize, count: usize, label: &str, selected: bool) -> bool {
        let size = vec2(self.side.width() / count as f32, self.side.height() / 12.);
        let r = Rect::from_min_size(self.side.min + size * vec2(col as f32, row as f32), size).shrink(2. * self.s);
        button(ui, r, label, if selected { SUN } else { WHITE }, selected).clicked()
    }
    fn title(&self, ui: &Ui, text: &str) {
        let font = (self.top.width() / (text.chars().count() as f32 + 1.)).min(24. * self.s);
        ui.painter().text(self.top.center(), Align2::CENTER_CENTER, text, FontId::proportional(font), INK);
    }
}

#[derive(Clone)]
enum Item {
    Sample,
    Photo(u128),
    Sticker(u128, bool),
    Drawing(PathBuf),
    Fish,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Place,
    Book,
    Reference,
    Route,
    Swim,
}

struct Picker {
    purpose: Purpose,
    items: Vec<Item>,
    page: usize,
    thumbs: Vec<Option<TextureHandle>>,
    remove: Option<usize>,
    sea: Option<play::Sea>,
}

impl Item {
    // Never keep showing a cached preview once its source has been removed.
    // Check only visible items, without loading, decoding or following links.
    fn available(&self, state: &State) -> bool {
        let file = match self {
            Self::Photo(id) => {
                let root = &state.album.root;
                if !root.is_absolute() || !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    return false;
                }
                root.join(id.to_string()).join("photo.png")
            }
            Self::Drawing(dir) => dir.join("art.pcraft"),
            _ => return true,
        };
        file.parent().is_some_and(|dir| dir.symlink_metadata().is_ok_and(|m| m.is_dir())) && file.symlink_metadata().is_ok_and(|m| m.is_file())
    }
    fn load(&self, state: &State) -> Result<Document, String> {
        Ok(match self {
            Self::Sample => album::sample(),
            Self::Photo(id) => files::open(&state.album.root, *id).map_err(|_| FAIL)?,
            Self::Sticker(id, photo) => files::open(&book(*photo), *id).map_err(|_| FAIL)?,
            Self::Drawing(dir) => state.store.snapshot(dir)?,
            Self::Fish => play::fish()?,
        })
    }
    fn preview(&self, state: &State, ctx: &Context) -> Option<TextureHandle> {
        let image = match self {
            Self::Photo(id) => files::preview(&state.album.root, *id).ok()?,
            Self::Sticker(id, photo) => files::preview(&book(*photo), *id).ok()?,
            _ => return Some(texture(ctx, &self.load(state).ok()?, 280)),
        };
        Some(ctx.load_texture("collage-tile", image, egui::TextureOptions::LINEAR))
    }
}

impl Picker {
    fn new(state: &mut State, purpose: Purpose) -> Result<Self, String> {
        let mut items = Vec::new();
        if matches!(purpose, Purpose::Place | Purpose::Reference) {
            items.extend(files::list(&state.album.root).map_err(|_| FAIL)?.into_iter().map(Item::Photo));
            if items.is_empty() {
                items.push(Item::Sample);
            }
            if purpose == Purpose::Reference {
                state.store.refresh()?;
                items.extend(state.store.entries.iter().map(|entry| Item::Drawing(entry.dir.clone())));
            }
        } else {
            if purpose != Purpose::Book {
                items.push(Item::Fish);
            }
            for photo in [false, true] {
                if photo && purpose == Purpose::Swim {
                    continue;
                }
                items.extend(files::list(&book(photo)).map_err(|_| FAIL)?.into_iter().map(|id| Item::Sticker(id, photo)));
            }
        }
        Ok(Self { purpose, items, page: 0, thumbs: Vec::new(), remove: None, sea: None })
    }

    fn show(&mut self, state: &State, ui: &Ui, l: &Layout) -> Result<Option<Page>, String> {
        let ctx = ui.ctx();
        if self.items.is_empty() {
            l.title(ui, "「かこんで」で シールを つくろう");
            return Ok(None);
        }
        let offset = self.page * 6;
        if self.thumbs.is_empty() {
            self.thumbs = self.items.iter().skip(offset).take(6).map(|item| item.preview(state, ctx)).collect();
        }
        for (item, thumb) in self.items.iter().skip(offset).zip(&mut self.thumbs) {
            if thumb.is_some() && !item.available(state) {
                *thumb = None;
            }
        }
        l.title(
            ui,
            match self.purpose {
                Purpose::Place => "しゃしんを えらぼう",
                Purpose::Reference => "おてほんを えらぼう",
                Purpose::Book => "マイシール",
                Purpose::Route => "うごかす シールを えらぼう",
                Purpose::Swim => "およがせる さかなを えらぼう",
            },
        );
        if self.page > 0 && l.btn(ui, 7, "← まえ", false) {
            self.page -= 1;
            self.thumbs.clear();
            self.remove = None;
            return Ok(None);
        }
        if offset + 6 < self.items.len() && l.btn(ui, 8, "つぎ →", false) {
            self.page += 1;
            self.thumbs.clear();
            self.remove = None;
            return Ok(None);
        }
        if self.purpose == Purpose::Book {
            if l.btn(ui, 2, "はる", self.remove.is_none()) {
                self.remove = None;
            }
            if l.btn(ui, 3, "はずす", self.remove.is_some()) {
                self.remove = Some(usize::MAX);
            }
            if let Some(i) = self.remove.filter(|&i| i < self.items.len()) {
                if l.btn(ui, 5, "やめる", false) {
                    self.remove = None;
                }
                if l.btn(ui, 6, "これを けす", true) {
                    if let Item::Sticker(id, photo) = self.items[i] {
                        files::remove(&book(photo), id).map_err(|_| FAIL)?;
                    }
                    self.items.remove(i);
                    self.thumbs.clear();
                    self.page = self.page.min(self.items.len().saturating_sub(1) / 6);
                    self.remove = None;
                    return Ok(None);
                }
            }
        }
        let cell = l.pane.size() / vec2(3., 2.);
        for (i, t) in self.thumbs.iter().enumerate() {
            let r = Rect::from_min_size(l.pane.min + vec2((i % 3) as f32, (i / 3) as f32) * cell, cell).shrink(7. * l.s);
            let idx = offset + i;
            let selected = self.remove == Some(idx);
            ui.painter().rect_filled(r, 12., if selected { SUN } else { WHITE });
            let Some(tex) = t else {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "ひらけないよ", FontId::proportional(16. * l.s), INK);
                continue;
            };
            image(ui, tex, fit(r.shrink(8. * l.s), tex.size_vec2()));
            let response = ui.interact(r, ui.make_persistent_id(("collage-item", idx)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("え {}", idx + 1)));
            if !response.clicked() {
                continue;
            }
            if self.remove.is_some() {
                self.remove = Some(idx);
                return Ok(None);
            }
            let doc = self.items[idx].load(state)?;
            return Ok(Some(match self.purpose {
                Purpose::Reference => Page::Guide(guides::Guide::reference(ctx, &doc, self.items[idx].clone())),
                Purpose::Swim => {
                    let mut sea = self.sea.take().unwrap_or_default();
                    sea.add(texture(ctx, &doc, 340));
                    Page::Sea(sea)
                }
                Purpose::Route => Page::Route(play::Route::new(texture(ctx, &doc, 340))),
                _ => Page::Place(Box::new(arrange::Placement::new(ctx, doc, self.purpose == Purpose::Place))),
            }));
        }
        Ok(None)
    }
}

impl State {
    pub(super) fn show_collage(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<bool, String> {
        let mut workspace = std::mem::take(&mut self.collage);
        let result = workspace.show(self, app, ui);
        if !matches!(result, Ok(true)) {
            self.collage = workspace;
        }
        if let Err(error) = result {
            self.collage.message = Some(error);
            ui.ctx().request_repaint();
            return Ok(false);
        }
        result
    }
}

impl Collage {
    /// Enter placement or tracing only after confirming a child-visible copy.
    pub(super) fn photo(ctx: &Context, doc: Document, id: Option<u128>, reference: bool) -> Self {
        let page = if reference {
            Page::Guide(guides::Guide::reference(ctx, &doc, id.map_or(Item::Sample, Item::Photo)))
        } else {
            Page::Place(Box::new(arrange::Placement::new(ctx, doc, true)))
        };
        Self { page, ..Default::default() }
    }

    fn show(&mut self, state: &mut State, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<bool, String> {
        let Some(st) = app.session.active() else { return Ok(true) };
        // Different saved copies can carry the same native document ID.
        // A first autosave may give the current sheet a path mid-gesture.
        if self.owner.is_some_and(|id| id != st.doc.id) || (self.saved_path.is_some() && self.saved_path != st.path) {
            return Ok(true);
        }
        if self.owner.is_none() {
            self.right = state.studio.settings.left;
        }
        self.owner = Some(st.doc.id);
        if self.saved_path.is_none() {
            self.saved_path = st.path.clone();
        }
        let l = Layout::new(ui.max_rect(), self.right);
        if let Some(err) = &self.message {
            l.title(ui, err);
            if l.btn(ui, 1, "もどる", false) {
                self.message = None;
            }
            return Ok(false);
        }
        if l.btn(ui, 0, "← かく", false) && app.live_stroke.is_none() {
            ui.ctx().request_repaint();
            return Ok(true);
        }
        if l.btn(ui, 11, "みぎ・ひだり", false) && app.live_stroke.is_none() {
            self.right = !self.right;
        }
        if !matches!(self.page, Page::Menu) && l.btn(ui, 1, "とりけし", false) && app.live_stroke.is_none() {
            self.page = Page::Menu;
            ui.ctx().request_repaint();
            return Ok(false);
        }

        let next = match &mut self.page {
            Page::Menu => {
                l.title(ui, "しゃしん・シール");
                let names = ["しゃしんを おく", "かこんで", "マイシール", "すいぞくかん", "みちをかく", "おてほん", "なぞってみよう", "さかなの かた"];
                let cell = l.pane.size() / vec2(2., 4.);
                let mut next = None;
                for (i, name) in names.iter().enumerate() {
                    let r = Rect::from_min_size(l.pane.min + cell * vec2((i % 2) as f32, (i / 2) as f32), cell).shrink(8. * l.s);
                    if button(ui, r, name, WHITE, false).clicked() {
                        next = Some(menu_page(state, i)?);
                    }
                }
                next
            }
            Page::Pick(picker) => picker.show(state, ui, &l)?,
            Page::Cut(cut) => cut.show(app, ui, &l)?,
            Page::Place(place) => {
                if place.show(app, ui, &l)? {
                    return Ok(true);
                } else {
                    None
                }
            }
            Page::Guide(guide) => guide.show(state, app, ui, &l)?,
            Page::Sea(sea) => sea.show(state, ui, &l)?,
            Page::Route(route) => {
                route.show(ui, &l);
                None
            }
        };
        if let Some(next) = next {
            self.page = next;
            ui.ctx().request_repaint();
        }
        Ok(false)
    }
}

fn menu_page(state: &mut State, i: usize) -> Result<Page, String> {
    Ok(match i {
        0 => Page::Pick(Picker::new(state, Purpose::Place)?),
        1 => Page::Cut(arrange::Cutting::default()),
        2 => Page::Pick(Picker::new(state, Purpose::Book)?),
        3 => Page::Pick(Picker::new(state, Purpose::Swim)?),
        4 => Page::Pick(Picker::new(state, Purpose::Route)?),
        5 => Page::Pick(Picker::new(state, Purpose::Reference)?),
        6 => Page::Guide(guides::Guide::default()),
        _ => Page::Guide(guides::Guide::fish()),
    })
}
impl State {
    pub(super) fn start_collage(&mut self, index: usize) -> Result<(), String> {
        self.collage = Collage { page: menu_page(self, index)?, ..Default::default() };
        Ok(())
    }
}

//! Child-only projects refer to saved artwork by numeric IDs. Changes are independent copies.
mod art;
mod edit;
mod files;
#[cfg(test)]
mod tests;
mod view;

use super::{
    State,
    export::Exporter,
    screen::{INK, SUN},
    store::Store,
};
use crate::PhotocraftApp;
use egui::{Color32, Context, Rect, RichText, TextureHandle, Ui, Vec2, vec2};
use files::Paths;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::sync::atomic::Ordering;
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
const FAILED: &str = "ひらけなかったよ。おとなを よんでね";
type ResultOf<T> = Result<T, &'static str>;
const LIMIT: usize = 48;
const FRAMES: usize = 12;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Border {
    #[default]
    None,
    White,
    Flowers,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Page {
    source: String,
    copy: Option<String>,
    back: Option<String>,
    border: Border,
    card: bool,
    fold: bool,
}
impl Page {
    fn new(id: &str) -> Self {
        Self { source: id.to_owned(), ..Self::default() }
    }
}

fn valid_id(id: &str) -> bool {
    id.len() <= 48 && id.split_once('-').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit()))
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Project {
    pages: Vec<Page>,
    slides: Vec<Page>,
    shelf: Vec<String>,
}
impl Project {
    fn valid(&self) -> bool {
        self.pages.len() <= LIMIT
            && self.slides.len() <= FRAMES
            && self.shelf.len() <= LIMIT
            && self.shelf.iter().all(|id| valid_id(id))
            && self.pages.iter().chain(&self.slides).all(|p| valid_id(&p.source) && p.copy.iter().chain(&p.back).all(|k| valid_id(k)))
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Book,
    Movie,
    Shelf,
}

/// Validate the entire selection before showing thumbnails or preparing any pages.
pub(super) fn gallery_pdf(root: &Path, items: &[PathBuf]) -> ResultOf<impl Fn(&AtomicBool) -> ResultOf<Vec<u8>> + use<>> {
    if items.is_empty() || items.len() > LIMIT {
        return Err("1回に選べる作品は1〜48点です。");
    }
    let paths = Paths {
        art: root.join("art"),
        root: root.join("tokapenData/book"),
        #[cfg(test)]
        out: root.join("exports"),
    };
    if !paths.art.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(FAILED);
    }
    let pages = items
        .iter()
        .map(|path| {
            let id = path.file_name().and_then(|n| n.to_str()).filter(|id| valid_id(id)).ok_or(FAILED)?;
            if path.parent() != Some(paths.art.as_path()) {
                return Err(FAILED);
            }
            Ok(Page::new(id))
        })
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(move |cancel: &AtomicBool| files::pdf(&paths, &pages, cancel))
}

#[derive(Default)]
pub(super) struct Book {
    loaded: bool,
    project: Project,
    undo: Vec<Project>,
    tab: Tab,
    index: usize,
    picking: bool,
    gallery_start: usize,
    preview: Option<TextureHandle>,
    missing: bool,
    previous: Option<TextureHandle>,
    onion: bool,
    fullscreen: bool,
    drag: Option<usize>,
    speed: usize,
    player: Option<view::Player>,
    edit: Option<edit::Editor>,
    folded: bool,
    confirm: bool,
    message: Option<&'static str>,
}

impl State {
    pub(super) fn show_book(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<bool, String> {
        self.keys.clear();
        let Some(base) = super::data_dir() else {
            ui.label(FAILED);
            return Ok(button(ui, "もどる", false));
        };
        let paths = Paths {
            art: base.join("art"),
            root: base.join("tokapenData/book"),
            #[cfg(test)]
            out: base.join("exports"),
        };
        if !self.book.loaded {
            if self.has_active_paper(app) {
                self.store.flush(app)?;
            }
            self.store.refresh()?;
            match files::load(&paths.root) {
                Ok(project) => self.book.project = project,
                Err(_) => {
                    ui.label(FAILED);
                    return Ok(button(ui, "もどる", false));
                }
            }
            self.book.loaded = true;
            if self.book.project.pages.is_empty() {
                self.book.picking = true;
            }
        }
        let current = app
            .session
            .active()
            .filter(|_| self.has_active_paper(app))
            .and_then(|d| d.path.as_deref())
            .filter(|name| self.store.contains_art(name))
            .and_then(|name| std::path::Path::new(name).parent()?.file_name()?.to_str());
        let still = self.studio.settings.still;
        match self.book.ui(ui, &paths, &mut self.store, &mut self.exporter, current, still) {
            Ok(done) => Ok(done),
            Err(msg) => {
                self.book.message = Some(msg);
                ui.ctx().request_repaint();
                Ok(false)
            }
        }
    }
}

fn button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(16.).strong().color(INK))
            .fill(if selected { SUN } else { Color32::WHITE })
            .corner_radius(10)
            .min_size(vec2(65., 40.)),
    )
    .clicked()
}

fn fit(size: Vec2, bounds: Rect) -> Rect {
    let scale = (bounds.width() / size.x).min(bounds.height() / size.y).max(0.001);
    Rect::from_center_size(bounds.center(), size * scale)
}
fn paint(ui: &Ui, texture: &TextureHandle, bounds: Rect, tint: Color32) -> Rect {
    let rect = fit(texture.size_vec2(), bounds);
    ui.painter().image(texture.id(), rect, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)), tint);
    rect
}

impl Book {
    pub(super) fn typing(&self) -> bool {
        self.edit.as_ref().is_some_and(edit::Editor::typing)
    }
    fn pages(&self) -> &[Page] {
        if self.tab == Tab::Movie { &self.project.slides } else { &self.project.pages }
    }
    fn len(&self) -> usize {
        if self.tab == Tab::Shelf { self.project.shelf.len() } else { self.pages().len() }
    }
    fn current(&self) -> Option<Page> {
        if self.tab == Tab::Shelf { self.project.shelf.get(self.index).map(|id| Page::new(id)) } else { self.pages().get(self.index).cloned() }
    }
    fn select(&mut self, index: usize) {
        self.index = index.min(self.len().saturating_sub(1));
        self.preview = None;
        self.missing = false;
        self.previous = None;
        self.folded = false;
        self.confirm = false;
        self.message = None;
        self.drag = None;
    }
    fn commit(&mut self, paths: &Paths, next: Project, index: usize) -> ResultOf<()> {
        files::save(&paths.root, &next)?;
        if self.undo.len() >= 20 {
            self.undo.remove(0);
        }
        self.undo.push(std::mem::replace(&mut self.project, next));
        self.select(index);
        Ok(())
    }
    fn undo(&mut self, paths: &Paths) -> ResultOf<()> {
        if let Some(project) = self.undo.last() {
            files::save(&paths.root, project)?;
            self.project = project.clone();
            self.undo.pop();
            self.select(self.index);
        }
        Ok(())
    }
    fn change(&mut self, paths: &Paths, page: Page) -> ResultOf<()> {
        let mut next = self.project.clone();
        let pages = if self.tab == Tab::Movie { &mut next.slides } else { &mut next.pages };
        *pages.get_mut(self.index).ok_or(FAILED)? = page;
        self.commit(paths, next, self.index)
    }
    fn add(&mut self, paths: &Paths, id: &str) -> ResultOf<()> {
        if !valid_id(id) {
            return Err(FAILED);
        }
        let mut next = self.project.clone();
        let pos = self.len();
        if pos >= if self.tab == Tab::Movie { FRAMES } else { LIMIT } {
            return Err("いっぱいだよ。ひとつ はずしてね");
        }
        let mut page = Page::new(id);
        match self.tab {
            Tab::Movie => {
                let image = paths.front(&page)?;
                page.copy = Some(files::store_image(&paths.root, &image)?);
                if next.slides.is_empty() {
                    next.slides.push(page.clone());
                }
                next.slides.push(page);
            }
            Tab::Book => {
                paths.front(&page)?;
                next.pages.push(page);
            }
            Tab::Shelf => {
                if next.shelf.iter().any(|v| v == id) {
                    return Err("もう かざってあるよ");
                }
                paths.front(&page)?;
                next.shelf.push(id.to_owned());
            }
        }
        self.commit(paths, next, if self.tab == Tab::Movie && pos == 0 { 1 } else { pos })?;
        self.picking = false;
        Ok(())
    }
    fn move_to(&mut self, paths: &Paths, from: usize, to: usize) -> ResultOf<()> {
        if from == to || from >= self.len() || to >= self.len() {
            return Ok(());
        }
        fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) {
            let item = items.remove(from);
            items.insert(to, item);
        }
        let mut next = self.project.clone();
        match self.tab {
            Tab::Movie => reorder(&mut next.slides, from, to),
            Tab::Book => reorder(&mut next.pages, from, to),
            Tab::Shelf => reorder(&mut next.shelf, from, to),
        }
        self.commit(paths, next, to)
    }
    fn remove(&mut self, paths: &Paths) -> ResultOf<()> {
        if self.index >= self.len() {
            return Ok(());
        }
        let mut next = self.project.clone();
        match self.tab {
            Tab::Book => {
                next.pages.remove(self.index);
            }
            Tab::Shelf => {
                next.shelf.remove(self.index);
            }
            Tab::Movie => {
                next.slides.remove(self.index);
            }
        }
        self.commit(paths, next, self.index)
    }
}

impl Book {
    pub(super) fn start_movie(&mut self) {
        self.tab = Tab::Movie;
        self.index = 0;
        self.preview = None;
    }
    pub(super) fn start_shelf(&mut self) {
        self.tab = Tab::Shelf;
        self.index = 0;
        self.preview = None;
    }
}

//! Export a frozen rendering. Editing, cropping and writing never modify the active document.
mod batch;
mod destination;
pub(super) mod files;
pub(super) mod image;
mod plan;
mod registration;
#[cfg(test)]
mod tests;
mod view;

use crate::PhotocraftApp;
use destination::{Grant, Panel, Target};
use egui::{Color32, Context, RichText, Ui, vec2};
use files::FAILED;
#[cfg(test)]
use image::encode;
use image::render;
use photocraft_doc::Document;
use photocraft_io::pdf::PrintImage;
use plan::{Area, Paper, Plan};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::{Builder, JoinHandle},
};

type Outcome<T> = Result<T, &'static str>;
const INK: Color32 = Color32::from_rgb(28, 61, 96);
const SELECTED: Color32 = Color32::from_rgb(221, 242, 255);
const EDGE: Color32 = Color32::from_rgb(20, 104, 151);
const FORMATS: [Kind; 5] = [Kind::Png, Kind::Jpeg, Kind::WebP, Kind::Tiff, Kind::Pdf];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Png,
    Jpeg,
    WebP,
    Tiff,
    Pdf,
}
impl Kind {
    fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Tiff => "tiff",
            Self::Pdf => "pdf",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
            Self::Tiff => "TIFF",
            Self::Pdf => "PDF",
        }
    }
    fn alpha(self) -> bool {
        matches!(self, Self::Png | Self::Tiff | Self::WebP)
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Png => "線がくっきり。シールにも使えます。",
            Self::Jpeg => "写真向き。白い背景で保存します。",
            Self::WebP => "容量を抑えたいときに。可逆なら画質を保てます。",
            Self::Tiff => "印刷や加工用に、1枚の画像を高画質で保存。",
            Self::Pdf => "紙に合わせて保存します。プリントはしません。",
        }
    }
}

struct Preview {
    image: Arc<PrintImage>,
    texture: egui::TextureHandle,
    ink: Option<(Arc<PrintImage>, egui::TextureHandle)>,
    kind: Kind,
    plan: Plan,
    panel: Panel,
    choosing: bool,
    retry: Option<&'static str>,
    drag: Option<view::Drag>,
}

impl Preview {
    fn new(doc: &Document, ctx: &Context) -> Outcome<Self> {
        let mut plan = Plan::for_document(doc)?;
        let image = image::flatten(doc, &plan)?;
        let ink = image::sticker(doc);
        if image.data.iter().all(|v| *v == 255) {
            if ink.is_none() {
                return Err("絵を描いてから書き出してください。");
            }
            plan.transparent = true;
        }
        let texture = image::texture(ctx, &image)?;
        let mut preview = Self::from_image(image, texture, Kind::Png);
        preview.plan = plan;
        if let Some(ink) = ink {
            let texture = image::texture(ctx, &ink)?;
            preview.ink = Some((Arc::new(ink), texture));
        }
        Ok(preview)
    }
    fn from_image(image: PrintImage, texture: egui::TextureHandle, kind: Kind) -> Self {
        let plan = Plan::new(image.width, image.height);
        Self { image: Arc::new(image), texture, kind, plan, ink: None, panel: Panel::new(), choosing: false, retry: None, drag: None }
    }
    fn layers(&self) -> (&Arc<PrintImage>, &egui::TextureHandle) {
        if self.plan.transparent
            && self.kind.alpha()
            && let Some((img, tex)) = &self.ink
        {
            (img, tex)
        } else {
            (&self.image, &self.texture)
        }
    }
}

#[derive(Default)]
enum Phase {
    #[default]
    Closed,
    Preparing(JoinHandle<Outcome<Preview>>),
    Ready(Box<Preview>),
    Writing(JoinHandle<Outcome<String>>, Box<Preview>),
    Result(Outcome<String>),
}

#[derive(Default)]
pub(super) struct Exporter {
    phase: Phase,
    preview_worker: Arc<()>,
    remembered: Option<Grant>,
    loaded_location: bool,
    batch: Option<batch::Batch>,
    destination: String,
}

impl Exporter {
    pub(super) fn is_open(&self) -> bool {
        self.batch.is_some() || !matches!(self.phase, Phase::Closed)
    }
    pub(super) fn typing(&self) -> bool {
        matches!(&self.phase,Phase::Ready(p) if !p.panel.locked()) || self.batch.as_ref().is_some_and(|b| b.typing())
    }
    pub(super) fn busy(&self) -> bool {
        matches!(self.phase, Phase::Writing(..)) || self.batch.as_ref().is_some_and(|b| b.busy())
    }
    pub(super) fn open(&mut self, app: &PhotocraftApp, ctx: &Context) -> Result<(), String> {
        self.open_doc(app.session.active().ok_or(FAILED)?.doc.clone(), ctx)
    }
    pub(super) fn open_pdf(&mut self, app: &PhotocraftApp, ctx: &Context) -> Result<(), String> {
        self.prepare(app.session.active().ok_or(FAILED)?.doc.clone(), ctx, Kind::Pdf)
    }
    pub(super) fn open_doc(&mut self, doc: Arc<Document>, ctx: &Context) -> Result<(), String> {
        self.prepare(doc, ctx, Kind::Png)
    }
    fn prepare(&mut self, doc: Arc<Document>, ctx: &Context, kind: Kind) -> Result<(), String> {
        if self.is_open() {
            return Ok(());
        }
        if Arc::strong_count(&self.preview_worker) > 1 {
            return Err("少し待ってください。".into());
        }
        let token = self.preview_worker.clone();
        let ctx = ctx.clone();
        let worker = Builder::new()
            .name("tokapen-export-preview".into())
            .spawn(move || {
                let _token = token;
                let mut p = Preview::new(&doc, &ctx)?;
                p.kind = kind;
                Ok(p)
            })
            .map_err(|_| FAILED)?;
        self.phase = Phase::Preparing(worker);
        Ok(())
    }
    pub(super) fn open_batch(&mut self, paths: Vec<PathBuf>, ctx: &Context) -> Result<(), String> {
        if !self.is_open() {
            self.batch = Some(batch::Batch::new(paths, ctx)?);
        }
        Ok(())
    }
    pub(super) fn open_book(&mut self, count: usize, make: impl Fn(&std::sync::atomic::AtomicBool) -> Outcome<Vec<u8>> + Send + Sync + 'static) {
        if !self.is_open() {
            self.batch = Some(batch::Batch::book(count, Arc::new(make)));
        }
    }
    pub(super) fn open_image(&mut self, image: PrintImage, texture: egui::TextureHandle, pdf: bool) {
        if !self.is_open() {
            self.phase = Phase::Ready(Box::new(Preview::from_image(image, texture, if pdf { Kind::Pdf } else { Kind::Png })))
        }
    }
    pub(super) fn back(&mut self) {
        if let Some(batch) = &mut self.batch {
            if batch.back() {
                self.batch = None;
            }
            return;
        }
        if self.busy() {
            return;
        }
        if let Phase::Ready(p) = &mut self.phase {
            if p.panel.back() {
                return;
            }
            if p.choosing {
                p.choosing = false;
                p.retry = None;
                return;
            }
        }
        self.destination.clear();
        self.phase = Phase::Closed;
    }
    fn poll(&mut self) {
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Preparing(worker) if worker.is_finished() => match worker.join().unwrap_or(Err(FAILED)) {
                Ok(p) => Phase::Ready(Box::new(p)),
                Err(msg) => Phase::Result(Err(msg)),
            },
            Phase::Writing(worker, mut p) if worker.is_finished() => match worker.join() {
                Err(_) => Phase::Result(Err("保存されたか確認してから、もう一度お試しください。")),
                Ok(Err(files::CHECK)) => Phase::Result(Err(files::CHECK)),
                Ok(Err(msg)) => {
                    p.retry = Some(msg);
                    Phase::Ready(p)
                }
                Ok(result) => Phase::Result(result),
            },
            current => current,
        }
    }

    fn confirm(&mut self, dir: &Path) {
        self.confirm_with(dir, photocraft_format::write_export_noreplace)
    }
    fn confirm_with(&mut self, dir: &Path, write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError> + Send + 'static) {
        let Phase::Ready(p) = &mut self.phase else { return };
        if p.panel.locked() {
            return;
        }
        let dest = match p.plan.validate().and_then(|_| p.panel.target(dir)) {
            Ok(target) => target,
            Err(msg) => {
                p.retry = Some(msg);
                return;
            }
        };
        self.destination = dest.label();
        let (src, kind, plan) = (p.layers().0.clone(), p.kind, p.plan);
        let worker = Builder::new().name("tokapen-export".into()).spawn(move || {
            let image = image::resize(&src, &plan)?;
            let bytes = image::encode_with(image, kind, &plan)?;
            dest.publish(kind, &bytes, write)
        });
        match worker {
            Ok(job) => {
                if let Phase::Ready(preview) = std::mem::take(&mut self.phase) {
                    self.phase = Phase::Writing(job, preview);
                }
            }
            Err(_) => p.retry = Some(FAILED),
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui) {
        self.poll();
        if !self.loaded_location {
            self.remembered = super::data_dir().as_deref().and_then(Grant::restore);
            self.loaded_location = true;
        }
        ui.visuals_mut().override_text_color = Some(INK);
        if let Some(batch) = &mut self.batch {
            if batch.show(ui, &mut self.remembered) {
                self.batch = None;
            }
            return;
        }
        if let Phase::Ready(p) = &mut self.phase {
            if p.panel.locked() {
                p.panel.prompt(ui, &mut self.remembered, p.kind);
                return;
            }
            match p.ui(ui, &mut self.remembered) {
                view::Action::Back => self.back(),
                view::Action::Choose => {
                    p.choosing = true;
                    p.retry = None;
                    p.drag = None;
                }
                view::Action::Save => {
                    if let Some(root) = super::data_dir() {
                        self.confirm(&root.join("exports"))
                    } else {
                        p.retry = Some(FAILED)
                    }
                }
                view::Action::None => return,
            }
            ui.ctx().request_repaint();
            return;
        }
        let mut back = false;
        ui.vertical_centered(|ui| {
            ui.add_space(36.);
            match &self.phase {
                Phase::Result(result) => {
                    super::screen::result_mark(ui, result.is_ok());
                    match result {
                        Ok(name) => {
                            heading(ui, "できたよ");
                            ui.label(format!("{}　/　{name}", self.destination));
                        }
                        Err(msg) => {
                            ui.label(*msg);
                        }
                    }
                }
                Phase::Preparing(_) | Phase::Writing(..) => {
                    heading(ui, if self.busy() { "書き出しています" } else { "絵を準備しています" });
                    ui.spinner();
                    ui.ctx().request_repaint_after(web_time::Duration::from_millis(50));
                }
                _ => return,
            }
            if !self.busy() {
                ui.add_space(20.);
                back = action(ui, "もどる", false, 148.);
            }
        });
        if back {
            self.back();
        }
    }
}

fn button(label: &str, on: bool) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label.to_owned()).size(16.).strong().color(INK))
        .fill(if on { SELECTED } else { Color32::WHITE })
        .stroke(egui::Stroke::new(if on { 2. } else { 1. }, if on { EDGE } else { Color32::from_rgb(172, 196, 211) }))
        .corner_radius(9)
        .min_size(vec2(60., 38.))
}
fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(INK).font(super::typography::heading(ui, 20.)));
}
fn option(ui: &mut Ui, label: &str, on: bool) -> bool {
    ui.add(button(label, on)).clicked()
}
fn action(ui: &mut Ui, label: &str, highlight: bool, width: f32) -> bool {
    let mut b = button(label, false);
    if highlight {
        b = b.fill(super::screen::SUN);
    }
    ui.add_sized([width, 46.], b).clicked()
}

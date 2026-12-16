//! A frozen, local-only copy. No document, history, printer or editor state changes.
pub(super) mod files;
pub(super) mod image;
#[cfg(test)]
mod tests;

use crate::PhotocraftApp;
use egui::{Color32, Context, Rect, RichText, Ui, vec2};
use files::FAILED;
use image::{encode, render};
use photocraft_doc::Document;
use photocraft_io::pdf::PrintImage;
use std::{
    path::Path,
    sync::Arc,
    thread::{Builder, JoinHandle},
};

type Outcome<T> = Result<T, &'static str>;
const INK: Color32 = Color32::from_rgb(24, 59, 75);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Png,
    Jpeg,
    Pdf,
}
impl Kind {
    fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Pdf => "pdf",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Png => "がぞう",
            Self::Jpeg => "ちいさく",
            Self::Pdf => "かみ（PDF）",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Png => "PNG　くっきりした えを のこすよ",
            Self::Jpeg => "JPEG　しゃしんに ぴったりだよ",
            Self::Pdf => "PDF　A4 よこ 1まい。ぷりんとは しないよ",
        }
    }
}

struct Preview {
    image: Arc<PrintImage>,
    texture: egui::TextureHandle,
    kind: Kind,
    retry: Option<&'static str>,
}

impl Preview {
    fn new(doc: &Document, ctx: &Context) -> Outcome<Self> {
        let image = render(doc)?;
        let thumb = photocraft_compose::thumbnail(doc, 900);
        let color = egui::ColorImage::from_rgba_unmultiplied([thumb.width as usize, thumb.height as usize], &thumb.pixels);
        let texture = ctx.load_texture("tokapen-export", color, egui::TextureOptions::LINEAR);
        Ok(Self { image: Arc::new(image), texture, kind: Kind::Png, retry: None })
    }

    fn paint(&self, ui: &mut Ui) {
        let (width, height) = (self.image.width, self.image.height);
        let paper = if self.kind == Kind::Pdf { image::A4 } else { (width as f64, height as f64) };
        let ratio = ((ui.available_width() - 16.) / paper.0 as f32).min((ui.available_height() - 100.) / paper.1 as f32).max(0.01);
        let size = vec2(paper.0 as f32, paper.1 as f32) * ratio;
        let (page, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let bounds = if self.kind == Kind::Pdf {
            let (_, _, w, h) = image::fit(width, height);
            Rect::from_center_size(page.center(), vec2(w as f32, h as f32) * ratio)
        } else {
            page
        };
        let painter = ui.painter();
        painter.rect_filled(page.expand(1.), 2., INK);
        painter.rect_filled(page, 2., Color32::WHITE);
        painter.image(self.texture.id(), bounds, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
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
    finished: Option<egui::TextureHandle>,
}

impl Exporter {
    pub(super) fn is_open(&self) -> bool {
        !matches!(self.phase, Phase::Closed)
    }
    pub(super) fn busy(&self) -> bool {
        matches!(self.phase, Phase::Writing(..))
    }
    pub(super) fn open(&mut self, app: &PhotocraftApp, ctx: &Context) -> Result<(), String> {
        let doc = app.session.active().ok_or(FAILED)?.doc.clone();
        self.open_doc(doc, ctx)
    }
    pub(super) fn open_doc(&mut self, doc: Arc<Document>, ctx: &Context) -> Result<(), String> {
        if self.is_open() {
            return Ok(());
        }
        if Arc::strong_count(&self.preview_worker) > 1 {
            return Err("すこし まってね".into());
        }
        let token = self.preview_worker.clone();
        let ctx = ctx.clone();
        let worker = Builder::new()
            .name("tokapen-export-preview".into())
            .spawn(move || {
                let _token = token;
                Preview::new(&doc, &ctx)
            })
            .map_err(|_| FAILED)?;
        self.phase = Phase::Preparing(worker);
        Ok(())
    }
    fn poll(&mut self) {
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Preparing(worker) if worker.is_finished() => match worker.join().unwrap_or(Err(FAILED)) {
                Ok(preview) => Phase::Ready(Box::new(preview)),
                Err(err) => Phase::Result(Err(err)),
            },
            Phase::Writing(worker, mut preview) if worker.is_finished() => match worker.join().unwrap_or(Err("かきだせたか おとなと たしかめてね"))
            {
                Err(reason @ (FAILED | files::FULL)) => {
                    preview.retry = Some(reason);
                    Phase::Ready(preview)
                }
                result => {
                    self.finished = Some(preview.texture);
                    Phase::Result(result)
                }
            },
            phase => phase,
        };
    }
    pub(super) fn open_image(&mut self, image: PrintImage, texture: egui::TextureHandle, pdf: bool) {
        if !self.is_open() {
            self.phase = Phase::Ready(Box::new(Preview { image: Arc::new(image), texture, kind: if pdf { Kind::Pdf } else { Kind::Png }, retry: None }));
        }
    }
    pub(super) fn back(&mut self) {
        if self.busy() {
            return;
        }
        // Dropping a preview detaches its read-only worker. The token prevents concurrent renders.
        self.finished = None;
        self.phase = Phase::Closed;
    }
    fn confirm(&mut self, dir: &Path) {
        self.confirm_with(dir, photocraft_format::write_export_noreplace)
    }
    fn confirm_with(&mut self, dir: &Path, write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError> + Send + 'static) {
        if !matches!(self.phase, Phase::Ready(_)) {
            return;
        }
        let Phase::Ready(preview) = std::mem::take(&mut self.phase) else { return };
        let kind = preview.kind;
        let image = preview.image.clone();
        let dir = dir.to_owned();
        self.phase = match Builder::new().name("tokapen-export".into()).spawn(move || {
            let bytes = encode((*image).clone(), kind)?;
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
            files::publish_with(&dir, kind, &stamp, &bytes, write)
        }) {
            Ok(worker) => Phase::Writing(worker, preview),
            Err(_) => Phase::Result(Err(FAILED)),
        };
    }

    pub(super) fn show(&mut self, ui: &mut Ui) {
        self.poll();
        let title = match &self.phase {
            Phase::Closed => return,
            Phase::Preparing(_) => "えを じゅんび しているよ",
            Phase::Ready(p) => p.retry.unwrap_or("この えを かきだす？"),
            Phase::Writing(..) => "かきだして いるよ",
            Phase::Result(Ok(_)) => "できたよ",
            Phase::Result(Err(msg)) => msg,
        };
        let mut back = false;
        let mut confirm = false;
        ui.vertical_centered(|ui| {
            ui.add_space(12.);
            match &self.phase {
                Phase::Result(result) => super::screen::result_mark(ui, result.is_ok()),
                Phase::Ready(preview) if preview.retry.is_some() => super::screen::result_mark(ui, false),
                _ => (),
            }
            ui.label(RichText::new(title).size(24.).strong().color(INK));
            ui.add_space(10.);
            if let Phase::Ready(preview) = &mut self.phase {
                let width = ((ui.available_width() - 24.) / 3.).clamp(46., 188.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    ui.add_space(((ui.available_width() - width * 3. - 16.) * 0.5).max(0.));
                    for kind in [Kind::Png, Kind::Jpeg, Kind::Pdf] {
                        if format_button(ui, kind, kind == preview.kind, width) {
                            preview.kind = kind;
                        }
                    }
                });
                ui.label(RichText::new(preview.kind.hint()).size(17.).color(INK));
                ui.add_space(7.);
                preview.paint(ui);
            } else if let Phase::Result(Ok(name)) = &self.phase {
                if let Some(texture) = &self.finished {
                    ui.add(egui::Image::new(texture).max_size(vec2(360., (ui.available_height() - 190.).clamp(32., 250.))));
                }
                ui.label(RichText::new("この パソコンの exports に あるよ").size(18.).color(INK));
                ui.label(RichText::new(name).size(16.).color(INK));
            }
            if matches!(self.phase, Phase::Preparing(_) | Phase::Writing(..)) {
                ui.spinner();
                ui.ctx().request_repaint_after(web_time::Duration::from_millis(50));
            }
            ui.add_space(12.);
            if !self.busy() {
                let ready = matches!(self.phase, Phase::Ready(_));
                let width = ((ui.available_width() - 12.) * 0.5).clamp(60., 148.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    let total = if ready { width * 2. + 12. } else { width };
                    ui.add_space(((ui.available_width() - total) * 0.5).max(0.));
                    back = action(ui, "もどる", false, width);
                    if let Phase::Ready(preview) = &self.phase {
                        confirm = action(ui, if preview.retry.is_some() { "もういちど" } else { "かきだす" }, true, width);
                    }
                });
            }
        });
        if back {
            self.back();
        } else if confirm {
            if let Some(root) = super::data_dir() {
                self.confirm(&root.join("exports"));
            } else {
                self.phase = Phase::Result(Err(FAILED));
            }
        }
        if back || confirm {
            ui.ctx().request_repaint();
        }
    }
}

fn action(ui: &mut Ui, label: &str, highlight: bool, width: f32) -> bool {
    let fill = if highlight { super::screen::SUN } else { Color32::WHITE };
    ui.add_sized([width, 52.], egui::Button::new(RichText::new(label).size(19.).strong().color(INK)).fill(fill).corner_radius(14)).clicked()
}

fn format_button(ui: &mut Ui, kind: Kind, selected: bool, width: f32) -> bool {
    use egui::{Align2, FontId, Stroke, StrokeKind, pos2};
    let (r, hit) = ui.allocate_exact_size(vec2(width, 62.), egui::Sense::click());
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), kind.label()));
    let p = ui.painter();
    p.rect(
        r,
        12.,
        if selected { super::screen::SUN } else { Color32::WHITE },
        Stroke::new(if selected || hit.hovered() { 2. } else { 1. }, INK),
        StrokeKind::Inside,
    );
    let center = r.center_top() + vec2(0., 19.);
    let paper = Rect::from_center_size(
        center,
        match kind {
            Kind::Jpeg => vec2(23., 16.),
            _ => vec2(34., 24.),
        },
    );
    p.rect(paper, 2., Color32::WHITE, Stroke::new(1.5, INK), StrokeKind::Inside);
    if kind == Kind::Pdf {
        for y in [-5., 0., 5.] {
            p.line_segment([center + vec2(-10., y), center + vec2(9., y)], Stroke::new(2., INK));
        }
    } else {
        p.circle_filled(paper.left_top() + vec2(6., 5.), 3., Color32::from_rgb(252, 161, 74));
        p.add(egui::Shape::convex_polygon(
            vec![paper.left_bottom(), center + vec2(3., -4.), paper.right_bottom()],
            Color32::from_rgb(57, 162, 140),
            Stroke::NONE,
        ));
    }
    p.text(pos2(center.x, r.bottom() - 16.), Align2::CENTER_CENTER, kind.label(), FontId::proportional((width / 7.).clamp(10., 18.)), INK);
    hit.clicked()
}

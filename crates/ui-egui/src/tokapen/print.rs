//! KID-05. The two taps share a frozen document and the driver's page settings.
//! Neither a driver query nor spool submission may block the drawing thread.

use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

use egui::{Color32, Rect, RichText, Ui, pos2, vec2};
use photocraft_doc::Document;
use photocraft_engine::{Session, print_cmds};
use serde_json::{Value, json};
use web_time::{Duration, Instant};

use crate::PhotocraftApp;

mod limit;
#[cfg(test)]
mod tests;

const HELP: &str = "おとなを よんでね";
const WAIT: &str = "ちょっと まってね";
const INK: Color32 = Color32::from_rgb(30, 59, 87);
type Outcome<T> = Result<T, &'static str>;

struct Preview {
    doc: Arc<Document>,
    args: Value,
    layout: print_cmds::PrintLayout,
    texture: egui::TextureHandle,
}

#[derive(Default)]
pub(super) struct PrintState {
    open: bool,
    cancelled: Option<JoinHandle<Outcome<Preview>>>,
    preparing: Option<JoinHandle<Outcome<Preview>>>,
    preview: Option<Preview>,
    sending: Option<JoinHandle<Outcome<()>>>,
    lock: limit::Lock,
    message: &'static str,
}

fn today() -> String {
    chrono::Local::now().date_naive().to_string()
}

fn has_ink(doc: &Document) -> bool {
    // Match the engine's 8-bit print over white. A thumbnail can miss a single pen dot.
    photocraft_compose::flatten(doc).px.iter().any(|p| p[..3].iter().any(|v| (1.0 - v) * p[3] * 255.0 > 0.5))
}

fn placement(doc: &Document, page: &Value) -> Outcome<(Value, print_cmds::PrintLayout)> {
    let name = page["printer"].as_str().ok_or(HELP)?.trim();
    // Common Windows virtual printers prompt for a filename or recipient.
    let lower = name.to_lowercase();
    if name.is_empty() || ["pdf", "xps", "onenote", "fax"].iter().any(|s| lower.contains(s)) || page["printable"].is_null() {
        return Err(HELP);
    }
    let mut args = json!({
        "printer": name, "printable": page["printable"], "paper": "a4",
        "orientation": "landscape", "copies": 1, "scaleToFit": true, "center": true,
    });
    if let Some(settings) = page["printerSettings"].as_str() {
        args["printerSettings"] = json!(settings);
    }
    let layout = print_cmds::layout(doc, &args, "file.print").map_err(|_| HELP)?;
    // Use the same two-point paper tolerance as the native Windows route.
    let w = page["paper"][0].as_f64().ok_or(HELP)?;
    let h = page["paper"][1].as_f64().ok_or(HELP)?;
    if (layout.paper.0 - w).abs() > 2.0 || (layout.paper.1 - h).abs() > 2.0 {
        return Err(HELP);
    }
    Ok((args, layout))
}

fn prepare(doc: Arc<Document>, ctx: egui::Context) -> Outcome<Preview> {
    if u64::from(doc.size.width) * u64::from(doc.size.height) > 16_000_000 {
        return Err(HELP);
    }
    if !has_ink(&doc) {
        return Err("えを かいてから ぷりんと しよう");
    }
    if cfg!(test) {
        return Err(HELP);
    }
    let page = Session::new().execute("file.print.page", json!({"orientation":"landscape"})).map_err(|_| HELP)?;
    let (args, layout) = placement(&doc, &page)?;
    let thumb = photocraft_compose::thumbnail(&doc, 900);
    let image = egui::ColorImage::from_rgba_unmultiplied([thumb.width as usize, thumb.height as usize], &thumb.pixels);
    let texture = ctx.load_texture("tokapen-print", image, egui::TextureOptions::LINEAR);
    Ok(Preview { doc, args, layout, texture })
}

fn submit(preview: Preview) -> Outcome<()> {
    if cfg!(test) {
        return Err(HELP);
    }
    let mut session = Session::new();
    session.add_document((*preview.doc).clone(), None);
    limit::reserve(&super::data_dir().ok_or(HELP)?.join("prints"), &today())?;
    let reply = session.execute("file.print", preview.args).map_err(|_| HELP)?;
    if reply["sent"] == true { Ok(()) } else { Err(HELP) }
}

impl PrintState {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    pub(super) fn busy(&self) -> bool {
        self.sending.is_some()
    }

    pub(super) fn reset_limit(&mut self) -> bool {
        !self.busy() && super::data_dir().is_some_and(|dir| limit::reset(&dir.join("prints"), &today()).is_ok())
    }

    pub(super) fn open(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        if self.open {
            return;
        }
        self.open = true;
        self.message = WAIT;
        if self.cancelled.as_ref().is_some_and(JoinHandle::is_finished) {
            self.cancelled = None;
        }
        if app.printing() || self.cancelled.is_some() || !self.lock.available(Instant::now()) {
            return;
        }
        self.message = HELP;
        let Some(doc) = app.session.active().map(|s| s.doc.clone()) else { return };
        let ctx = ctx.clone();
        self.preparing = Builder::new().name("tokapen-preview".into()).spawn(move || prepare(doc, ctx)).ok();
    }

    fn poll(&mut self) {
        if self.preparing.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(worker) = self.preparing.take()
        {
            match worker.join().unwrap_or(Err(HELP)) {
                Ok(preview) => self.preview = Some(preview),
                Err(message) => self.message = message,
            }
        }
        if self.sending.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(worker) = self.sending.take()
        {
            self.lock.finish(Instant::now());
            self.message = match worker.join().unwrap_or(Err(HELP)) {
                Ok(()) => "ぷりんたーに おくったよ",
                Err(message) => message,
            };
        }
    }

    pub(super) fn show(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) {
        self.poll();
        if self.busy() || self.preparing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        let mut confirm = false;
        let mut back = false;
        ui.vertical_centered(|ui| {
            let title = if self.preview.is_some() {
                "この えを ぷりんと する？"
            } else if self.busy() {
                "おくって いるよ"
            } else if self.preparing.is_some() {
                WAIT
            } else {
                self.message
            };
            ui.add_space(12.0);
            ui.label(RichText::new(title).size(24.0).strong().color(INK));
            ui.add_space(12.0);
            if let Some(preview) = &self.preview {
                preview.paint(ui);
            }
            ui.add_space(14.0);
            if !self.busy() {
                let width = if self.preview.is_some() { 304.0 } else { 140.0 };
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
                    back = action(ui, "もどる", Color32::WHITE, INK);
                    if self.preview.is_some() {
                        ui.add_space(12.0);
                        confirm = action(ui, "ぷりんと", Color32::from_rgb(255, 212, 106), INK);
                    }
                });
            }
        });
        if back {
            if self.preparing.is_some() {
                self.cancelled = self.preparing.take();
            }
            self.open = false;
            self.preview = None;
        } else if confirm
            && !app.printing()
            && self.lock.begin(Instant::now())
            && let Some(preview) = self.preview.take()
        {
            self.sending = Builder::new().name("tokapen-print".into()).spawn(move || submit(preview)).ok();
            if self.sending.is_none() {
                self.lock.finish(Instant::now());
                self.message = HELP;
            }
            ui.ctx().request_repaint();
        }
    }
}

fn action(ui: &mut Ui, text: &str, fill: Color32, ink: Color32) -> bool {
    ui.add_sized([140.0, 58.0], egui::Button::new(RichText::new(text).size(21.0).strong().color(ink)).fill(fill).corner_radius(18)).clicked()
}

impl Preview {
    fn paint(&self, ui: &mut Ui) {
        let (pw, ph) = self.layout.paper;
        let (x, y, w, h) = self.layout.rect;
        let scale = ((ui.available_width() - 28.0) / pw as f32).min((ui.available_height() - 100.0) / ph as f32).max(0.01);
        let (paper, _) = ui.allocate_exact_size(vec2(pw as f32, ph as f32) * scale, egui::Sense::hover());
        let origin = paper.min + vec2(x as f32, (ph - y - h) as f32) * scale;
        let image = Rect::from_min_size(origin, vec2(w as f32, h as f32) * scale);
        let painter = ui.painter();
        painter.rect_filled(paper.expand(1.), 2., INK);
        painter.rect_filled(paper, 2.0, Color32::WHITE);
        painter.image(self.texture.id(), image, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
    }
}

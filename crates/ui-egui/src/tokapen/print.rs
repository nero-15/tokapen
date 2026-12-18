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

const HELP: &str = "プリンターの情報を確認できませんでした。";
const SENT: &str = "プリンターに送りました。";
const WAIT: &str = "プリントの準備中です。";
const DISABLED: &str = "このアプリでは印刷が無効になっています。";
const UNSUPPORTED: &str = "この環境では直接プリントに対応していません。";
const NO_DEVICE: &str = "通常使うプリンターが設定されていません。";
const PAPER: &str = "プリンターの用紙を A4 横に合わせてください。";
const UNKNOWN: &str = "プリンターが受け取ったか確認できません。";
const CHANGED: &str = "印刷先か用紙の設定が変わりました。もう一度確認してください。";
const INK: Color32 = Color32::from_rgb(30, 59, 87);
type Outcome<T> = Result<T, &'static str>;

struct Preview {
    doc: Arc<Document>,
    args: Value,
    layout: print_cmds::PrintLayout,
    texture: egui::TextureHandle,
    remaining: usize,
}

#[derive(Default)]
enum Phase {
    #[default]
    Closed,
    Waiting,
    Preparing(JoinHandle<Outcome<Preview>>),
    Ready(Box<Preview>),
    Sending(JoinHandle<Outcome<()>>),
    Message(&'static str),
}

#[derive(Default)]
pub(super) struct PrintState {
    phase: Phase,
    // A cancelled driver query cannot be interrupted. Never display its result.
    cancelled: Option<JoinHandle<Outcome<Preview>>>,
    lock: limit::Lock,
    white: bool,
}

fn print_dir() -> Outcome<std::path::PathBuf> {
    super::data_dir().map(|dir| dir.join("prints")).ok_or(HELP)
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
    if name.is_empty() {
        return Err(NO_DEVICE);
    }
    if ["pdf", "xps", "onenote", "fax"].iter().any(|s| lower.contains(s)) {
        return Err(UNSUPPORTED);
    }
    if page["printable"].is_null() {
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
        return Err(PAPER);
    }
    Ok((args, layout))
}

fn available(supported: bool, disabled: bool) -> Outcome<()> {
    if disabled {
        Err(DISABLED)
    } else if !supported {
        Err(UNSUPPORTED)
    } else {
        Ok(())
    }
}

fn offer_pdf(message: &str) -> bool {
    !matches!(message, SENT | UNKNOWN)
}

fn printer_page() -> Outcome<Value> {
    // The engine exposes physical page geometry only through the native Windows route.
    available(cfg!(windows), cfg!(test) || print_cmds::printing_disabled())?;
    Session::new().execute("file.print.page", json!({"orientation":"landscape"})).map_err(|err| {
        let message = err.to_string();
        if message.contains("no default printer is set") {
            NO_DEVICE
        } else if message.contains("printing is disabled") {
            DISABLED
        } else {
            HELP
        }
    })
}

fn prepare(doc: Arc<Document>, ctx: egui::Context) -> Outcome<Preview> {
    if u64::from(doc.size.width) * u64::from(doc.size.height) > 16_000_000 {
        return Err(HELP);
    }
    if !has_ink(&doc) {
        return Err("えを かいてから ぷりんと しよう");
    }
    let page = printer_page()?;
    let remaining = limit::remaining(&print_dir()?, &today())?;
    let (args, layout) = placement(&doc, &page)?;
    let thumb = photocraft_compose::thumbnail(&doc, 900);
    let image = egui::ColorImage::from_rgba_unmultiplied([thumb.width as usize, thumb.height as usize], &thumb.pixels);
    let texture = ctx.load_texture("tokapen-print", image, egui::TextureOptions::LINEAR);
    Ok(Preview { doc, args, layout, texture, remaining })
}

fn send_checked(dir: &std::path::Path, date: &str, preflight: Outcome<()>, send: impl FnOnce() -> bool) -> Outcome<()> {
    preflight?;
    limit::reserve(dir, date)?;
    // From here the spooler may have accepted the job even if its reply was lost.
    if send() { Ok(()) } else { Err(UNKNOWN) }
}

fn submit(preview: Preview) -> Outcome<()> {
    let (current, _) = placement(&preview.doc, &printer_page()?)?;
    if current != preview.args {
        return Err(CHANGED);
    }
    let mut session = Session::new();
    session.add_document((*preview.doc).clone(), None);
    send_checked(&print_dir()?, &today(), available(cfg!(windows), cfg!(test) || print_cmds::printing_disabled()), || {
        session.execute("file.print", preview.args).is_ok_and(|reply| reply["sent"] == true)
    })
}

impl PrintState {
    pub(super) fn is_open(&self) -> bool {
        !matches!(self.phase, Phase::Closed)
    }

    pub(super) fn busy(&self) -> bool {
        matches!(self.phase, Phase::Sending(_))
    }

    pub(super) fn reset_limit(&mut self) -> bool {
        !self.busy() && print_dir().is_ok_and(|dir| limit::reset(&dir, &today()).is_ok())
    }

    pub(super) fn open(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        if !self.is_open() {
            self.white = false;
            self.phase = Phase::Waiting;
            self.start_preview(app, ctx);
        }
    }

    fn can_prepare(&self, printing: bool, now: Instant) -> bool {
        matches!(self.phase, Phase::Waiting) && !printing && self.cancelled.is_none() && self.lock.available(now)
    }

    fn start_preview(&mut self, app: &PhotocraftApp, ctx: &egui::Context) {
        if self.cancelled.as_ref().is_some_and(JoinHandle::is_finished) {
            self.cancelled = None;
        }
        if !self.can_prepare(app.printing(), Instant::now()) {
            return;
        }
        let Some(mut doc) = app.session.active().map(|s| s.doc.clone()) else {
            self.phase = Phase::Message(HELP);
            return;
        };
        if self.white {
            white_stock(&mut doc);
        }
        let ctx = ctx.clone();
        self.phase = Builder::new().name("tokapen-preview".into()).spawn(move || prepare(doc, ctx)).map_or(Phase::Message(HELP), Phase::Preparing);
    }

    fn poll(&mut self) {
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Preparing(worker) if worker.is_finished() => match worker.join().unwrap_or(Err(HELP)) {
                Ok(preview) => Phase::Ready(Box::new(preview)),
                Err(message) => Phase::Message(message),
            },
            Phase::Sending(worker) if worker.is_finished() => {
                self.lock.finish(Instant::now());
                Phase::Message(match worker.join().unwrap_or(Err(UNKNOWN)) {
                    Ok(()) => SENT,
                    Err(message) => message,
                })
            }
            phase => phase,
        };
    }

    pub(super) fn back(&mut self) {
        if self.busy() {
            return;
        }
        if let Phase::Preparing(worker) = std::mem::take(&mut self.phase) {
            self.cancelled = Some(worker);
        }
    }

    fn confirm(&mut self) {
        if !matches!(self.phase, Phase::Ready(_)) || !self.lock.begin(Instant::now()) {
            return;
        }
        if let Phase::Ready(preview) = std::mem::take(&mut self.phase) {
            self.phase = match Builder::new().name("tokapen-print".into()).spawn(move || submit(*preview)) {
                Ok(worker) => Phase::Sending(worker),
                Err(_) => {
                    self.lock.finish(Instant::now());
                    Phase::Message(HELP)
                }
            };
        }
    }

    pub(super) fn show(&mut self, app: &mut PhotocraftApp, ui: &mut Ui, exporter: &mut super::export::Exporter) {
        self.poll();
        self.start_preview(app, ui.ctx());
        let title = match &self.phase {
            Phase::Closed => return,
            Phase::Ready(_) => "この作品をプリントしますか？",
            Phase::Sending(_) => "プリンターに送信中です。",
            Phase::Waiting | Phase::Preparing(_) => WAIT,
            Phase::Message(message) => message,
        };
        if matches!(self.phase, Phase::Waiting | Phase::Preparing(_) | Phase::Sending(_)) {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        let mut pdf = false;
        let mut change = false;
        let mut confirm = false;
        let mut back = false;
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            match &self.phase {
                Phase::Message(message) => super::screen::result_mark(ui, *message == SENT),
                Phase::Waiting | Phase::Preparing(_) | Phase::Sending(_) => {
                    ui.spinner();
                }
                _ => (),
            }
            ui.label(RichText::new(title).size(24.0).strong().color(INK));
            ui.add_space(12.0);
            if let Phase::Message(message) = &self.phase {
                if *message == UNKNOWN {
                    ui.label(RichText::new("1回分を使いました。もう一度送る前に、大人と印刷待ちを確認してください。").size(17.).color(INK));
                } else if offer_pdf(message) {
                    ui.label(RichText::new("まだ送っていません。").size(18.).strong().color(INK));
                    ui.label(RichText::new("PDF は保存先を決めてから保存します。").size(16.).color(INK));
                    ui.add_space(12.);
                    pdf = action(ui, "PDF を確認", super::screen::SUN, INK);
                }
            }
            if let Phase::Ready(preview) = &self.phase {
                ui.label(
                    RichText::new(format!("{}　A4 横・1枚　今日はあと{}枚", preview.args["printer"].as_str().unwrap_or(""), preview.remaining))
                        .size(17.)
                        .color(INK),
                );
                if preview.doc.layers.get(1).is_some_and(|l| l.name == "とかぺん・かみ") {
                    change = ui.checkbox(&mut self.white, "用紙を白くして印刷").changed();
                }
                preview.paint(ui);
            }
            ui.add_space(14.0);
            if !self.busy() {
                let width = if matches!(self.phase, Phase::Ready(_)) { 304.0 } else { 140.0 };
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
                    back = action(ui, "絵に戻る", Color32::WHITE, INK);
                    if matches!(self.phase, Phase::Ready(_)) {
                        ui.add_space(12.0);
                        confirm = action(ui, "プリント", super::screen::SUN, INK);
                    }
                });
            }
        });
        if pdf {
            if exporter.open_pdf(app, ui.ctx()).is_ok() {
                self.back();
            } else {
                self.phase = Phase::Message("PDF の準備ができませんでした。");
            }
            ui.ctx().request_repaint();
        } else if change {
            self.phase = Phase::Waiting;
            ui.ctx().request_repaint();
        } else if back {
            self.back();
        } else if confirm && !app.printing() {
            self.confirm();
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

pub(super) fn white_stock(doc: &mut Arc<Document>) {
    let d = Arc::make_mut(doc);
    let rect = d.bounds();
    if let Some(surface) = d.layers.get_mut(1).filter(|l| l.name == "とかぺん・かみ").and_then(|l| l.surface_mut()) {
        surface.fill_rect(rect, &[1.; 4]);
    }
}

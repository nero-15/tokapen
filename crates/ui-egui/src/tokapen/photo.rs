//! Transfer only visible pixels. Keep paths, metadata and undo history in the adult tab.
use super::{Scene, State};
use crate::PhotocraftApp;
use photocraft_doc::{Color, ColorMode, Document, Layer, Rect, SampleType, Size};
use std::{sync::Arc, thread};

mod lines;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Photo,
    Coloring,
}

enum Phase {
    Building(thread::JoinHandle<Option<(Document, egui::ColorImage)>>),
    Preview(Box<Document>, egui::TextureHandle),
}

pub(super) struct Job {
    source: Arc<Document>,
    revision: u64,
    size: Size,
    pub(super) mode: Mode,
    phase: Phase,
}

impl Job {
    fn spawn(worker_guard: Arc<()>, source: Arc<Document>, revision: u64, mode: Mode, size: Size) -> std::io::Result<Self> {
        let original = source.clone();
        let worker = thread::Builder::new().spawn(move || {
            let _guard = worker_guard;
            let doc = make_copy(&original, size, mode)?;
            let thumb = photocraft_compose::thumbnail(&doc, 900);
            let image = egui::ColorImage::from_rgba_unmultiplied([thumb.width as usize, thumb.height as usize], &thumb.pixels);
            Some((doc, image))
        })?;
        Ok(Self { source, revision, size, mode, phase: Phase::Building(worker) })
    }

    fn valid(&self, app: &PhotocraftApp) -> bool {
        ready(app) && app.session.active().is_some_and(|s| Arc::ptr_eq(&self.source, &s.doc) && s.revision == self.revision)
    }

    pub(super) fn is_preview(&self) -> bool {
        matches!(self.phase, Phase::Preview(..))
    }

    pub(super) fn texture(&self) -> Option<&egui::TextureHandle> {
        match &self.phase {
            Phase::Preview(_, texture) => Some(texture),
            Phase::Building(_) => None,
        }
    }
}

pub(super) fn ready(app: &PhotocraftApp) -> bool {
    disabled_reason(app).is_none()
}

pub(super) fn disabled_reason(app: &PhotocraftApp) -> Option<&'static str> {
    if app.dialog_open() {
        Some("開いている画面を閉じてください。")
    } else if !crate::jobs_ui::open_tabs(app).is_empty() {
        Some("画像を読み込んでいます。完了までお待ちください。")
    } else if app.session.active().is_none() {
        Some("「写真を開く」で写真を選んでください。")
    } else if app.saving() {
        Some("画像を保存しています。完了までお待ちください。")
    } else if app.live_stroke.is_some() {
        Some("ペンを離してから選んでください。")
    } else {
        placement_reason(app, app.session.active()?.doc.id)
    }
}

// The current layer exists even before the first drag. A drop can also have later pages.
pub(super) fn placement_reason(app: &PhotocraftApp, id: photocraft_doc::DocId) -> Option<&'static str> {
    if app.ui.transform.is_some() && app.transform_preview.as_ref().is_some_and(|preview| preview.doc.id == id) {
        Some("変形を確定するか、取り消してください。")
    } else if app.drop_places.iter().any(|(doc, _)| *doc == id)
        || app.jobs.place.as_ref().is_some_and(|place| place.doc == id)
        || crate::transform_tool::preparing_job_for(app, id).is_some()
        || app.session.job_on(id).is_some_and(|job| job.command == "edit.freeTransform")
    {
        Some("画像を配置・変形中です。完了までお待ちください。")
    } else {
        None
    }
}

#[cfg(test)]
fn copy(source: &Document, size: Size) -> Option<Document> {
    make_copy(source, size, Mode::Photo)
}

pub(super) fn make_copy(source: &Document, size: Size, mode: Mode) -> Option<Document> {
    on_paper(source, size, mode, false)
}

pub(super) fn on_paper(source: &Document, size: Size, mode: Mode, cropped: bool) -> Option<Document> {
    if size.width == 0 || size.height == 0 {
        return None;
    }
    // Trace at a smaller scale to suppress camera noise and give lines a printable width.
    let longest = size.width.max(size.height);
    let (title, limit) = match mode {
        Mode::Photo => ("しゃしん", longest),
        Mode::Coloring => ("ぬりえ", longest.min(1240)),
    };
    let mut doc = Document::with_background(title, size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    doc.resolution_dpi = 300.;
    let mut image = photocraft_compose::thumbnail_buffer(source, limit);
    let (w, h) = (image.rect.width(), image.rect.height());
    if w == 0 || h == 0 {
        return None;
    }
    let (sw, sh) = (source.size.width, source.size.height);
    if sw == 0 || sh == 0 {
        return None;
    }
    let (width, height) = if cropped {
        // The crop already fills the paper. A second contain pass would add
        // white strips when its edges were rounded to whole source pixels.
        (size.width, size.height)
    } else {
        let scale = (size.width as f64 / sw as f64).min(size.height as f64 / sh as f64);
        (((scale * sw as f64).round() as u32).clamp(1, size.width), ((scale * sh as f64).round() as u32).clamp(1, size.height))
    };
    // Flatten onto white before filtering so transparent pixels cannot tint the edges.
    for [r, g, b, a] in &mut image.px {
        *r = 1. + (*r - 1.) * *a;
        *g = 1. + (*g - 1.) * *a;
        *b = 1. + (*b - 1.) * *a;
        *a = 1.;
    }
    if mode == Mode::Coloring {
        lines::trace(&mut image.px, w as usize, h as usize);
    }
    let rect = Rect::from_xywh(((size.width - width) / 2) as i32, ((size.height - height) / 2) as i32, width, height);
    let background = doc.layers.first_mut()?.surface_mut()?;
    // Both buffers are RGBA floats. Quantize directly into the destination tiles,
    // without another full-size float image and a separate 8-bit staging buffer.
    if (w, h) == (width, height) {
        background.write_region_par(rect, image.px.as_flattened());
    } else {
        let pixels = photocraft_algo::seam::resize_bilinear(w as usize, h as usize, 4, image.px.as_flattened(), width as usize, height as usize);
        drop(image);
        background.write_region_par(rect, &pixels);
    }
    doc.layers.push(Layer::raster("おえかき", doc.pixel_format()));
    Some(doc)
}

impl State {
    pub(super) fn start_photo(&mut self, app: &PhotocraftApp, ctx: &egui::Context) {
        if !ready(app) || self.photo_job.is_some() {
            return;
        }
        // Cancellation detaches a running thread. Bound peak memory until that worker exits.
        if Arc::strong_count(&self.photo_worker) > 1 {
            self.adult_menu.status = Some("前の画像を処理中です。少し待ってからもう一度お試しください。");
            return;
        }
        let Some(st) = app.session.active() else { return };
        self.adult_menu.status = None;
        match Job::spawn(self.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Photo, Size::new(3508, 2480)) {
            Ok(job) => self.photo_job = Some(job),
            Err(_) => self.adult_menu.status = Some("コピーできませんでした。もう一度お試しください。"),
        }
        ctx.request_repaint();
    }

    pub(super) fn switch_photo(&mut self, mode: Mode, ctx: &egui::Context) {
        let Some(job) = &self.photo_job else { return };
        if job.mode == mode || !job.is_preview() {
            return;
        }
        // Always start from the adult source, never from the previous conversion.
        self.photo_job = Job::spawn(self.photo_worker.clone(), job.source.clone(), job.revision, mode, job.size).ok();
        if self.photo_job.is_none() {
            self.adult_menu.status = Some("変換できませんでした。もう一度お試しください。");
        }
        ctx.request_repaint();
    }

    pub(super) fn update_photo(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        let Some(job) = &self.photo_job else { return };
        if !matches!(self.scene, Scene::Adult { .. }) {
            self.photo_job = None;
            return;
        }
        if !job.valid(app) {
            self.photo_job = None;
            self.adult_menu.status = Some("画像が変わりました。もう一度選んでください。");
            return;
        }
        let Phase::Building(worker) = &job.phase else { return };
        if !worker.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let Some(mut job) = self.photo_job.take() else { return };
        let Phase::Building(worker) = job.phase else { return };
        let Ok(Some((doc, image))) = worker.join() else {
            self.adult_menu.status = Some("コピーできませんでした。もう一度お試しください。");
            return;
        };
        let texture = ctx.load_texture("tokapen-a4-copy", image, egui::TextureOptions::LINEAR);
        job.phase = Phase::Preview(Box::new(doc), texture);
        self.photo_job = Some(job);
        ctx.request_repaint();
    }

    pub(super) fn register_photo(&mut self, app: &PhotocraftApp, ctx: &egui::Context) {
        let Some(job) = self.photo_job.take() else { return };
        if !matches!(self.scene, Scene::Adult { .. }) || !job.valid(app) {
            self.adult_menu.status = Some("画像が変わりました。もう一度選んでください。");
            return;
        }
        let Phase::Preview(doc, _) = job.phase else { return };
        self.adult_menu.status = Some(if self.album.register(&doc).is_ok() {
            "登録しました。子ども画面の「写真と背景」から選べます。"
        } else {
            "登録できませんでした。保存先と空き容量をご確認ください。"
        });
        ctx.request_repaint();
    }

    pub(super) fn confirm_photo(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        let Some(job) = self.photo_job.take() else { return };
        if !matches!(self.scene, Scene::Adult { .. }) || !job.valid(app) {
            self.adult_menu.status = Some("画像が変わりました。もう一度選んでください。");
            return;
        }
        let Phase::Preview(doc, _) = job.phase else { return };
        self.adult_menu.status = Some("コピーできませんでした。空き容量をご確認ください。");
        if self.adopt_photo(app, *doc, Some(job.source.id)).is_ok() {
            self.adult_menu.status = None;
            self.fullscreen = false;
            app.child_canvas = true;
            ctx.request_repaint();
        }
    }

    // Both the adult preview and the child's album create independent documents.
    pub(super) fn adopt_photo(&mut self, app: &mut PhotocraftApp, doc: Document, source: Option<photocraft_doc::DocId>) -> Result<(), String> {
        let old = app.session.active_index();
        let paper = self.paper;
        let kit = std::mem::take(&mut self.kit);
        let new = app.session.add_document(doc, None);
        if let Some(st) = app.session.active_mut() {
            st.saved_revision = u64::MAX;
        }
        if let Err(error) = self.store.flush(app).and_then(|_| self.resume(app)) {
            app.session.close_and_release(new);
            if let Some(old) = old {
                app.session.set_active(old);
            }
            self.paper = paper;
            self.kit = kit;
            app.sync_views();
            return Err(error);
        }
        // A stale child tab would block gallery reopen under the single-writer rule.
        // A saved gallery original can be reopened even when it was the source.
        // Keep external files, dirty tabs and any untitled source.
        if let Some(index) = app.session.documents().iter().position(|tab| {
            paper.is_some_and(|p| p.matches(tab.source()))
                && !tab.is_dirty()
                && tab.path.as_deref().map_or(Some(tab.doc.id) != source, |path| self.store.contains_art(path))
        }) {
            app.session.close_and_release(index);
            app.sync_views();
        }
        self.replay = Default::default();
        self.fill = None;
        self.error = None;
        self.keys.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests;

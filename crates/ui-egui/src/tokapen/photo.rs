//! Transfer only visible pixels. Keep paths, metadata and undo history in the adult tab.
use super::{Scene, State};
use crate::PhotocraftApp;
use photocraft_doc::{Color, ColorMode, Document, Layer, Rect, SampleType, Size};
use std::{sync::Arc, thread};

pub(super) struct Job {
    source: Arc<Document>,
    revision: u64,
    worker: thread::JoinHandle<Option<Document>>,
}

pub(super) fn ready(app: &PhotocraftApp) -> bool {
    app.session.active().is_some() && !app.dialog_open() && !app.saving() && app.live_stroke.is_none() && crate::jobs_ui::open_tabs(app).is_empty()
}

fn copy(source: &Document, size: Size) -> Option<Document> {
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let mut doc = Document::with_background("しゃしん", size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    doc.resolution_dpi = 300.;
    let mut image = photocraft_compose::thumbnail_buffer(source, size.width.max(size.height));
    let (w, h) = (image.rect.width(), image.rect.height());
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (size.width as f64 / w as f64).min(size.height as f64 / h as f64);
    let width = ((scale * w as f64).round() as u32).clamp(1, size.width);
    let height = ((scale * h as f64).round() as u32).clamp(1, size.height);
    // Flatten onto white before filtering so transparent pixels cannot tint the edges.
    for [r, g, b, a] in &mut image.px {
        *r = 1. + (*r - 1.) * *a;
        *g = 1. + (*g - 1.) * *a;
        *b = 1. + (*b - 1.) * *a;
        *a = 1.;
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
        let Some(st) = app.session.active() else { return };
        let source = st.doc.clone();
        match thread::Builder::new().spawn(move || copy(&source, Size::new(3508, 2480))) {
            Ok(worker) => self.photo_job = Some(Job { source: st.doc.clone(), revision: st.revision, worker }),
            Err(_) => self.adult_menu.status = Some("コピーできませんでした。もう一度お試しください。"),
        }
        ctx.request_repaint();
    }

    pub(super) fn update_photo(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        let Some(job) = &self.photo_job else { return };
        if !matches!(self.scene, Scene::Adult { .. }) {
            self.photo_job = None;
            return;
        }
        if !job.worker.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let Some(job) = self.photo_job.take() else { return };
        if !ready(app) || !app.session.active().is_some_and(|s| Arc::ptr_eq(&job.source, &s.doc) && s.revision == job.revision) {
            self.adult_menu.status = Some("画像が変わりました。もう一度選んでください。");
            return;
        }
        self.adult_menu.status = Some("コピーできませんでした。空き容量をご確認ください。");
        let Ok(Some(doc)) = job.worker.join() else { return };
        let Some(old) = app.session.active_index() else { return };
        let paper = self.paper;
        let kit = std::mem::take(&mut self.kit);
        let new = app.session.add_document(doc, None);
        if let Some(st) = app.session.active_mut() {
            st.saved_revision = u64::MAX;
        }
        if app.session.active_index() != Some(new) || self.store.flush(app).and_then(|_| self.resume(app)).is_err() {
            app.session.close_and_release(new);
            app.session.set_active(old);
            self.paper = paper;
            self.kit = kit;
            return;
        }
        // A stale child tab would block gallery reopen under the single-writer rule.
        // A saved gallery original can be reopened even when it was the source.
        // Keep external files, dirty tabs and any untitled source.
        if let Some(index) = app.session.documents().iter().position(|tab| {
            Some(tab.doc.id) == paper.map(|p| p.doc)
                && !tab.is_dirty()
                && tab.path.as_deref().map_or(tab.doc.id != job.source.id, |path| self.store.contains_art(path))
        }) {
            app.session.close_and_release(index);
            app.sync_views();
        }
        self.error = None;
        self.keys.clear();
        self.fullscreen = false;
        app.child_canvas = true;
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_copy_fits_visible_pixels_and_keeps_ink_separate() {
        let mut src = Document::with_background("source", Size::new(2, 2), ColorMode::Rgb, SampleType::U8, Color::WHITE);
        src.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
        let doc = copy(&src, Size::new(8, 4)).unwrap();
        assert_ne!(src.id, doc.id);
        let bg = doc.layers[0].surface().unwrap();
        assert_eq!(bg.pixel(1, 0), [1.; 4]);
        assert_eq!(bg.pixel(2, 0), [1., 0., 0., 1.]);
        assert_eq!(doc.layers[1].surface().unwrap().pixel(2, 0)[3], 0.);
        assert_eq!(src.layers.len(), 1);
    }

    #[test]
    fn handoff_preserves_adult_edits_and_allows_reopening_the_previous_paper() {
        let root = tempfile::tempdir().unwrap();
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.store = crate::tokapen::store::Store::at(root.path().to_owned());
        app.run("file.new", serde_json::json!({"width":32,"height":32,"background":"white"})).unwrap();
        app.run("layer.new.layer", serde_json::json!({"name":"おえかき"})).unwrap();
        state.resume(&mut app).unwrap();
        state.store.flush(&mut app).unwrap();
        state.store.refresh().unwrap();
        let previous = state.store.entries[0].dir.clone();
        app.child_canvas = false;
        state.scene = Scene::Adult { last_input: 0. };
        app.run("file.new", serde_json::json!({"width":16,"height":16,"background":"white"})).unwrap();
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        let st = app.session.active().unwrap();
        let source = st.doc.clone();
        let doc = copy(&source, Size::new(64, 48));
        let worker = thread::spawn(move || doc);
        while !worker.is_finished() {
            thread::yield_now();
        }
        state.photo_job = Some(Job { source: source.clone(), revision: st.revision, worker });
        let ctx = app.ctx().clone();
        state.update_photo(&mut app, &ctx);
        assert!(app.child_canvas);
        assert!(app.session.active().unwrap().path.is_some());
        state.store.open(&mut app, &previous).unwrap();
        assert!(app.session.documents().iter().any(|tab| tab.doc.id == source.id && tab.is_dirty()));
    }

    #[test]
    fn copying_the_current_child_paper_releases_only_a_clean_gallery_source() {
        for (dirty, external) in [(false, false), (true, false), (false, true)] {
            let root = tempfile::tempdir().unwrap();
            let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
            app.enable_tokapen();
            let mut state = app.tokapen.take().unwrap();
            state.store = crate::tokapen::store::Store::at(root.path().join("art"));
            app.run("file.new", serde_json::json!({"width":32,"height":32,"background":"white"})).unwrap();
            app.run("layer.new.layer", serde_json::json!({"name":"おえかき"})).unwrap();
            state.resume(&mut app).unwrap();
            state.store.flush(&mut app).unwrap();
            state.store.refresh().unwrap();
            let previous = state.store.entries[0].dir.clone();
            app.child_canvas = false;
            state.scene = Scene::Adult { last_input: 0. };
            if dirty {
                app.run("layer.new.layer", serde_json::json!({})).unwrap();
            }
            if external {
                app.session.saved_to(root.path().join("adult.pcraft").to_str().unwrap().to_owned());
            }
            let st = app.session.active().unwrap();
            let source = st.doc.clone();
            let doc = copy(&source, Size::new(64, 48));
            let worker = thread::spawn(move || doc);
            while !worker.is_finished() {
                thread::yield_now();
            }
            state.photo_job = Some(Job { source: source.clone(), revision: st.revision, worker });
            let ctx = app.ctx().clone();
            state.update_photo(&mut app, &ctx);
            assert!(app.child_canvas);
            assert_ne!(app.session.active().unwrap().doc.id, source.id);
            assert_eq!(app.session.documents().iter().any(|tab| tab.doc.id == source.id), dirty || external);
            if !dirty {
                state.store.open(&mut app, &previous).unwrap();
                assert_eq!(app.session.active().unwrap().doc.size.width, 32);
            }
        }
    }

    #[test]
    fn local_png_edit_is_flattened_into_a_new_drawing_without_overwriting_the_original() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("fixture.png");
        let mut source = Document::with_background("test", Size::new(8, 4), ColorMode::Rgb, SampleType::U8, Color::WHITE);
        source.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
        let bytes = photocraft_io::export(&source, "p.png", &Default::default()).unwrap().bytes;
        std::fs::write(&path, &bytes).unwrap();
        let services = crate::Services {
            import: Some(Box::new(|name, bytes, opts| {
                photocraft_io::import_with_options(name, bytes, opts).map(|result| (result.document, result.warnings)).map_err(|error| error.to_string())
            })),
            ..Default::default()
        };
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), services);
        app.open_file(path.to_str().unwrap(), &bytes).unwrap();
        let ctx = app.ctx().clone();
        crate::menus::invoke(&mut app, &ctx, "image.imageRotation.90cw", serde_json::json!({})).unwrap();
        let doc = copy(&app.session.active().unwrap().doc, Size::new(16, 8)).unwrap();
        assert_eq!(doc.layers[0].surface().unwrap().pixel(9, 0), [1., 0., 0., 1.]);
        assert_eq!(doc.layers[0].surface().unwrap().pixel(10, 0), [1.; 4]);
        app.session.add_document(doc, None);
        app.run("paint.stroke", serde_json::json!({"points":[[8,1,1],[8,6,1]],"size":2,"color":"#0000ff"})).unwrap();
        let mut store = crate::tokapen::store::Store::at(root.path().join("art"));
        store.flush(&mut app).unwrap();
        store.refresh().unwrap();
        let dir = store.entries[0].dir.clone();
        drop(app);
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        store.open(&mut app, &dir).unwrap();
        let reopened = &app.session.active().unwrap().doc;
        assert_eq!(reopened.layers[0].surface().unwrap().pixel(9, 0), [1., 0., 0., 1.]);
        assert!(reopened.layers[1].surface().unwrap().pixel(8, 3)[3] > 0.);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}

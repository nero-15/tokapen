//! One selected artwork at a time. No editor tabs or save-all commands are involved.
use super::*;
use crate::tokapen::{book, gallery, store::Store};
use std::sync::atomic::{AtomicBool, Ordering};

type BookPdf = Arc<dyn Fn(&AtomicBool) -> Outcome<Vec<u8>> + Send + Sync>;
type Receipt = Option<Outcome<String>>;

fn retryable(status: &Receipt) -> bool {
    !matches!(status, Some(Ok(_) | Err(files::CHECK)))
}

struct Queue {
    target: Target,
    cancel: Arc<AtomicBool>,
    next: usize,
    worker: Option<JoinHandle<Receipt>>,
}

pub(super) struct Batch {
    paths: Vec<PathBuf>,
    thumbs: Vec<Option<egui::TextureHandle>>,
    pdf: BookPdf,
    count: usize,
    kind: Kind,
    panel: Panel,
    results: Vec<Receipt>,
    queue: Option<Queue>,
    message: Option<&'static str>,
}

impl Batch {
    pub(super) fn book(count: usize, pdf: BookPdf) -> Self {
        Self { paths: vec![], thumbs: vec![], pdf, count, kind: Kind::Pdf, panel: Panel::new(), results: vec![], queue: None, message: None }
    }
    pub(super) fn new(paths: Vec<PathBuf>, ctx: &Context) -> Result<Self, String> {
        let root = crate::tokapen::data_dir().ok_or(FAILED)?;
        Self::gallery(paths, &root, ctx).map_err(String::from)
    }

    fn gallery(paths: Vec<PathBuf>, root: &Path, ctx: &Context) -> Outcome<Self> {
        let pdf = book::gallery_pdf(root, &paths)?;
        let thumbs = paths
            .iter()
            .map(|path| if path.symlink_metadata().is_ok_and(|m| m.is_dir()) { gallery::thumbnail(ctx, &path.join("thumb.png")) } else { None })
            .collect();
        let count = paths.len();
        Ok(Self { thumbs, paths, kind: Kind::Png, ..Self::book(count, Arc::new(pdf)) })
    }
    pub(super) fn typing(&self) -> bool {
        !self.panel.locked() && !self.busy()
    }
    pub(super) fn busy(&self) -> bool {
        self.queue.is_some()
    }
    pub(super) fn back(&mut self) -> bool {
        if let Some(queue) = &self.queue {
            queue.cancel.store(true, Ordering::Release);
            return false;
        }
        !self.panel.back()
    }
    fn start(&mut self, target: Target) {
        if self.busy() {
            return;
        }
        self.results.resize(if self.kind == Kind::Pdf { 1 } else { self.count }, None);
        self.message = None;
        self.queue = Some(Queue { target, cancel: Arc::default(), next: 0, worker: None });
        self.poll();
    }
    fn poll(&mut self) {
        let Some(queue) = &mut self.queue else { return };
        if queue.worker.as_ref().is_some_and(|w| !w.is_finished()) {
            return;
        }
        if let Some(worker) = queue.worker.take() {
            self.results[queue.next] = worker.join().unwrap_or(Some(Err(files::CHECK)));
            queue.next += 1;
        }
        if queue.cancel.load(Ordering::Acquire) {
            self.queue = None;
            self.message = Some("中止しました。保存したファイルは残ります。");
            return;
        }
        let Some(index) = (queue.next..self.results.len()).find(|&i| retryable(&self.results[i])) else {
            self.queue = None;
            return;
        };
        queue.next = index;
        let mut dest = queue.target.clone();
        let kind = self.kind;
        let path = self.paths.get(index).cloned();
        let pdf = self.pdf.clone();
        let stop = queue.cancel.clone();
        let worker = Builder::new().name("tokapen-batch".into()).spawn(move || {
            if stop.load(Ordering::Acquire) {
                return None;
            }
            let bytes = if kind == Kind::Pdf {
                pdf(&stop)
            } else {
                dest.base.push_str(&format!("-{:03}", index + 1));
                path.as_deref().ok_or(FAILED).and_then(|p| encode_saved(p, kind))
            };
            if stop.load(Ordering::Acquire) {
                return None;
            }
            Some(bytes.and_then(|bytes| {
                let name = dest.publish(kind, &bytes, photocraft_format::write_export_noreplace)?;
                Ok(format!("{}　{}", dest.label(), name))
            }))
        });
        match worker {
            Ok(worker) => queue.worker = Some(worker),
            Err(_) => {
                self.message = Some(FAILED);
                self.queue = None;
            }
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, remembered: &mut Option<Grant>) -> bool {
        if self.panel.locked() {
            self.panel.prompt(ui, remembered, self.kind);
            return false;
        }
        let mut back = false;
        let mut save = false;
        egui::ScrollArea::vertical().id_salt("tokapen-batch").show(ui, |ui| {
            heading(ui, &format!("まとめて書き出す　{}点", self.count));
            ui.add_space(8.);
            if self.results.is_empty() && !self.paths.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for kind in FORMATS {
                        let title = if kind == Kind::Pdf { "1冊の PDF" } else { kind.label() };
                        if option(ui, title, self.kind == kind) {
                            self.kind = kind;
                        }
                    }
                });
            }
            if self.kind == Kind::Pdf {
                ui.label(format!("A4 横・全体を入れる　{}ページを1冊の PDF に保存します。", self.count));
            } else {
                ui.label(format!("{}　1点ずつ原寸で保存。選んだ順に -001、-002 と番号をつけます。", self.kind.label()));
            }
            if let Some(msg) = self.message {
                ui.label(msg);
            }
            if !self.results.is_empty() {
                let count = self.results.iter().filter(|r| matches!(r, Some(Ok(_)))).count();
                let failures = self.results.iter().filter(|r| matches!(r, Some(Err(_)))).count();
                ui.label(format!("保存済み {count}　要確認 {failures}　未完了 {}", self.results.len() - count - failures));
                if self.kind == Kind::Pdf {
                    receipt(ui, &self.results[0]);
                }
            }
            if !self.thumbs.is_empty() {
                egui::ScrollArea::vertical().id_salt("selection").max_height(188.).show(ui, |ui| {
                    for (index, thumb) in self.thumbs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{:03}", index + 1));
                            if let Some(tex) = thumb {
                                ui.add(egui::Image::new((tex.id(), tex.size_vec2())).max_size(vec2(100., 54.)));
                            } else {
                                ui.label("見本なし");
                            }
                            if self.kind != Kind::Pdf {
                                if let Some(result) = self.results.get(index) {
                                    receipt(ui, result);
                                } else {
                                    ui.label(format!("{}-{:03}.{}", self.panel.name, index + 1, self.kind.ext()));
                                }
                            }
                        });
                    }
                });
            }
            if self.busy() {
                ui.spinner();
                if action(ui, "中止", false, 130.) {
                    self.back();
                }
                return;
            }
            let can_write = self.results.is_empty() || self.results.iter().any(retryable);
            if can_write {
                self.panel.fields(ui, self.kind, remembered);
            }
            ui.add_space(8.);
            ui.horizontal_wrapped(|ui| {
                back = action(ui, "戻る", false, 112.);
                if can_write && !self.panel.locked() {
                    let caption = if !self.results.is_empty() {
                        "失敗・未処理だけ再試行"
                    } else if self.kind == Kind::Pdf {
                        "1冊の PDF を保存"
                    } else {
                        "個別の画像を保存"
                    };
                    save = action(ui, caption, true, 232.);
                }
            });
        });
        if self.busy() {
            self.poll();
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        } else if save {
            match crate::tokapen::data_dir().ok_or(FAILED).and_then(|root| self.panel.target(&root.join("exports"))) {
                Ok(target) => self.start(target),
                Err(e) => self.message = Some(e),
            }
            ui.ctx().request_repaint();
        }
        back
    }
}

fn receipt(ui: &mut Ui, result: &Receipt) {
    match result {
        Some(Ok(name)) => ui.label(format!("保存済み　{name}")),
        Some(Err(files::CHECK)) => ui.label(files::CHECK),
        Some(Err(err)) => ui.label(format!("失敗　{err}")),
        None => ui.label("未完了"),
    };
}

fn encode_saved(path: &Path, kind: Kind) -> Outcome<Vec<u8>> {
    let root = path.parent().filter(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir())).ok_or(FAILED)?;
    let doc = Store::at(root.to_owned()).snapshot(path).map_err(|_| FAILED)?;
    image::encode(render(&doc)?, kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_selected_artworks_are_copied_in_order_with_recovery() {
        let root = tempfile::tempdir().unwrap();
        let art = root.path().join("art");
        let paths: Vec<_> = ["3-000", "1-000", "2-000", "4-000"].iter().map(|name| art.join(name)).collect();
        let bytes = photocraft_format::save_to_bytes(&super::super::tests::drawing(), &Default::default()).unwrap();
        for path in &paths {
            fs::create_dir_all(path).unwrap();
            fs::write(path.join("art.pcraft"), &bytes).unwrap();
        }
        fs::write(paths[1].join("art.pcraft"), b"bad").unwrap();
        let exports = root.path().join("exports");
        let target = Target::new(exports.clone(), "作品".into());
        let mut batch = Batch::gallery(paths[..3].to_vec(), root.path(), &Context::default()).unwrap();
        let run = |b: &mut Batch| {
            b.start(target.clone());
            while b.busy() {
                b.poll();
                std::thread::yield_now();
            }
        };
        run(&mut batch);
        assert_eq!(batch.results[0], Some(Ok("tokapen の書き出し　作品-001.png".into())));
        assert!(matches!(batch.results[1], Some(Err(_))));
        assert_eq!(batch.results[2], Some(Ok("tokapen の書き出し　作品-003.png".into())));
        assert_eq!(fs::read_dir(&exports).unwrap().count(), 2);
        fs::write(paths[1].join("art.pcraft"), &bytes).unwrap();
        run(&mut batch);
        assert_eq!(batch.results[1], Some(Ok("tokapen の書き出し　作品-002.png".into())));
        assert_eq!(fs::read_dir(&exports).unwrap().count(), 3);
        for path in &paths {
            assert_eq!(fs::read(path.join("art.pcraft")).unwrap(), bytes);
        }
        assert!(Batch::gallery(vec![], root.path(), &Context::default()).is_err());
        assert!(Batch::gallery(vec![root.path().join("1-000")], root.path(), &Context::default()).is_err());
    }

    #[test]
    fn stopping_after_the_first_copy_keeps_pending_entries_for_retry() {
        let temp = tempfile::tempdir().unwrap();
        let files = temp.path().join("exports");
        let paths: Vec<_> = ["9-000", "4-000"].iter().map(|id| temp.path().join("art").join(id)).collect();
        for (index, path) in paths.iter().enumerate() {
            let mut doc = super::super::tests::drawing();
            if index == 1 {
                doc.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[0., 0., 1., 1.]);
            }
            fs::create_dir_all(path).unwrap();
            fs::write(path.join("art.pcraft"), photocraft_format::save_to_bytes(&doc, &Default::default()).unwrap()).unwrap();
        }
        fs::create_dir(&files).unwrap();
        let previous = files.join("test-001.png");
        fs::write(&previous, b"previous").unwrap();
        let mut batch = Batch::gallery(paths, temp.path(), &Context::default()).unwrap();
        let target = Target::new(files.clone(), "test".into());
        batch.start(target.clone());
        while !batch.queue.as_ref().unwrap().worker.as_ref().unwrap().is_finished() {
            std::thread::yield_now();
        }
        assert!(!batch.back());
        batch.poll();
        assert!(!batch.busy());
        assert!(matches!(batch.results.as_slice(), [Some(Ok(_)), None]));
        assert!(!files.join("test-002.png").exists());
        batch.start(target);
        while batch.busy() {
            batch.poll();
            std::thread::yield_now();
        }
        assert_eq!(fs::read(&previous).unwrap(), b"previous");
        assert_eq!(fs::read_dir(&files).unwrap().count(), 3);
        for (name, color) in [("test-001-001.png", [255, 0, 0]), ("test-002.png", [0, 0, 255])] {
            let png = ::image::load_from_memory(&fs::read(files.join(name)).unwrap()).unwrap().to_rgb8();
            assert_eq!(png.get_pixel(0, 0).0, color);
        }
    }

    #[test]
    fn a_complete_gallery_pdf_keeps_selection_order_without_touching_an_unsaved_tab() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.session.add_document(super::super::tests::drawing(), None);
        let active = app.session.active().unwrap().doc.clone();
        let paths: Vec<_> = ["9-000", "1-000"].iter().map(|id| temp.path().join("art").join(id)).collect();
        for (path, color) in paths.iter().zip([[0., 0., 1., 1.], [1., 0., 0., 1.]]) {
            let mut doc = super::super::tests::drawing();
            let rect = doc.bounds();
            doc.layers[0].surface_mut().unwrap().fill_rect(rect, &color);
            fs::create_dir_all(path).unwrap();
            fs::write(path.join("art.pcraft"), photocraft_format::save_to_bytes(&doc, &Default::default()).unwrap()).unwrap();
        }
        let mut batch = Batch::gallery(paths, temp.path(), app.ctx()).unwrap();
        batch.kind = Kind::Pdf;
        let exports = temp.path().join("exports");
        batch.start(Target::new(exports.clone(), "作品集".into()));
        while batch.busy() {
            batch.poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let bytes = fs::read(exports.join("作品集.pdf")).unwrap();
        let opts = photocraft_io::ImportOptions { pdf_dpi: 36., ..Default::default() };
        let pdf = photocraft_io::import_with_options("test.pdf", &bytes, &opts).unwrap().document;
        assert_eq!(pdf.artboards().len(), 2);
        let raster = photocraft_compose::flatten(&pdf);
        let w = pdf.size.width as usize;
        let sample = |x: usize| raster.px[(pdf.size.height as usize / 2) * w + x];
        assert!(sample(w / 4)[2] > 0.95 && sample(w / 4)[0] < 0.05);
        assert!(sample(w * 3 / 4)[0] > 0.95 && sample(w * 3 / 4)[2] < 0.05);
        assert_eq!(fs::read_dir(&exports).unwrap().count(), 1);
        let current = app.session.active().unwrap();
        assert!(current.path.is_none() && Arc::ptr_eq(&current.doc, &active));
    }

    #[test]
    fn cancellation_before_publication_never_writes_a_partial_book() {
        let tmp = tempfile::tempdir().unwrap();
        let mut book = Batch::book(
            2,
            Arc::new(|flag| {
                flag.store(true, Ordering::Release);
                Ok(b"stopped".to_vec())
            }),
        );
        book.start(Target::new(tmp.path().join("exports"), "本".into()));
        while book.busy() {
            book.poll();
            std::thread::yield_now();
        }
        assert_eq!(book.results, [None]);
        assert!(!tmp.path().join("exports").exists());
        assert!(!retryable(&Some(Err(files::CHECK))));
    }
}

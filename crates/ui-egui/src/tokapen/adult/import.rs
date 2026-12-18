//! Local photo selection lives only inside an authenticated adult session.
//! OS callbacks carry no authority to register a picture. Only this screen
//! may publish a prepared copy, after another adult confirmation.
mod load;
mod read;
mod view;
pub(super) use view::show;
#[cfg(test)]
mod tests;

use super::super::album::{Album, files};
use crate::PhotocraftApp;
use craft::host::{PickRequest, Picked};
use egui::{Context, TextureHandle};
use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};

#[derive(Clone, Copy)]
enum Source {
    Files,
    Folder,
}

struct Row {
    number: usize,
    source: load::Snapshot,
    texture: TextureHandle,
    selected: bool,
}

#[derive(Default)]
pub(super) struct Import {
    picker: Option<(Source, Receiver<Vec<PathBuf>>)>,
    scan: Option<JoinHandle<io::Result<load::Batch>>>,
    saving: Option<JoinHandle<io::Result<Option<files::Prepared>>>>,
    stop: Arc<AtomicBool>,
    rows: Vec<Row>,
    queue: VecDeque<Row>,
    counts: load::Counts,
    replace: Option<Source>,
    started: bool,
    leave: bool,
    message: Option<&'static str>,
    pub(super) from_album: bool,
}

impl Drop for Import {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Import {
    pub(super) fn is_picking(&self) -> bool {
        self.picker.is_some()
    }

    fn pick(&mut self, app: &mut PhotocraftApp, source: Source) {
        let request = match source {
            Source::Files => PickRequest::open_many("file").filter("JPEG・PNG", &["jpg", "jpeg", "png"]).title("アルバムに追加する写真を選択".to_owned()),
            Source::Folder => PickRequest::folder("folder").title("写真のあるフォルダを選択".to_owned()),
        };
        // Replacing/closing the screen drops this particular receiver. A late
        // callback cannot reach another adult session or the child's workspace.
        let (tx, rx) = mpsc::channel();
        let result = app.ask_file(request, move |_, picked| {
            if let Picked::Paths(paths) = picked {
                let _ = tx.send(paths);
            }
            Ok(serde_json::Value::Null)
        });
        if result.is_ok() {
            self.picker = Some((source, rx));
        } else {
            self.message = Some("選択画面を開けませんでした。もう一度お試しください。");
        }
    }

    fn poll_picker(&mut self, guard: &Arc<()>) {
        let Some((source, rx)) = self.picker.as_ref() else { return };
        let paths = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.picker = None;
                self.leave = self.rows.is_empty();
                self.message = Some("写真を選びませんでした。");
                return;
            }
            Ok(paths) => paths,
        };
        let source = *source;
        self.picker = None;
        // Drop the old selection only once the OS has answered successfully.
        self.rows.clear();
        self.counts = load::Counts::default();
        self.started = false;
        self.message = None;
        let cancel = Arc::clone(&self.stop);
        let worker = Arc::clone(guard);
        match Builder::new().spawn(move || {
            let _worker = worker;
            load::scan(source, paths, &cancel)
        }) {
            Ok(handle) => self.scan = Some(handle),
            Err(_) => self.message = Some("読み込みを始められませんでした。"),
        }
    }

    fn review(&mut self, batch: load::Batch, ctx: &Context) {
        self.counts = batch.counts;
        self.rows = batch
            .items
            .into_iter()
            .enumerate()
            .map(|(index, (source, image))| Row {
                number: index + 1,
                texture: ctx.load_texture("album-review", image, egui::TextureOptions::LINEAR),
                selected: false,
                source,
            })
            .collect();
        if self.rows.is_empty() {
            self.leave = self.counts.excluded == 0 && self.counts.unreadable == 0;
            self.message = Some("追加できる写真がありません。JPEG または PNG を選んでください。");
        }
    }

    fn selected(&self) -> usize {
        self.rows.iter().filter(|row| row.selected).count()
    }

    fn confirm(&mut self) {
        // Unchecked files and textures are discarded here, before the first write.
        self.queue = self.rows.drain(..).filter(|row| row.selected).collect();
        self.started = true;
        self.message = None;
    }

    fn start_one(&mut self, album: &Album, guard: &Arc<()>) {
        let Some(next) = self.queue.front() else { return };
        let source = Arc::clone(&next.source);
        let worker = Arc::clone(guard);
        let root = album.root.clone();
        match Builder::new().spawn(move || {
            let _worker = worker;
            let prepared = load::prepare(&source, 3508, 2480)?;
            Ok(if prepared.exists_in(&root)? { None } else { Some(prepared) })
        }) {
            Ok(handle) => self.saving = Some(handle),
            Err(_) => {
                self.rows.extend(self.queue.drain(..));
                self.message = Some("追加を始められませんでした。");
            }
        }
    }

    fn finish_one(&mut self, album: &mut Album, prepared: io::Result<Option<files::Prepared>>) {
        let Some(row) = self.queue.pop_front() else { return };
        match prepared.and_then(|p| p.map(|p| p.publish(&album.root)).transpose()) {
            Ok(Some(_)) => {
                album.reset();
                self.counts.added += 1;
            }
            Ok(None) => self.counts.duplicates += 1,
            Err(_) => self.rows.push(row), // Keep only failures checked for an explicit retry.
        }
        if self.queue.is_empty() {
            self.message = Some(if self.rows.is_empty() {
                "確認した写真の処理が終わりました。"
            } else {
                "追加できなかった写真だけを表示しています。空き容量と保存先の権限を確認してください。"
            });
        }
    }

    fn poll(&mut self, album: &mut Album, ctx: &Context, guard: &Arc<()>) {
        self.poll_picker(guard);
        if self.scan.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(scan) = self.scan.take()
        {
            match scan.join() {
                Ok(Ok(batch)) => self.review(batch, ctx),
                _ => {
                    self.leave = true;
                    self.message = Some("フォルダを読めませんでした。場所と権限を確認してください。");
                }
            }
        }
        if self.saving.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(write) = self.saving.take()
        {
            self.finish_one(album, write.join().unwrap_or_else(|_| Err(io::ErrorKind::Other.into())));
        }
        if !self.queue.is_empty() && self.saving.is_none() {
            self.start_one(album, guard);
        }
        if self.busy() || Arc::strong_count(guard) > 1 {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    fn busy(&self) -> bool {
        self.picker.is_some() || self.scan.is_some() || !self.queue.is_empty()
    }

    fn stop_processing(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Arc::default();
        self.scan = None;
        self.saving = None;
        self.queue.clear();
        self.rows.clear();
        self.message = Some("中止しました。追加が終わった写真だけアルバムに残ります。");
    }
}

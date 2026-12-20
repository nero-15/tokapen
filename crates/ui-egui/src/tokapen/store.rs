//! One local folder per drawing. Publish the editable document atomically before
//! announcing a successful save. The gallery never needs to decode full drawings.
mod clock;
mod files;
#[cfg(test)]
mod tests;

use crate::PhotocraftApp;
use clock::Clock;
use photocraft_doc::DocId;
use std::path::{Path, PathBuf};
use std::time::Duration;

const SAVE_ERROR: &str = "ほぞん できなかったよ。おとなを よんでね";
const OPEN_ERROR: &str = "ひらけなかったよ。おとなを よんでね";
const MAIN: &str = "art.pcraft";

pub(super) struct Entry {
    pub dir: PathBuf,
    pub title: String,
    pub created_ms: i64,
    pub star: bool,
    pub preview: Option<egui::TextureHandle>,
    pub tried: bool,
    pub modified_ms: Option<i64>,
}

pub(super) struct Store {
    root: PathBuf,
    pub entries: Vec<Entry>,
    pub page: usize,
    pub shelf: super::gallery::Shelf,
    clock: Clock,
    // A tracked source is unique per tab even when different drawings reuse a DocId.
    owner: Option<u64>,
    // Last bytes actually read or published, including an uncommitted stroke.
    saved: Option<(PathBuf, blake3::Hash)>,
    // A live preview or a main file installed before a late publication failure.
    checkpoint: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self::at(super::data_dir().map(|dir| dir.join("art")).unwrap_or_default())
    }
}

impl Store {
    pub(super) fn at(root: PathBuf) -> Self {
        Self { root, entries: Vec::new(), page: 0, shelf: Default::default(), clock: Clock::default(), owner: None, saved: None, checkpoint: false }
    }

    pub fn has_art(&self) -> bool {
        !self.entries.is_empty()
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        if !self.root.is_absolute() {
            return Err(SAVE_ERROR.into());
        }
        self.page = 0;
        self.entries = files::list(&self.root).map_err(|_| OPEN_ERROR)?;
        Ok(())
    }

    pub(super) fn annotate(&mut self, index: usize, title: String, star: bool) -> Result<(), String> {
        let entry = self.entries.get_mut(index).ok_or(OPEN_ERROR)?;
        let title = title.trim();
        if title.chars().any(char::is_control) || title.chars().count() > 32 {
            return Err(SAVE_ERROR.into());
        }
        let _guard = files::lock(&self.root, &entry.dir).map_err(|_| SAVE_ERROR)?;
        files::annotate(entry, title, star).map_err(|_| SAVE_ERROR.into())
    }

    fn track(&mut self, source: u64) {
        if self.owner != Some(source) {
            self.clock = Clock::default();
            self.owner = Some(source);
            self.saved = None;
            self.checkpoint = false;
        }
    }

    pub fn tick(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        let Some(active) = app.session.active_tracked() else { return Ok(()) };
        self.track(active.source());
        let live = app.session.active_index().is_some_and(|i| crate::canvas::strokes::live_stroke(app, i).is_some());
        if !active.is_dirty() && !live && !self.checkpoint {
            self.clock = Clock::default();
            return Ok(());
        }
        let now = ctx.input(|i| i.time);
        let revision = active.revision;
        let remaining = self.clock.wait_for_input(now, revision, live, ctx.input(|i| i.pointer.primary_pressed()));
        if remaining > 0. {
            ctx.request_repaint_after(Duration::from_secs_f64(remaining));
            return Ok(());
        }
        self.clock = Clock::default();
        let result = self.flush(app);
        if live || result.is_err() {
            let delay = self.clock.wait(now, revision, live);
            ctx.request_repaint_after(Duration::from_secs_f64(delay));
        }
        result
    }

    pub fn flush(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.flush_with(app, files::publish)
    }

    // Compare and publish under the same lock. A timestamp alone can miss a second
    // save on coarse filesystems. A missing or unsafe file is an error, not a conflict.
    fn destination(&self, app: &PhotocraftApp, id: DocId) -> Result<(PathBuf, Option<std::fs::File>), String> {
        let existing = if self.checkpoint {
            // The last checkpoint may already have forked. The session's path still
            // identifies the pre-gesture drawing until the pen comes up.
            Some(self.saved.as_ref().ok_or(SAVE_ERROR)?.0.as_path())
        } else {
            match app.session.active().and_then(|st| st.path.as_deref()).map(Path::new) {
                // Studio Save As may leave the child tab pointing outside the gallery.
                // Allocate a new gallery folder without touching the external document.
                Some(path) if !path.starts_with(&self.root) => None,
                Some(path) => Some(path.parent().filter(|dir| path == dir.join(MAIN)).ok_or(SAVE_ERROR)?),
                None => None,
            }
        };
        if let Some(dir) = existing {
            let guard = files::lock(&self.root, dir).map_err(|_| SAVE_ERROR)?;
            let path = dir.join(MAIN);
            let bytes = files::current(dir).map_err(|_| SAVE_ERROR)?;
            if !app.changed_on_disk(id, path.to_str().ok_or(SAVE_ERROR)?) && self.matches(dir, &bytes) {
                return Ok((dir.to_owned(), Some(guard)));
            }
        }
        // A newly allocated folder is private until publish installs the main file.
        let dir = files::allocate(&self.root).map_err(|_| SAVE_ERROR)?;
        if !files::inside(&self.root, &dir) {
            return Err(SAVE_ERROR.into());
        }
        Ok((dir, None))
    }

    fn matches(&self, dir: &Path, bytes: &[u8]) -> bool {
        self.saved.as_ref().is_some_and(|(saved_dir, hash)| dir == saved_dir && blake3::hash(bytes) == *hash)
    }

    fn flush_with(&mut self, app: &mut PhotocraftApp, publish: impl FnOnce(&Path, &[u8]) -> std::io::Result<()>) -> Result<(), String> {
        if !self.root.is_absolute() {
            return Err(SAVE_ERROR.into());
        }
        let Some(index) = app.session.active_index() else { return Ok(()) };
        let active = app.session.active_tracked().ok_or(SAVE_ERROR)?;
        let id = active.doc.id;
        self.track(active.source());
        let live = crate::canvas::strokes::live_stroke(app, index).is_some();
        if !active.is_dirty() && !live && !self.checkpoint {
            return Ok(());
        }
        let mut options = app.save_settings().io_options();
        let doc = if live {
            // The committed revision does not yet include the on-screen stroke.
            options.pcraft_cache = None;
            crate::canvas::display_doc(app, index).0
        } else {
            active.doc.clone()
        };
        let exported = photocraft_io::export(&doc, MAIN, &options).map_err(|_| SAVE_ERROR)?;
        let hash = blake3::hash(&exported.bytes);
        let (dir, guard) = self.destination(app, id)?;
        let path = dir.join(MAIN);
        let name = path.to_str().ok_or(SAVE_ERROR)?;
        if publish(&dir, &exported.bytes).is_err() {
            if guard.is_none() && !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                self.cleanup_unpublished(&dir);
                return Err(SAVE_ERROR.into());
            }
            // The main file can land before a thumbnail, metadata or durability
            // failure. Retry in place only if the installed bytes are ours.
            let _guard = match guard {
                Some(held) => held,
                None => files::lock(&self.root, &dir).map_err(|_| SAVE_ERROR)?,
            };
            if files::current(&dir).is_ok_and(|bytes| bytes == exported.bytes) {
                self.saved = Some((dir, hash));
                self.checkpoint = true;
                app.remember_stamp(id, name);
            }
            return Err(SAVE_ERROR.into());
        }
        self.saved = Some((dir, hash));
        self.checkpoint = live;
        if !live {
            app.session.saved_to(name.to_owned());
        }
        app.remember_stamp(id, name);
        self.clock = Clock::default();
        Ok(())
    }

    pub fn before_clear(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        if !self.root.is_absolute() {
            return Err(SAVE_ERROR.into());
        }
        self.flush(app)?;
        let Some(name) = app.session.active().and_then(|st| st.path.as_deref()) else {
            return Ok(());
        };
        let path = Path::new(name);
        let dir = path.parent().filter(|dir| files::inside(&self.root, dir)).ok_or(SAVE_ERROR)?;
        if path != dir.join(MAIN) || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(SAVE_ERROR.into());
        }
        let _guard = files::lock(&self.root, dir).map_err(|_| SAVE_ERROR)?;
        let bytes = files::current(dir).map_err(|_| SAVE_ERROR)?;
        if !self.matches(dir, &bytes) {
            return Err("別の画面で更新されました。作品一覧から開き直してください。".into());
        }
        files::rotate(dir, &bytes).map_err(|_| SAVE_ERROR.into())
    }

    pub(super) fn contains_art(&self, name: &str) -> bool {
        let path = Path::new(name);
        path.parent().is_some_and(|dir| path == dir.join(MAIN) && files::inside(&self.root, dir) && path.is_file())
    }

    /// True only when a different drawing was loaded.
    pub fn open(&mut self, app: &mut PhotocraftApp, dir: &Path) -> Result<bool, String> {
        if !self.root.is_absolute() {
            return Err(SAVE_ERROR.into());
        }
        if !files::inside(&self.root, dir) {
            return Err(OPEN_ERROR.into());
        }
        self.flush(app)?;
        let path = dir.join(MAIN);
        let name = path.to_str().ok_or(OPEN_ERROR)?;
        let current = app.session.active().is_some_and(|st| st.path.as_deref() == Some(name));
        // An adult may be editing this drawing in a different tab. Loading its
        // on-disk version here would give two writers the same autosave path.
        if !current && app.session.documents().iter().any(|st| st.path.as_deref().is_some_and(|p| photocraft_engine::file_cmds::same_file(p, name))) {
            return Err(OPEN_ERROR.into());
        }
        let _guard = files::lock(&self.root, dir).map_err(|_| OPEN_ERROR)?;
        if current && (self.checkpoint || files::current(dir).is_ok_and(|bytes| self.matches(dir, &bytes))) {
            return Ok(false);
        }
        // Decode before replacing the active tab. Failed recovery leaves the drawing intact.
        let (doc, hash) = files::restore(dir).map_err(|_| OPEN_ERROR)?;
        if let Some(index) = app.session.active_index() {
            app.session.close_and_release(index);
        }
        app.session.add_document(doc, Some(name.to_owned()));
        let active = app.session.active_tracked().ok_or(OPEN_ERROR)?;
        self.track(active.source());
        self.saved = Some((dir.to_owned(), hash));
        app.remember_stamp(active.doc.id, name);
        drop(_guard);
        app.sync_views();
        Ok(true)
    }
}

impl Store {
    /// Recovery is read-only at the source. In particular, never rotate its
    /// backups, change its permissions or repoint the active document here.
    pub(super) fn rescue(&mut self, dir: &Path) -> Result<(), String> {
        self.rescue_with(dir, photocraft_format::read_file, files::publish)
    }

    fn rescue_with(
        &mut self,
        dir: &Path,
        read: impl Fn(&Path) -> std::io::Result<Vec<u8>>,
        publish: impl FnOnce(&Path, &[u8]) -> std::io::Result<()>,
    ) -> Result<(), String> {
        const READ: &str = "読み取れないファイルがあります。元の作品は変更していません。";
        const WRITE: &str = "救出先に保存できません。空き容量をご確認ください。";
        if !self.root.is_absolute() || !self.root.symlink_metadata().is_ok_and(|m| m.is_dir()) || !files::inside(&self.root, dir) {
            return Err(READ.into());
        }
        let (_, _, mut doc) = files::latest(dir, read, true).map_err(|failure| match failure {
            files::Failure::Unreadable => READ,
            files::Failure::Corrupt => "作品が破損し、正常な世代が見つかりません。",
        })?;
        let old = doc.id;
        doc.id = DocId::fresh();
        if doc.id == old {
            doc.id = DocId::fresh();
        }
        let options = photocraft_format::SaveOptions { thumbnail: Some(photocraft_compose::thumbnail(&doc, 256)), ..Default::default() };
        let bytes = photocraft_format::save_to_bytes(&doc, &options).map_err(|_| WRITE)?;
        let dest = files::allocate(&self.root).map_err(|_| WRITE)?;
        if !files::inside(&self.root, &dest) {
            return Err(WRITE.into());
        }
        if publish(&dest, &bytes).is_err() {
            self.cleanup_unpublished(&dest);
            return Err(WRITE.into());
        }
        self.refresh().map_err(|_| "救出しました。一覧を開き直してください。".into())
    }

    // Called only for a newly allocated destination. Never remove published or unknown files.
    fn cleanup_unpublished(&self, dest: &Path) {
        if files::inside(&self.root, dest) && dest.join(MAIN).symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            for name in ["thumb.png", "meta.json"] {
                let _ = std::fs::remove_file(dest.join(name));
            }
            let _ = std::fs::remove_dir(dest);
        }
    }

    // Export and duplication read a saved snapshot without opening the source tab,
    // rotating its backup generations, or exposing unsaved adult changes.
    pub(super) fn snapshot(&self, dir: &Path) -> Result<photocraft_doc::Document, String> {
        let path = dir.join(MAIN);
        if !self.root.is_absolute() || !files::inside(&self.root, dir) || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(OPEN_ERROR.into());
        }
        let data = photocraft_format::read_file(&path).map_err(|_| OPEN_ERROR)?;
        photocraft_format::load_from_bytes(&data).map_err(|_| OPEN_ERROR.into())
    }

    pub(super) fn duplicate(&mut self, app: &mut PhotocraftApp, dir: &Path) -> Result<(), String> {
        self.duplicate_with(app, dir, files::publish)
    }

    fn duplicate_with(&mut self, app: &mut PhotocraftApp, dir: &Path, publish: impl FnOnce(&Path, &[u8]) -> std::io::Result<()>) -> Result<(), String> {
        self.flush(app)?;
        let mut doc = self.snapshot(dir)?;
        let source = doc.id;
        doc.id = DocId::fresh();
        if doc.id == source {
            doc.id = DocId::fresh();
        }
        let previous = app.session.active_index();
        let previous_save = (self.owner, self.saved.take(), self.checkpoint);
        let index = app.session.add_document(doc, None);
        if let Some(st) = app.session.active_mut() {
            st.saved_revision = u64::MAX;
        }
        if let Err(error) = self.flush_with(app, publish) {
            app.session.close_and_release(index);
            if let Some(i) = previous {
                app.session.set_active(i);
            }
            (self.owner, self.saved, self.checkpoint) = previous_save;
            app.sync_views();
            return Err(error);
        }
        if let Some(i) = previous {
            app.session.close_and_release(i);
        }
        app.sync_views();
        Ok(())
    }
}

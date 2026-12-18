//! Child exports never browse the filesystem. The native picker is opened
//! only after the same deliberate hold and challenge as the adult workspace.
use super::{Kind, Outcome, files, registration::Record};
use crate::tokapen::{
    gallery,
    model::{Answer, Gate},
    screen,
};
use egui::Ui;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use web_time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(300);
pub(super) const AGAIN: &str = "保存先が使えません。フォルダを選び直してください。";

#[derive(Clone)]
pub(super) struct Grant {
    location: Record,
    registry: Option<PathBuf>,
    enabled: Arc<AtomicBool>,
    once: Option<Instant>,
}

impl Grant {
    fn new(dir: &Path, root: &Path, remember: bool) -> Outcome<Self> {
        Ok(Self { location: Record::new(dir, root)?, registry: None, enabled: Arc::new(AtomicBool::new(true)), once: (!remember).then(Instant::now) })
    }
    pub(super) fn restore(root: &Path) -> Option<Self> {
        let location = Record::load(root)?;
        Some(Self { location, registry: Some(root.to_owned()), enabled: Arc::new(AtomicBool::new(true)), once: None })
    }
    fn register(&mut self, root: &Path) -> Outcome<()> {
        Record::store(root, Some(&self.location))?;
        self.registry = Some(root.to_owned());
        Ok(())
    }
    fn unregister(&self) -> Outcome<()> {
        if let Some(root) = &self.registry {
            if Record::load(root).as_ref() != Some(&self.location) {
                return Err(AGAIN);
            }
            Record::store(root, None)?;
        }
        self.revoke();
        Ok(())
    }
    fn check(&self) -> Outcome<()> {
        if !self.enabled.load(Ordering::Acquire)
            || self.once.is_some_and(|t| t.elapsed() >= TIMEOUT)
            || self.registry.as_deref().is_some_and(|root| Record::load(root).as_ref() != Some(&self.location))
        {
            return Err(AGAIN);
        }
        self.location.verify()
    }
    fn label(&self) -> String {
        self.location.dir.file_name().and_then(|s| s.to_str()).unwrap_or("選んだフォルダ").chars().take(32).collect()
    }
    fn revoke(&self) {
        self.enabled.store(false, Ordering::Release);
    }
}

#[derive(Clone)]
pub(super) struct Target {
    private: PathBuf,
    grant: Option<Grant>,
    pub(super) base: String,
}
impl Target {
    pub(super) fn new(private: PathBuf, base: String) -> Self {
        Self { private, grant: None, base }
    }
    pub(super) fn label(&self) -> String {
        self.grant.as_ref().map_or_else(|| "tokapen の書き出し".to_string(), Grant::label)
    }
    pub(super) fn publish(
        &self,
        kind: Kind,
        bytes: &[u8],
        write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError>,
    ) -> Outcome<String> {
        let dir = if let Some(grant) = &self.grant {
            grant.check()?;
            &grant.location.dir
        } else {
            files::folder(&self.private)?;
            &self.private
        };
        files::write_copy(dir, kind, &self.base, bytes, || self.grant.as_ref().map_or(Ok(()), Grant::check), write)
    }
}

#[derive(Default)]
pub(super) struct Panel {
    pub(super) name: String,
    selected: Option<Grant>,
    holding: Option<f64>,
    gate: Option<Gate>,
    adult: Option<Instant>,
    remember: bool,
    message: Option<&'static str>,
}
impl Panel {
    pub(super) fn new() -> Self {
        Self { name: format!("tokapen-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")), ..Default::default() }
    }

    pub(super) fn target(&self, private: &Path) -> Outcome<Target> {
        let base = if self.name.is_empty() { Self::new().name } else { self.name.clone() };
        if !files::valid_name(&base) {
            return Err("ファイル名を確認してください。");
        }
        let mut target = Target::new(private.to_owned(), base);
        if let Some(selected) = &self.selected {
            selected.check()?;
            target.grant = Some(selected.clone());
        }
        Ok(target)
    }
    pub(super) fn locked(&self) -> bool {
        self.gate.is_some() || self.adult.is_some()
    }
    pub(super) fn back(&mut self) -> bool {
        let was = self.locked();
        self.gate = None;
        self.adult = None;
        self.holding = None;
        self.remember = false;
        was
    }

    // The OS returns a suggestion only. Never create a file or apply a stale result here.
    fn choose(&mut self, remembered: &mut Option<Grant>, root: &Path, kind: Kind, choice: Option<PathBuf>, start: Instant) -> Outcome<()> {
        let Some(path) = choice else { return Ok(()) };
        if start.elapsed() >= TIMEOUT {
            return Err(AGAIN);
        }
        let name = if path.extension().is_some_and(|s| s.eq_ignore_ascii_case(kind.ext())) { path.file_stem() } else { path.file_name() }
            .and_then(|s| s.to_str())
            .filter(|s| s.chars().count() <= 48 && files::valid_name(s))
            .ok_or("ファイル名を確認してください。")?;
        let mut grant = Grant::new(path.parent().ok_or(AGAIN)?, root, self.remember)?;
        if start.elapsed() >= TIMEOUT {
            return Err(AGAIN);
        }
        if self.remember {
            grant.register(root)?;
            if let Some(old) = remembered.replace(grant.clone()) {
                old.revoke();
            }
        }
        self.name = name.to_owned();
        self.selected = Some(grant);
        self.message = None;
        Ok(())
    }

    /// Draw over the whole workspace, so no click can land in the editor.
    pub(super) fn prompt(&mut self, ui: &mut Ui, remembered: &mut Option<Grant>, kind: Kind) {
        if let Some(gate) = &mut self.gate {
            match screen::gate(ui, gate) {
                Some(Answer::Adult) => {
                    self.gate = None;
                    self.adult = Some(Instant::now());
                }
                Some(Answer::Exit) => {
                    self.back();
                }
                _ => {}
            }
            return;
        }
        let Some(start) = self.adult else { return };
        if start.elapsed() >= TIMEOUT {
            self.message = Some("時間が経ったため、フォルダを選び直してください。");
            self.back();
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        ui.vertical_centered(|ui| {
            ui.add_space(36.);
            ui.heading("大人用　保存先を選ぶ");
            ui.add_space(24.);
            ui.label("共有・同期フォルダに保存すると、他の人にも作品が届く場合があります。");
            ui.label("子どもが保存してよい場所だけを選んでください。");
            ui.add_space(22.);
            ui.checkbox(&mut self.remember, "次回以降もこのフォルダを保存先の候補に登録");
            ui.add_space(12.);
            if remembered.is_some() && super::action(ui, "登録を解除", false, 210.) {
                if remembered.as_ref().is_some_and(|previous| previous.unregister().is_ok()) {
                    *remembered = None;
                    self.selected = None;
                    self.message = Some("登録を解除しました。");
                } else {
                    self.message = Some("登録を解除できませんでした。設定を確認してください。");
                }
                self.back();
                return;
            }
            if super::action(ui, "フォルダを選ぶ", true, 230.) {
                #[cfg(not(any(target_arch = "wasm32", test)))]
                let choice = rfd::FileDialog::new()
                    .set_title("tokapen の保存先を選ぶ")
                    .set_file_name(format!("{}.{}", if files::valid_name(&self.name) { &self.name } else { "tokapen" }, kind.ext()))
                    .add_filter(kind.label(), &[kind.ext()])
                    .save_file();
                #[cfg(any(target_arch = "wasm32", test))]
                let choice: Option<PathBuf> = None;
                if let Err(msg) = crate::tokapen::data_dir().ok_or(AGAIN).and_then(|root| self.choose(remembered, &root, kind, choice, start)) {
                    self.message = Some(msg);
                }
                self.back();
                return;
            }
            if super::action(ui, "キャンセル", false, 210.) {
                self.back();
            }
        });
    }

    pub(super) fn fields(&mut self, ui: &mut Ui, kind: Kind, remembered: &Option<Grant>) {
        super::heading(ui, "どこに保存する？");
        ui.add_space(6.);
        if super::option(ui, "tokapen の書き出し", self.selected.is_none()) {
            self.selected = None;
            self.message = None;
        }
        if let Some(saved) = remembered {
            let on = self.selected.as_ref().is_some_and(|g| Arc::ptr_eq(&g.enabled, &saved.enabled));
            if super::option(ui, &format!("登録済み　{}", saved.label()), on) {
                self.selected = Some(saved.clone());
                self.message = None;
            }
        }
        if let Some(dir) = self.selected.as_ref().filter(|g| g.once.is_some()) {
            ui.label(format!("今回の保存先　{}", dir.label()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let hold = ui.add(super::button("別のフォルダを選ぶ　大人用・2秒長押し", false));
            if let Some((start, down)) = ui.input(|i| gallery::gate_hold(i, hold.rect, self.holding)) {
                let now = ui.input(|i| i.time);
                if now - start >= 2. {
                    self.holding = None;
                    self.gate = Some(Gate::new((now * 1000.) as u64));
                    ui.ctx().request_repaint();
                } else if down {
                    self.holding = Some(start);
                    ui.painter().hline(
                        hold.rect.left()..=hold.rect.left() + hold.rect.width() * (now - start) as f32 / 2.,
                        hold.rect.bottom(),
                        egui::Stroke::new(3., super::INK),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(30));
                } else {
                    self.holding = None;
                }
            } else {
                self.holding = None;
            }
        }
        if let Some(message) = self.message {
            ui.label(message);
        }
        ui.add_space(10.);
        super::heading(ui, "ファイル名");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name).text_color(super::INK).char_limit(48).desired_width((ui.available_width() - 85.).clamp(80., 320.)),
            );
            ui.label(format!(".{}", kind.ext()));
        });
        if !self.name.is_empty() && !files::valid_name(&self.name) {
            ui.label("使えない名前です。記号や末尾の空白を確認してください。");
        }
        ui.label("同じ名前があれば、番号をつけて別に保存します。");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deny_private_paths_revocation_and_vanished_destinations() {
        let root = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let art = root.path().join("art");
        std::fs::create_dir(&art).unwrap();
        assert!(Grant::new(&art, root.path(), false).is_err());
        let panel = Panel { selected: Some(Grant::new(dir.path(), root.path(), true).unwrap()), ..Panel::new() };
        let target = panel.target(&art).unwrap();
        panel.selected.as_ref().unwrap().revoke();
        assert!(target.publish(Kind::Png, b"x", photocraft_format::write_export_noreplace).is_err());
        let grant = Grant::new(dir.path(), root.path(), false).unwrap();
        drop(dir);
        assert!(grant.check().is_err());
    }
    #[test]
    fn late_dialog_and_cancellation_leave_no_grant_or_file() {
        let private = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let choice = external.path().join("つばさ.png");
        let mut panel = Panel { remember: true, ..Panel::new() };
        let old_name = panel.name.clone();
        let mut remembered = None;
        panel.choose(&mut remembered, private.path(), Kind::Png, Some(choice.clone()), Instant::now() - TIMEOUT).unwrap_err();
        panel.choose(&mut remembered, private.path(), Kind::Png, None, Instant::now()).unwrap();
        assert_eq!(panel.name, old_name);
        assert!(remembered.is_none() && panel.selected.is_none());
        panel.choose(&mut remembered, private.path(), Kind::Png, Some(choice.clone()), Instant::now()).unwrap();
        assert_eq!(panel.name, "つばさ");
        assert!(remembered.is_some());
        assert!(!choice.exists());
        let target = panel.target(private.path()).unwrap();
        remembered.take().unwrap().revoke();
        assert!(target.publish(Kind::Png, b"test", photocraft_format::write_export_noreplace).is_err());
        assert!(!choice.exists());
    }
    #[cfg(unix)]
    #[test]
    fn reject_replaced_destination() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("images");
        let art = root.path().join("art");
        std::fs::create_dir(&art).unwrap();
        std::fs::create_dir(&dir).unwrap();
        let grant = Grant::new(&dir, &art, false).unwrap();
        std::fs::rename(&dir, root.path().join("moved")).unwrap();
        std::os::unix::fs::symlink(&art, &dir).unwrap();
        assert!(grant.check().is_err());
    }
}

#[cfg(test)]
mod registration_tests {
    use super::*;

    #[test]
    fn remembered_location_survives_restart_but_is_never_preselected() {
        let private = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let root = private.path();
        let exports = root.join("exports");
        let choice = external.path().join("みずいろ.png");
        let mut remembered = None;
        let mut panel = Panel::new();
        assert!(Grant::restore(root).is_none());
        panel.choose(&mut remembered, root, Kind::Png, Some(choice.clone()), Instant::now()).unwrap();
        assert!(Grant::restore(root).is_none());
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
        panel.remember = true;
        panel.choose(&mut remembered, root, Kind::Png, Some(choice.clone()), Instant::now()).unwrap();
        let pending = panel.target(&exports).unwrap();
        drop(remembered);
        let mut after_restart = Panel::new();
        let saved = Grant::restore(root).unwrap();
        assert!(after_restart.selected.is_none());
        assert!(after_restart.target(&exports).unwrap().grant.is_none());
        assert_eq!(std::fs::read_dir(external.path()).unwrap().count(), 0);
        after_restart.selected = Some(saved.clone());
        let fresh = after_restart.target(&exports).unwrap();
        saved.unregister().unwrap();
        assert!(Grant::restore(root).is_none());
        for target in [pending, fresh] {
            assert_eq!(target.publish(Kind::Png, b"test", photocraft_format::write_export_noreplace), Err(AGAIN));
        }
        assert!(!choice.exists());
        assert!(!exports.exists());
    }

    #[test]
    fn revocation_during_name_collision_blocks_the_next_attempt() {
        let root = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let mut panel = Panel { remember: true, ..Panel::new() };
        panel.choose(&mut None, root.path(), Kind::Png, Some(external.path().join("image.png")), Instant::now()).unwrap();
        let sibling = Grant::restore(root.path()).unwrap();
        let target = panel.target(&root.path().join("exports")).unwrap();
        let mut writes = 0;
        let result = target.publish(Kind::Png, b"x", |_, _| {
            writes += 1;
            sibling.unregister().unwrap();
            Err(photocraft_format::PublishNewError { published: false, error: std::io::ErrorKind::AlreadyExists.into() })
        });
        assert_eq!(result, Err(AGAIN));
        assert_eq!(writes, 1);
    }

    #[test]
    fn restart_refuses_a_different_folder_at_the_saved_location() {
        let root = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("drawings");
        std::fs::create_dir(&dir).unwrap();
        let mut panel = Panel { remember: true, ..Panel::new() };
        panel.choose(&mut None, root.path(), Kind::Png, Some(dir.join("image.png")), Instant::now()).unwrap();
        std::fs::rename(&dir, base.path().join("old")).unwrap();
        std::fs::create_dir(&dir).unwrap();
        let grant = Grant::restore(root.path()).unwrap();
        assert!(grant.check().is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        grant.unregister().unwrap();
    }
}

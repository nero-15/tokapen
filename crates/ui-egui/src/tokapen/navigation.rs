//! Move between child screens only after checkpointing the current drawing.
use super::{Scene, State, gallery, home};
use crate::PhotocraftApp;
use egui::{Context, Ui};

impl State {
    fn enter_studio(&mut self, app: &mut PhotocraftApp, ctx: &Context) {
        self.error = None;
        self.keys.clear();
        self.adult_menu = Default::default();
        if let Some(index) = self.pending_adult(app) {
            app.session.set_active(index);
            app.sync_views();
        }
        if app.session.active().is_some() {
            app.ui.chrome.home = None;
        }
        self.studio.unsaved = false;
        self.replay = Default::default();
        self.fill = None;
        self.scene = Scene::Adult;
        app.child_canvas = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.request_repaint();
    }

    pub(super) fn go_gallery(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        // Keep the current tab even on failure so the studio and "back"
        // stay reachable. Opening, replacing or copying still requires a save.
        self.gallery_mode = gallery::Mode::Browse;
        self.scene = Scene::Gallery;
        self.fill = None;
        self.keys.clear();
        self.store.flush(app)?;
        self.persist_colors(app);
        self.store.refresh()
    }

    pub(super) fn go_home(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.store.flush(app)?;
        self.persist_colors(app);
        self.store.refresh()?;
        self.fill = None;
        self.keys.clear();
        self.gallery_mode = gallery::Mode::Browse;
        self.scene = Scene::Home;
        self.error = None;
        Ok(())
    }

    pub(super) fn open_export(&mut self, app: &mut PhotocraftApp, ctx: &Context) -> Result<(), String> {
        self.store.flush(app)?;
        self.persist_colors(app);
        self.error = None;
        self.exporter.open(app, ctx)
    }

    pub(super) fn open_sheet(&mut self, app: &mut PhotocraftApp, path: &std::path::Path) -> Result<(), String> {
        if self.store.open(app, path)? {
            // Native IDs may repeat across launches. A newly loaded tab is always a fresh scope.
            self.paper = None;
            self.studio.doc = None;
            self.replay = Default::default();
        }
        self.fill = None;
        self.resume(app)
    }

    pub(super) fn show_home(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let current = self.has_active_paper(app) && app.session.active().is_some_and(|st| st.path.is_some() || st.history.can_redo() || st.is_dirty());
        let path = app.session.active().and_then(|st| st.path.as_deref()).and_then(|p| std::path::Path::new(p).parent());
        let can_resume = current || self.store.has_art();
        let Some(action) = home::show(ui, &mut self.store, path, can_resume) else { return Ok(()) };
        self.error = None;
        ui.ctx().request_repaint();
        match action {
            home::Action::New => self.new_paper(app)?,
            home::Action::Papers => self.scene = Scene::PaperChoice,
            home::Action::Resume if current && (!self.store.has_art() || app.session.active().is_some_and(|st| st.path.is_some() || st.history.can_redo())) => {
                self.resume(app)?
            }
            home::Action::Resume => {
                if let Some(entry) = self.store.entries.first() {
                    self.open_sheet(app, &entry.dir.clone())?;
                }
            }
            home::Action::Gallery => self.go_gallery(app)?,
            home::Action::Album | home::Action::Backgrounds => {
                self.album.browse(action == home::Action::Backgrounds);
                self.scene = Scene::Album;
            }
            home::Action::Background(i) => {
                self.album.browse(true);
                self.album.reveal(i);
                self.album.choose_background(ui.ctx(), i)?;
                self.scene = Scene::Album
            }
            home::Action::Reference => self.start_reference(app, ui.ctx(), super::backgrounds::reference().ok_or("お手本を開けません")?)?,
            home::Action::Adult => self.enter_studio(app, ui.ctx()),
            home::Action::Import(source) => self.request_import(app, ui.ctx(), source)?,
            home::Action::Pen(pen) => {
                self.new_paper(app)?;
                self.kit.select(pen);
                self.kit.apply(app)?;
            }
            home::Action::Open(path) => self.open_sheet(app, &path)?,
        }
        Ok(())
    }

    pub(super) fn show_gallery(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let Some(action) = gallery::show(ui, &mut self.store, &mut self.gallery_mode, app.session.active().is_some()) else { return Ok(()) };
        let mode = self.gallery_mode;
        self.error = None;
        ui.ctx().request_repaint();
        match action {
            gallery::Action::Adult => self.enter_studio(app, ui.ctx()),
            gallery::Action::Export(path) => self.exporter.open_doc(self.store.snapshot(&path)?.into(), ui.ctx())?,
            gallery::Action::Copy(path) => self.open_copy(path, ui.ctx())?,
            gallery::Action::Batch(paths) => self.exporter.open_batch(paths, ui.ctx())?,
            gallery::Action::Edit(i, title, star) => self.store.annotate(i, title, star)?,
            gallery::Action::Home => self.go_home(app)?,
            gallery::Action::New => self.new_paper(app)?,
            gallery::Action::Back => self.resume(app)?,
            gallery::Action::Open(path) => match mode {
                gallery::Mode::Browse => self.open_sheet(app, &path)?,
                gallery::Mode::Export => self.exporter.open_doc(self.store.snapshot(&path)?.into(), ui.ctx())?,
                gallery::Mode::Duplicate => self.open_copy(path, ui.ctx())?,
            },
        }
        self.gallery_mode = gallery::Mode::Browse;
        Ok(())
    }
}

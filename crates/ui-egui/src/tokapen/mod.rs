//! The native child workspace. The same session and document remain live in adult mode.
mod adult;
mod album;
mod backgrounds;
mod book;
mod brushes;
mod bucket;
mod collage;
mod export;
mod gallery;
mod home;
mod input;
#[cfg(test)]
mod latency;
mod lifecycle;
mod mix;
mod model;
mod navigation;
mod paper;
mod photo;
mod print;
mod replay;
mod screen;
mod store;
mod studio;
#[cfg(test)]
mod tests;

use crate::PhotocraftApp;
pub(super) use adult::adult_controls;
use egui::{Color32, Ui, ViewportCommand};
pub(super) use input::filter;
pub(super) use lifecycle::logic;
use model::{Gate, Kit};
#[cfg(test)]
use paper::history;
use std::path::PathBuf;

fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("TOKAPEN_CONFIG_DIR").filter(|s| std::path::Path::new(s).is_absolute()) {
        return Some(PathBuf::from(dir));
    }
    if let Some(home) = std::env::var_os("LOCALAPPDATA").filter(|p| std::path::Path::new(p).is_absolute()) {
        return Some(PathBuf::from(home).join("tokapen"));
    }
    // A missing user profile must never redirect children's drawings into a shared directory.
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()) else {
        return None;
    };
    Some(if cfg!(target_os = "macos") { home.join("Library/Application Support/tokapen") } else { home.join(".local/share/tokapen") })
}

enum Scene {
    Start,
    Home,
    Album,
    Drawing,
    Gallery,
    Erase,
    Gate(Gate),
    Returning,
    Adult { last_input: f64 },
}

pub(crate) struct State {
    studio: studio::Studio,
    book: book::Book,
    collage: collage::Collage,
    import_requested: bool,
    gate_home: bool,
    adult_menu: adult::MenuState,
    photo_worker: std::sync::Arc<()>,
    photo_job: Option<photo::Job>,
    scene: Scene,
    paper: Option<paper::Paper>,
    store: store::Store,
    printer: print::PrintState,
    gallery_mode: gallery::Mode,
    exporter: export::Exporter,
    album: album::Album,
    replay: replay::Replay,
    fill: Option<bucket::Preview>,
    kit: Kit,
    error: Option<String>,
    keys: Vec<input::Edit>,
    fullscreen: bool,
}

impl PhotocraftApp {
    /// Only the native desktop launcher opts in. Automation hosts keep their own UI.
    pub fn enable_tokapen(&mut self) {
        self.child_canvas = true;
        self.tokapen = Some(Box::new(State {
            studio: studio::Studio::load(),
            book: Default::default(),
            collage: Default::default(),
            import_requested: false,
            gate_home: false,
            adult_menu: Default::default(),
            photo_job: None,
            photo_worker: Default::default(),
            scene: Scene::Start,
            paper: None,
            store: store::Store::default(),
            printer: print::PrintState::default(),
            gallery_mode: Default::default(),
            exporter: Default::default(),
            album: Default::default(),
            kit: Kit::default(),
            replay: Default::default(),
            fill: None,
            error: None,
            keys: Vec::new(),
            fullscreen: false,
        }));
    }
}

pub(super) fn render(app: &mut PhotocraftApp, ui: &mut Ui) -> bool {
    if !app.child_canvas {
        return false;
    }
    let Some(mut state) = app.tokapen.take() else { return false };
    ui.painter().rect_filled(ui.max_rect(), 0, screen::PANEL);
    if let Err(error) = state.ui(app, ui) {
        state.error = Some(error);
    }
    if let Some(message) = &state.error {
        let rect = ui.max_rect();
        let msg = egui::Rect::from_center_size(rect.center_top() + egui::vec2(0., 116.), egui::vec2(rect.width().min(470.), 54.));
        if screen::button(ui, msg, message, Color32::WHITE, false).clicked() {
            state.error = None;
        }
    }
    app.tokapen = Some(state);
    true
}

impl State {
    fn ui(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let ctx = ui.ctx().clone();
        if matches!(self.scene, Scene::Returning) {
            ui.centered_and_justified(|ui| ui.spinner());
            return Ok(());
        }
        if matches!(self.scene, Scene::Start) {
            self.scene = Scene::Home;
            self.store.refresh()?;
        }
        // A late file-open completion in the adult editor may have changed the active tab.
        if self.adult_tab_active(app) {
            self.back_to_child(app, &ctx);
            if self.adult_tab_active(app) {
                return Err("おとなを よんでね".into());
            }
        }
        if self.studio.cancel {
            self.studio.cancel = false;
            self.cancel_child(app, &ctx)?;
            return Ok(());
        }
        if self.exporter.is_open() {
            self.keys.clear();
            self.exporter.show(ui);
            return Ok(());
        }
        if self.printer.is_open() {
            self.printer.show(app, ui, &mut self.exporter);
            return Ok(());
        }
        match &mut self.scene {
            Scene::Drawing => {
                let was_unsaved = app.session.active().is_some_and(|s| s.path.is_none());
                if let Err(error) = self.store.tick(app, &ctx) {
                    self.error = Some(error);
                }
                if was_unsaved && app.session.active().is_some_and(|s| s.path.is_some()) {
                    self.persist_colors(app);
                }
                if self.studio.page != studio::Page::Draw {
                    self.keys.clear();
                    self.show_studio(app, ui)?;
                    return Ok(());
                }
                self.replay.record(app);
                self.replay.still = self.studio.settings.still;
                if self.replay.show(ui) {
                    self.keys.clear();
                    return Ok(());
                }
                for edit in std::mem::take(&mut self.keys) {
                    self.step_history(app, edit == input::Edit::Redo)?;
                }
                self.draw(app, ui)?;
                self.replay.record(app);
            }
            Scene::Home => self.show_home(app, ui)?,
            Scene::Album => self.show_album(app, ui)?,
            Scene::Gallery if self.studio.page == studio::Page::Copy => self.show_studio(app, ui)?,
            Scene::Gallery => self.show_gallery(app, ui)?,
            Scene::Gate(gate) => {
                if let Some(answer) = screen::gate(ui, gate) {
                    match answer {
                        model::Answer::Retry => (),
                        model::Answer::Exit => {
                            self.cancel_gate();
                            self.error = None;
                        }
                        model::Answer::Adult => {
                            self.error = None;
                            self.adult_menu = Default::default();
                            if std::mem::take(&mut self.import_requested) {
                                self.adult_menu.open_import();
                            }
                            if self.studio.unsaved {
                                if let Some(index) = self.pending_adult(app) {
                                    app.session.set_active(index);
                                    app.sync_views();
                                }
                                self.studio.unsaved = false;
                            }
                            self.replay = Default::default();
                            self.fill = None;
                            self.scene = Scene::Adult { last_input: ctx.input(|i| i.time) };
                            app.child_canvas = false;
                            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                        }
                    }
                    ctx.request_repaint();
                }
            }
            Scene::Erase => {
                let question = if self.color_layer(app) {
                    "いろだけ けす？"
                } else if app.session.active().is_some_and(|st| st.doc.layers.iter().any(|l| l.name == paper::COLOR)) {
                    "せんだけ けす？"
                } else {
                    "ぜんぶ けす？"
                };
                if let Some(yes) = screen::erase(ui, question) {
                    self.scene = Scene::Drawing;
                    if yes {
                        self.clear_paper(app)?;
                    }
                    ctx.request_repaint();
                }
            }
            Scene::Adult { .. } | Scene::Returning | Scene::Start => {}
        }
        Ok(())
    }
}

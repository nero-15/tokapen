//! The native child workspace. The same session and document remain live in adult mode.
mod adult;
mod brushes;
mod bucket;
mod gallery;
mod input;
mod lifecycle;
mod mix;
mod model;
mod paper;
mod photo;
mod print;
mod replay;
mod screen;
mod store;
#[cfg(test)]
mod tests;

use crate::PhotocraftApp;
pub(super) use adult::adult_controls;
use egui::{Color32, Ui, ViewportCommand};
pub(super) use input::filter;
pub(super) use lifecycle::logic;
use model::{Gate, Kit};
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
    Drawing,
    Gallery,
    Erase,
    Gate(Gate),
    Adult { last_input: f64 },
}

pub(crate) struct State {
    adult_menu: adult::MenuState,
    photo_worker: std::sync::Arc<()>,
    photo_job: Option<photo::Job>,
    scene: Scene,
    paper: Option<paper::Paper>,
    store: store::Store,
    printer: print::PrintState,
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
            adult_menu: Default::default(),
            photo_job: None,
            photo_worker: Default::default(),
            scene: Scene::Start,
            paper: None,
            store: store::Store::default(),
            printer: print::PrintState::default(),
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
        if matches!(self.scene, Scene::Start) {
            self.scene = Scene::Gallery;
            self.store.refresh()?;
            if !self.store.has_art() {
                self.new_paper(app)?;
            }
        }
        // A late file-open completion in the adult editor may have changed the active tab.
        if app.session.active().is_some_and(|st| Some(st.doc.id) != self.paper.map(|paper| paper.doc)) {
            self.back_to_child(app, &ctx);
            if app.session.active().is_some_and(|st| Some(st.doc.id) != self.paper.map(|paper| paper.doc)) {
                return Err("おとなを よんでね".into());
            }
        }
        if self.printer.is_open() {
            self.printer.show(app, ui);
            return Ok(());
        }
        match &mut self.scene {
            Scene::Drawing => {
                if let Err(error) = self.store.tick(app, &ctx) {
                    self.error = Some(error);
                }
                self.replay.record(app);
                if self.replay.show(ui) {
                    self.keys.clear();
                    return Ok(());
                }
                for edit in self.keys.drain(..) {
                    history(app, edit == input::Edit::Redo);
                }
                self.draw(app, ui)?;
                self.replay.record(app);
            }
            Scene::Gallery => {
                if let Some(action) = gallery::show(ui, &mut self.store) {
                    self.error = None;
                    match action {
                        gallery::Action::Adult => self.scene = Scene::Gate(Gate::new((ctx.input(|i| i.time) * 1000.) as u64)),
                        gallery::Action::New => self.new_paper(app)?,
                        gallery::Action::Back if app.session.active().is_none() => self.new_paper(app)?,
                        gallery::Action::Back => self.resume(app)?,
                        gallery::Action::Open(path) => {
                            if self.store.open(app, &path)? {
                                self.replay = Default::default();
                            }
                            self.fill = None;
                            self.resume(app)?;
                        }
                    }
                    ctx.request_repaint();
                }
            }
            Scene::Gate(gate) => {
                if let Some(answer) = screen::gate(ui, gate) {
                    match answer {
                        model::Answer::Retry => (),
                        model::Answer::Exit => {
                            self.scene = Scene::Gallery;
                            self.error = None;
                        }
                        model::Answer::Adult => {
                            self.error = None;
                            self.adult_menu = Default::default();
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
                if let Some(yes) = screen::erase(ui) {
                    self.scene = Scene::Drawing;
                    if yes {
                        self.clear_paper(app)?;
                    }
                    ctx.request_repaint();
                }
            }
            Scene::Adult { .. } | Scene::Start => {}
        }
        Ok(())
    }
}

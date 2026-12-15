//! The native child workspace. The same session and document remain live in adult mode.
mod gallery;
mod model;
mod print;
mod screen;
mod store;
#[cfg(test)]
mod tests;

use crate::{PhotocraftApp, state::Tool};
use craft::ui::shell::embed::{self, CloseDecision};
use egui::{Color32, Context, Event, Key, Modifiers, PointerButton, Ui, ViewportCommand};
use model::{Gate, Kit, Pen};
use serde_json::json;
use std::{path::PathBuf, time::Duration};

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
    Adult,
}

#[derive(Default)]
struct HistoryKeys {
    undo: bool,
    redo: bool,
}

pub(crate) struct State {
    scene: Scene,
    paper: Option<photocraft_doc::DocId>,
    store: store::Store,
    printer: print::PrintState,
    kit: Kit,
    error: Option<String>,
    keys: HistoryKeys,
    last_input: f64,
    fullscreen: bool,
}

impl PhotocraftApp {
    /// Only the native desktop launcher opts in. Automation hosts keep their own UI.
    pub fn enable_tokapen(&mut self) {
        self.child_canvas = true;
        self.tokapen = Some(Box::new(State {
            scene: Scene::Start,
            paper: None,
            store: store::Store::default(),
            printer: print::PrintState::default(),
            kit: Kit::default(),
            error: None,
            keys: HistoryKeys::default(),
            last_input: 0.,
            fullscreen: false,
        }));
    }
}

pub(super) fn filter(app: &mut PhotocraftApp, input: &mut egui::RawInput) -> bool {
    if !app.child_canvas {
        return false;
    }
    input.dropped_files.clear();
    input.hovered_files.clear();
    if app.ctx().input(|i| i.modifiers.any()) {
        input.events.push(Event::ModifiersChanged(Modifiers::NONE));
    }
    let Some(state) = &mut app.tokapen else { return false };
    input.events.retain_mut(|e| match e {
        Event::Key { key, pressed: true, repeat: false, modifiers, .. } if modifiers.ctrl && !modifiers.alt && !modifiers.shift => {
            if matches!(state.scene, Scene::Drawing) && !state.printer.is_open() {
                state.keys.undo |= *key == Key::Z;
                state.keys.redo |= *key == Key::Y;
            }
            false
        }
        Event::PointerButton { button, modifiers, .. } => {
            *modifiers = Modifiers::NONE;
            *button == PointerButton::Primary
        }
        Event::ModifiersChanged(modifiers) => {
            *modifiers = Modifiers::NONE;
            true
        }
        Event::WindowFocused(true) => {
            state.fullscreen = false;
            true
        }
        Event::PointerMoved(_) | Event::PointerGone | Event::WindowFocused(_) | Event::Touch { .. } | Event::MouseMoved(_) => true,
        _ => false,
    });
    true
}

pub(super) fn logic(app: &mut PhotocraftApp, ctx: &Context) -> bool {
    let Some(mut state) = app.tokapen.take() else { return false };
    let now = ctx.input(|i| i.time);
    if matches!(state.scene, Scene::Adult) {
        if ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, Event::PointerMoved(_) | Event::PointerButton { .. } | Event::Key { .. } | Event::Touch { .. } | Event::MouseWheel { .. })
            })
        }) {
            state.last_input = now;
        }
        if now - state.last_input >= 300. {
            state.back_to_child(app, ctx);
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64((300. - (now - state.last_input)).clamp(0.1, 300.)));
        }
    }
    if app.child_canvas {
        if !state.fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
            state.fullscreen = true;
        }
        embed::logic(ctx, || {
            if state.printer.busy() || app.printing() || app.saving() {
                return CloseDecision::Hold;
            }
            if let Err(error) = state.store.flush(app) {
                state.error = Some(error);
                return CloseDecision::Hold;
            }
            if app.session.documents().iter().any(|d| d.is_dirty()) {
                state.error = Some("おとなに ほぞんして もらってね".into());
                return CloseDecision::Hold;
            }
            CloseDecision::Close
        });
    }
    app.tokapen = Some(state);
    app.child_canvas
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

pub(super) fn adult_controls(app: &mut PhotocraftApp, ui: &mut Ui) {
    let Some(mut state) = app.tokapen.take() else { return };
    egui::Area::new(egui::Id::unique("tokapen-adult")).anchor(egui::Align2::CENTER_BOTTOM, [0., -28.]).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("こどもがめんへ").clicked() {
                    state.back_to_child(app, ui.ctx());
                }
                if ui.button("今日の印刷枚数をリセット").clicked() {
                    state.error = Some(if state.printer.reset_limit() { "リセットしました" } else { "リセットできません" }.into());
                }
                if let Some(msg) = &state.error {
                    ui.label(msg);
                }
            });
        });
    });
    app.tokapen = Some(state);
}

impl State {
    fn back_to_child(&mut self, app: &mut PhotocraftApp, ctx: &Context) {
        app.child_canvas = true;
        self.fullscreen = false;
        self.error = None;
        self.scene = Scene::Gallery;
        // An adult dialog must not own the pen when its UI is no longer visible.
        for _ in 0..app.dialog_count() {
            let Some(id) = app.top_dialog() else { break };
            if crate::dialogs::cancel(app, ctx, id).is_err() {
                break;
            }
        }
        // Adult tabs stay open, but never become gallery entries or replace a child's document.
        let paper = app.session.documents().iter().position(|st| Some(st.doc.id) == self.paper);
        let result = if let Some(index) = paper {
            app.session.set_active(index);
            self.store.flush(app)
        } else if app.session.active().is_some() {
            self.make_paper(app, None)
        } else {
            Ok(())
        };
        self.scene = Scene::Gallery;
        if let Err(error) = result.and_then(|_| self.store.refresh()) {
            self.error = Some(error);
        }
        ctx.request_repaint();
    }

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
        if app.session.active().is_some_and(|st| Some(st.doc.id) != self.paper) {
            self.back_to_child(app, &ctx);
            if app.session.active().is_some_and(|st| Some(st.doc.id) != self.paper) {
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
                let keys = std::mem::take(&mut self.keys);
                if keys.undo || keys.redo {
                    history(app, keys.redo);
                }
                self.draw(app, ui)?;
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
                            self.store.open(app, &path)?;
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
                            self.last_input = ctx.input(|i| i.time);
                            self.scene = Scene::Adult;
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
                        self.store.before_clear(app)?;
                        app.run("edit.clear", json!({})).map_err(|_| "けせなかったよ")?;
                    }
                    ctx.request_repaint();
                }
            }
            Scene::Adult | Scene::Start => {}
        }
        Ok(())
    }

    fn new_paper(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.store.flush(app)?;
        self.make_paper(app, app.session.active_index())
    }

    fn make_paper(&mut self, app: &mut PhotocraftApp, old: Option<usize>) -> Result<(), String> {
        app.run("file.new", json!({"name":"かみ","width":3508,"height":2480,"resolution":300,"background":"white"})).map_err(|_| "かみを だせなかったよ")?;
        if app.run("layer.new.layer", json!({"name":"おえかき"})).is_err() {
            if let Some(i) = app.session.active_index() {
                app.session.close_and_release(i);
            }
            return Err("おとなを よんでね".into());
        }
        if let Some(st) = app.session.active_mut() {
            st.history.clear();
            st.saved_revision = st.revision;
        }
        if let Some(i) = old {
            app.session.close_and_release(i);
        }
        self.kit = Kit::default();
        self.resume(app)
    }

    fn resume(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        if let Some(st) = app.session.active_mut() {
            self.paper = Some(st.doc.id);
            st.history.max_states = st.history.max_states.max(51);
        }
        app.sync_views();
        app.ui.view.flip_horizontal = false;
        app.ui.extras.snap = false;
        self.kit.apply(app)?;
        self.scene = Scene::Drawing;
        Ok(())
    }
}

fn history(app: &mut PhotocraftApp, redo: bool) {
    if app.live_stroke.is_none() && app.session.active().is_some_and(|st| if redo { st.history.can_redo() } else { st.history.can_undo() }) {
        let _ = app.run(if redo { "edit.redo" } else { "edit.undo" }, json!({}));
    }
}

impl Kit {
    fn apply(&self, app: &mut PhotocraftApp) -> Result<(), String> {
        app.ui.tool = match self.pen {
            Pen::Bucket => Tool::PaintBucket,
            Pen::Eraser => Tool::Eraser,
            _ => Tool::Brush,
        };
        crate::paint_mouse::sync_tool_brush(app);
        let brush = &mut app.session.tools.brush;
        **brush = Default::default();
        brush.size = match self.pen {
            Pen::Eraser => [38., 95., 180.],
            Pen::Ink => [10., 25., 56.],
            _ => [20., 56., 120.],
        }[self.width()];
        brush.smoothing.amount = 0.2;
        brush.noise = self.pen == Pen::Chalk;
        brush.hardness = match self.pen {
            Pen::Soft => 0.1,
            Pen::Chalk => 0.76,
            _ => 1.,
        };
        brush.opacity = if self.pen == Pen::Chalk { 0.82 } else { 1. };
        let [r, g, b] = screen::COLORS[self.shade];
        app.run("tools.setColors", json!({"foreground":format!("#{r:02x}{g:02x}{b:02x}"),"background":"#ffffff"})).map_err(|_| "いろを かえられなかったよ")?;
        Ok(())
    }
}

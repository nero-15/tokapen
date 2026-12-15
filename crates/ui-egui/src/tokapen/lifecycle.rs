//! Window lifecycle, adult idle timeout and safe close.
use super::{Scene, State};
use crate::PhotocraftApp;
use craft::ui::shell::embed::{self, CloseDecision};
use egui::{Context, Event, Ui, ViewportCommand};
use std::time::Duration;

const ADULT_IDLE_SECONDS: f64 = 300.;

impl State {
    pub(super) fn adult_expired(&self, now: f64) -> bool {
        matches!(self.scene, Scene::Adult { last_input } if now - last_input >= ADULT_IDLE_SECONDS)
    }

    fn check_timeout(&mut self, app: &mut PhotocraftApp, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if self.adult_expired(now) {
            self.back_to_child(app, ctx);
            return;
        }
        let Scene::Adult { last_input } = &mut self.scene else { return };
        if ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, Event::PointerMoved(_) | Event::PointerButton { .. } | Event::Key { .. } | Event::Touch { .. } | Event::MouseWheel { .. })
            })
        }) {
            *last_input = now;
        }
        ctx.request_repaint_after(Duration::from_secs_f64((ADULT_IDLE_SECONDS - (now - *last_input)).clamp(0.1, ADULT_IDLE_SECONDS)));
    }

    pub(super) fn close_requested(&mut self, app: &mut PhotocraftApp) -> CloseDecision {
        if self.printer.busy() || app.printing() || app.saving() {
            return CloseDecision::Hold;
        }
        // An asynchronous adult open may have changed tabs before the next render.
        if let Some(index) = self.paper_index(app) {
            app.session.set_active(index);
            if let Err(error) = self.store.flush(app) {
                self.error = Some(error);
                return CloseDecision::Hold;
            }
        }
        if app.session.documents().iter().any(|d| d.is_dirty()) {
            self.error = Some("おとなに ほぞんして もらってね".into());
            return CloseDecision::Hold;
        }
        CloseDecision::Close
    }

    fn paper_index(&self, app: &PhotocraftApp) -> Option<usize> {
        let id = self.paper?.doc;
        app.session.documents().iter().position(|st| st.doc.id == id)
    }

    pub(super) fn back_to_child(&mut self, app: &mut PhotocraftApp, ctx: &Context) {
        app.child_canvas = true;
        self.fullscreen = false;
        self.error = None;
        self.keys.clear();
        // An adult dialog must not own the pen when its UI is no longer visible.
        for _ in 0..app.dialog_count() {
            let Some(id) = app.top_dialog() else { break };
            if crate::dialogs::cancel(app, ctx, id).is_err() {
                break;
            }
        }
        // Adult tabs stay open, but never become gallery entries or replace a child's document.
        let paper = self.paper_index(app);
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
}

pub(crate) fn logic(app: &mut PhotocraftApp, ctx: &Context) -> bool {
    let Some(mut state) = app.tokapen.take() else { return false };
    state.check_timeout(app, ctx);
    if app.child_canvas {
        if !state.fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
            state.fullscreen = true;
        }
        embed::logic(ctx, || state.close_requested(app));
    }
    app.tokapen = Some(state);
    app.child_canvas
}

pub(crate) fn adult_controls(app: &mut PhotocraftApp, ui: &mut Ui) {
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

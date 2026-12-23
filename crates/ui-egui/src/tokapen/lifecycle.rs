//! Window lifecycle, explicit workspace switches and safe close.
use super::{Scene, State};
use crate::PhotocraftApp;
use craft::ui::runtime::windows::{WindowAction, WindowHost};
use craft::ui::shell::embed::{self, CloseDecision};
use egui::{Context, ViewportCommand};

// Like the desktop save prompt, include a changed transform that has not landed in history yet.
pub(super) fn pending_tabs(app: &PhotocraftApp, child: Option<super::paper::Paper>) -> impl Iterator<Item = usize> + '_ {
    let transform = crate::transform_tool::unsaved_transform(app);
    app.session.documents().iter().enumerate().filter_map(move |(index, tab)| {
        let edited = tab.is_dirty() || Some(tab.doc.id) == transform;
        (edited && child.is_none_or(|paper| !paper.matches(tab.source()))).then_some(index)
    })
}

impl State {
    pub(super) fn close_requested(&mut self, app: &mut PhotocraftApp) -> CloseDecision {
        if self.pending_placement(app).is_some() {
            return CloseDecision::Hold;
        }
        if self.exporter.busy() || self.printer.busy() || app.printing() || app.saving() {
            return CloseDecision::Hold;
        }
        // Keep the handoff available even if saving the child's work fails first.
        self.studio.unsaved = self.pending_adult(app).is_some();
        // An asynchronous adult open may have changed tabs before the next render.
        if let Some(index) = self.paper_index(app) {
            app.session.set_active(index);
            if let Err(error) = self.store.flush(app) {
                self.error = Some(error);
                return CloseDecision::Hold;
            }
            self.persist_colors(app);
        }
        if self.studio.unsaved || app.session.documents().iter().any(|d| d.is_dirty()) {
            self.error = Some("スタジオで未保存の作品を保存してください".into());
            return CloseDecision::Hold;
        }
        CloseDecision::Close
    }

    pub(super) fn pending_adult(&self, app: &PhotocraftApp) -> Option<usize> {
        pending_tabs(app, self.paper).next()
    }

    pub(super) fn adult_tab_active(&self, app: &PhotocraftApp) -> bool {
        app.session.active().is_some() && !self.has_active_paper(app)
    }

    fn paper_index(&self, app: &PhotocraftApp) -> Option<usize> {
        let paper = self.paper?;
        app.session.documents().iter().position(|st| paper.matches(st.source()))
    }

    fn pending_placement(&self, app: &PhotocraftApp) -> Option<(photocraft_doc::DocId, &'static str)> {
        let id = app.session.documents()[self.paper_index(app)?].doc.id;
        super::photo::placement_reason(app, id).map(|reason| (id, reason))
    }

    pub(super) fn back_to_child(&mut self, app: &mut PhotocraftApp, ctx: &Context) {
        let from_album = self.adult_menu.cancel_import(app);
        self.photo_job = None;
        let placement = self.pending_placement(app);
        if matches!(self.scene, Scene::Adult)
            && let Some(reason) =
                placement.map(|(_, reason)| reason).or_else(|| app.session.active().and_then(|st| super::photo::placement_reason(app, st.doc.id)))
        {
            self.adult_menu.status = Some(reason);
            return;
        }
        // Cancelling a single dialog normally advances Save All to the next tab.
        // Stop that queue before dismissing anything. An active write can still finish.
        app.save_all = None;
        app.cancel_pending_pick();
        if let Some((id, _)) = placement {
            // A late tab switch may need another frame. Cancel only provisional work on
            // this paper. Let explicit commits and cancellation events finish before saving.
            app.child_canvas = true;
            self.scene = Scene::Returning;
            app.drop_places.retain(|(doc, _)| *doc != id);
            if let Some(job) = app.jobs.place.as_ref().filter(|p| p.doc == id).map(|p| p.job).or_else(|| crate::transform_tool::preparing_job_for(app, id)) {
                crate::jobs_ui::cancel(app, job);
            }
            if app.transform_preview.as_ref().is_some_and(|preview| preview.doc.id == id) && crate::transform_tool::committing(app).is_none() {
                crate::transform_tool::cancel(app);
            }
            if self.pending_placement(app).is_some() {
                ctx.request_repaint();
                return;
            }
        }

        self.studio.page = Default::default();
        self.collage = Default::default();
        app.child_canvas = true;
        self.child_window_ready = false;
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
        self.studio.unsaved = self.pending_adult(app).is_some();
        self.scene = if from_album { self.album.return_scene() } else { Scene::Home };
        let resume = !from_album && paper.is_some() && app.session.active().is_some_and(|st| st.path.is_some() || st.history.can_redo() || st.is_dirty());
        if let Err(error) = result.and_then(|_| self.store.refresh()).and_then(|_| if resume { self.resume(app) } else { Ok(()) }) {
            self.error = Some(error);
        }
        ctx.request_repaint();
    }
}

pub(crate) fn logic(app: &mut PhotocraftApp, ctx: &Context) -> bool {
    let Some(mut state) = app.tokapen.take() else { return false };
    if matches!(state.scene, Scene::Returning) {
        state.back_to_child(app, ctx);
    }
    state.update_photo(app, ctx);
    if app.child_canvas {
        if !state.child_window_ready {
            // The child view skips the studio shell that normally maintains the OS title.
            // Use the same host so returning to the same tab restores its title too.
            let title = crate::os_window::name_for(crate::os_window::identity());
            WindowHost::of(ctx).act(egui::ViewportId::ROOT, WindowAction::SetTitle(title.into()));
            // Clear a studio full-screen mode on Windows without resizing on focus.
            let fullscreen = crate::os_window::child_fullscreen(crate::window_policy::Os::current());
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(fullscreen));
            state.child_window_ready = true;
        }
        embed::logic(ctx, || state.close_requested(app));
    }
    app.tokapen = Some(state);
    app.child_canvas
}

//! Bridge child tools and A4 sheets to PhotoCraft's document commands.
use super::{Scene, State, model::Kit};
use crate::PhotocraftApp;
use serde_json::json;

/// The child's layer belongs to this document alone. Never reuse a layer ID across tabs.
#[derive(Clone, Copy)]
pub(super) struct Paper {
    pub(super) doc: photocraft_doc::DocId,
    pub(super) layer: Option<photocraft_doc::LayerId>,
}

const CHECK_LAYER: &str = "おとなに かみを みてもらってね";

impl State {
    pub(super) fn step_history(&mut self, app: &mut PhotocraftApp, redo: bool) -> Result<(), String> {
        history(app, redo);
        let st = app.session.active().ok_or(CHECK_LAYER)?;
        let current = self.paper.and_then(|p| p.layer);
        let picked = st.active_layer.and_then(|id| st.doc.layer(id)).filter(|l| matches!(l.name.as_str(), "おえかき" | "とかぺん・いろ"));
        if let Some(layer) = picked
            && let Some(paper) = &mut self.paper
        {
            paper.layer = Some(layer.id);
        } else if current.is_some_and(|id| st.doc.layer(id).is_none()) {
            self.paper = None;
        }
        if let Err(reason) = self.restore_target(app) {
            self.scene = Scene::Gallery;
            return Err(reason);
        }
        Ok(())
    }
    pub(super) fn restore_target(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        let st = app.session.active().ok_or(CHECK_LAYER)?;
        let doc = st.doc.id;
        // A reopened file may have an adult overlay on top of the drawing.
        let paper = self.paper.filter(|p| p.doc == doc).unwrap_or_else(|| Paper {
            doc,
            layer: st.doc.layers.iter().find(|l| l.name == "おえかき" && !st.doc.is_background(l.id)).map(|l| l.id).or(st.active_layer),
        });
        self.paper = Some(paper);
        let id = paper.layer.ok_or(CHECK_LAYER)?;
        let layer = st.doc.layer(id).ok_or(CHECK_LAYER)?;
        let locks = st.doc.effective_locks(id);
        if st.doc.is_background(id)
            || layer.surface().is_none()
            || !layer.visible
            || layer.opacity <= 0.
            || layer.fill_opacity <= 0.
            || locks.all
            || locks.pixels
            || locks.transparency
            || st.doc.quick_mask.is_some()
        {
            return Err(CHECK_LAYER.into());
        }
        if st.active_layer != Some(id) || st.selected_layers() != [id] {
            app.run("layer.select", json!({"layer": id.0})).map_err(|_| CHECK_LAYER)?;
        }
        let st = app.session.active_mut().ok_or(CHECK_LAYER)?;
        st.channel_view = Default::default();
        let deselect = st.doc.selection.is_some();
        app.session.tools.mask_targeted = false;
        if deselect {
            // Use the editor command so the adult can undo this selection change.
            app.run("select.deselect", json!({})).map_err(|_| CHECK_LAYER)?;
        }
        Ok(())
    }

    pub(super) fn clear_paper(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.store.before_clear(app)?;
        app.run("edit.clear", json!({})).map_err(|_| "けせなかったよ")?;
        Ok(())
    }

    pub(super) fn new_paper(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.store.flush(app)?;
        self.persist_colors(app);
        self.make_paper(app, app.session.active_index())
    }

    pub(super) fn make_paper(&mut self, app: &mut PhotocraftApp, old: Option<usize>) -> Result<(), String> {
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
        self.replay = Default::default();
        self.fill = None;
        self.kit = Kit::default();
        self.resume(app)
    }

    pub(super) fn resume(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
        self.prepare_studio(app);
        self.restore_target(app)?;
        if let Some(st) = app.session.active_mut() {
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

pub(super) fn history(app: &mut PhotocraftApp, redo: bool) {
    if app.live_stroke.is_none() && app.session.active().is_some_and(|st| if redo { st.history.can_redo() } else { st.history.can_undo() }) {
        let _ = app.run(if redo { "edit.redo" } else { "edit.undo" }, json!({}));
    }
}

//! Bridge child tools and A4 sheets to PhotoCraft's document commands.
use super::{Scene, State, model::Kit};
use crate::PhotocraftApp;
use photocraft_doc::{Document, LayerId};
use serde_json::json;
use std::sync::Arc;

/// The child's layer belongs to this document alone. Never reuse a layer ID across tabs.
#[derive(Clone, Copy)]
pub(super) struct Paper {
    pub(super) doc: photocraft_doc::DocId,
    // PCraft preserves DocId and LayerId. A reopened copy gets its own
    // Tracked source, stable across edits and tab changes, never serialized.
    source: u64,
    pub(super) layer: Option<photocraft_doc::LayerId>,
}

impl Paper {
    pub(super) fn matches(self, source: u64) -> bool {
        self.source == source
    }
}

const CHECK_LAYER: &str = "おとなに かみを みてもらってね";

const TARGET_KEY: &str = "tokapen.drawing.target";
pub(super) const LINE: &str = "おえかき";
pub(super) const COLOR: &str = "とかぺん・いろ";

// DocState's active layer is transient. Keep the child's last choice in
// native metadata, independent of later layer picks in the adult workspace.
// Selecting a role alone must be saved without creating a paint history step.
fn remember_role(st: &mut photocraft_engine::DocState, color: bool) {
    let saved = st.doc.metadata.text.iter().any(|(key, value)| key == TARGET_KEY && value == "color");
    if saved == color {
        return;
    }
    let metadata = &mut Arc::make_mut(st.doc_mut()).metadata.text;
    metadata.retain(|(key, _)| key != TARGET_KEY);
    if color {
        metadata.push((TARGET_KEY.into(), "color".into()));
    }
    if !st.is_dirty() {
        st.saved_revision = u64::MAX;
    }
}

pub(super) fn child_layers(doc: &Document) -> Result<(Option<LayerId>, Option<LayerId>), String> {
    let mut lines = doc.layers.iter().enumerate().filter(|(_, l)| l.name == LINE);
    let mut colors = doc.layers.iter().enumerate().filter(|(_, l)| l.name == COLOR);
    let line = lines.next();
    let color = colors.next();
    if lines.next().is_some()
        || colors.next().is_some()
        || line.is_some_and(|(_, l)| doc.is_background(l.id))
        || color.is_some_and(|(i, _)| i == 0 || line.is_none_or(|(j, _)| i >= j))
    {
        return Err(CHECK_LAYER.into());
    }
    Ok((line.map(|(_, l)| l.id), color.map(|(_, l)| l.id)))
}

pub(super) fn writable(doc: &Document, id: LayerId) -> Result<(), String> {
    let layer = doc.layer(id).ok_or(CHECK_LAYER)?;
    let locks = doc.effective_locks(id);
    if doc.is_background(id)
        || layer.surface().is_none()
        || !layer.visible
        || layer.opacity <= 0.
        || layer.fill_opacity <= 0.
        || locks.all
        || locks.pixels
        || locks.transparency
        || doc.quick_mask.is_some()
    {
        return Err(CHECK_LAYER.into());
    }
    Ok(())
}

impl State {
    pub(super) fn has_active_paper(&self, app: &PhotocraftApp) -> bool {
        app.session.active_tracked().is_some_and(|st| self.paper.is_some_and(|p| p.doc == st.doc.id && p.matches(st.source())))
    }

    pub(super) fn step_history(&mut self, app: &mut PhotocraftApp, redo: bool) -> Result<(), String> {
        if !self.has_active_paper(app) {
            return Err(CHECK_LAYER.into());
        }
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
        let st = app.session.active_tracked().ok_or(CHECK_LAYER)?;
        let doc = st.doc.id;
        let source = st.source();
        let remembered = self.paper.filter(|p| p.matches(source)).and_then(|p| p.layer);
        self.paper = Some(Paper { doc, source, layer: remembered });
        let (line, color) = child_layers(&st.doc)?;
        // Old sheets have no role metadata. Keep their one editable layer
        // without creating a colour layer or picking an adult overlay.
        let id = if let Some(id) = remembered {
            id
        } else if st.doc.metadata.text.iter().any(|(key, value)| key == TARGET_KEY && value == "color") {
            color.ok_or(CHECK_LAYER)?
        } else if let Some(id) = line {
            id
        } else {
            let mut layers = st.doc.layers.iter().filter(|l| !st.doc.is_background(l.id));
            let layer = layers.next().ok_or(CHECK_LAYER)?;
            if layers.next().is_some() || layer.name == "とかぺん・かみ" {
                return Err(CHECK_LAYER.into());
            }
            layer.id
        };
        self.paper = Some(Paper { doc, source, layer: Some(id) });
        writable(&st.doc, id)?;
        if st.active_layer != Some(id) || st.selected_layers() != [id] {
            app.run("layer.select", json!({"layer": id.0})).map_err(|_| CHECK_LAYER)?;
        }
        let st = app.session.active_mut().ok_or(CHECK_LAYER)?;
        remember_role(st, color == Some(id));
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
        if !self.has_active_paper(app) {
            return Err(CHECK_LAYER.into());
        }
        self.restore_target(app)?;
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

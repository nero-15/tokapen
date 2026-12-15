//! Bridge child tools and A4 sheets to PhotoCraft's document commands.
use super::{
    Scene, State,
    model::{Kit, Pen},
    screen,
};
use crate::{PhotocraftApp, state::Tool};
use serde_json::json;

/// The child's layer belongs to this document alone. Never reuse a layer ID across tabs.
#[derive(Clone, Copy)]
pub(super) struct Paper {
    pub(super) doc: photocraft_doc::DocId,
    layer: Option<photocraft_doc::LayerId>,
}

const CHECK_LAYER: &str = "おとなに かみを みてもらってね";

impl State {
    fn restore_target(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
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
        self.kit = Kit::default();
        self.resume(app)
    }

    pub(super) fn resume(&mut self, app: &mut PhotocraftApp) -> Result<(), String> {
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

impl Kit {
    pub(super) fn apply(&self, app: &mut PhotocraftApp) -> Result<(), String> {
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

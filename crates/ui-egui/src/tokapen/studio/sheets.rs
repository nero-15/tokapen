use super::*;
use photocraft_doc::{Layer, Rect as Area};
const LINE: &str = "おえかき";
const PAINT: &str = "とかぺん・いろ";
const CHECK: &str = "おとなに かみを みてもらってね";
impl State {
    pub(super) fn color_layer(&self, app: &PhotocraftApp) -> bool {
        app.session.active().is_some_and(|st| st.active_layer.and_then(|id| st.doc.layer(id)).is_some_and(|l| l.name == PAINT))
    }
    pub(super) fn switch_layer(&mut self, app: &mut PhotocraftApp, color: bool) -> Result<(), String> {
        let st = app.session.active().ok_or(CHECK)?;
        let doc = &st.doc;
        let mut lines = doc.layers.iter().enumerate().filter(|(_, l)| l.name == LINE);
        let (index, line) = lines.next().ok_or(CHECK)?;
        let mut paints = doc.layers.iter().enumerate().filter(|(_, l)| l.name == PAINT);
        let paint = paints.next();
        if index == 0 || lines.next().is_some() || paints.next().is_some() || paint.is_some_and(|(i, _)| i >= index || i == 0) {
            return Err(CHECK.into());
        }
        let line = line.id;
        let target = if !color {
            line
        } else if let Some((_, p)) = paint {
            p.id
        } else {
            app.session
                .edit("いろ", |doc, active| {
                    let id = doc.insert_below(Some(line), Layer::raster(PAINT, doc.pixel_format()));
                    *active = Some(id);
                    Ok(id)
                })
                .map_err(|_| CHECK)?
        };
        let previous = self.paper;
        self.paper.as_mut().ok_or(CHECK)?.layer = Some(target);
        if let Err(e) = self.restore_target(app) {
            self.paper = previous;
            return Err(e);
        }
        Ok(())
    }
    pub(super) fn paper_choices(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        if top(ui, "かみを えらぼう") {
            self.studio.reset();
            return Ok(());
        }
        let a = ui.max_rect();
        let w = (a.width() / 3.).min(210.);
        let h = ((a.height() - 200.) / 2.).min(150.);
        for (i, name) in ["しろ", "よぞら", "ももいろ", "ざらざら", "ますめ", "ますめ（ガイド）"].into_iter().enumerate() {
            let r = Rect::from_center_size(a.center() + vec2((i % 3) as f32 * w - w, ((i / 3) as f32 - 0.5) * h - 16.), vec2(w - 10., h - 10.));
            let box_rect = Rect::from_min_max(r.min, r.max - vec2(0., 36.));
            ui.painter().rect_filled(
                box_rect,
                6.,
                [
                    Color32::WHITE,
                    Color32::from_rgb(23, 39, 86),
                    Color32::from_rgb(255, 225, 226),
                    Color32::from_rgb(245, 232, 197),
                    Color32::WHITE,
                    Color32::WHITE,
                ][i],
            );
            if i >= 4 {
                grid(ui, box_rect, 16.);
            }
            if action(ui, Rect::from_min_size(r.left_bottom() - vec2(0., 36.), vec2(r.width(), 36.)), name, self.studio.paper_choice == i)
                || ui.interact(box_rect, ui.scope_id().with(("paper", i)), egui::Sense::click()).clicked()
            {
                self.studio.paper_choice = i;
            }
        }
        let i = self.studio.paper_choice;
        ui.painter().text(
            a.center_bottom() - vec2(0., 88.),
            Align2::CENTER_CENTER,
            if i == 5 { "ガイドは えに のこらないよ" } else { "しゃしんは かみの したに のこるよ" },
            FontId::proportional(16.),
            screen::INK,
        );
        if action(ui, Rect::from_center_size(a.center_bottom() - vec2(0., 40.), vec2(246., 50.)), "この かみに する", true) {
            if i != 5 {
                replace(app, i)?;
            }
            self.studio.grid = i == 5;
            self.studio.reset();
        }
        Ok(())
    }
}
pub(super) fn replace(app: &mut PhotocraftApp, i: usize) -> Result<(), String> {
    const STOCK: &str = "とかぺん・かみ";
    let st = app.session.active().ok_or(CHECK)?;
    let doc = &st.doc;
    let (w, h) = (doc.size.width, doc.size.height);
    if w as u64 * h as u64 > 16_000_000 || doc.layers.len() < 2 {
        return Err(CHECK.into());
    }
    let mut old = doc.layers.iter().enumerate().filter(|(_, l)| l.name == STOCK);
    let id = if let Some((index, l)) = old.next() {
        if index != 1 || old.next().is_some() || !l.visible || l.surface().is_none() || doc.effective_locks(l.id).all || doc.effective_locks(l.id).pixels {
            return Err(CHECK.into());
        }
        Some(l.id)
    } else {
        None
    };
    let mut stock = Layer::raster(STOCK, doc.pixel_format());
    let s = stock.surface_mut().ok_or(CHECK)?;
    let base = [[1.; 4], [0.09, 0.15, 0.34, 1.], [1., 0.88, 0.89, 1.], [0.96, 0.91, 0.77, 1.], [1.; 4]][i];
    s.fill_rect(Area::from_xywh(0, 0, w, h), &base);
    if i == 4 {
        for x in (0..w).step_by(96) {
            s.fill_rect(Area::from_xywh(x as i32, 0, 2.min(w - x), h), &[0.72, 0.83, 0.89, 1.]);
        }
        for y in (0..h).step_by(96) {
            s.fill_rect(Area::from_xywh(0, y as i32, w, 2.min(h - y)), &[0.72, 0.83, 0.89, 1.]);
        }
    } else if i == 3 {
        let mut seed = 197u32;
        let mut row = Vec::with_capacity(w as usize * 4);
        for y in 0..h {
            row.clear();
            for _ in 0..w {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let d = (seed >> 24) as f32 / 2550.;
                row.extend([0.99 - d, 0.94 - d, 0.8 - d, 1.]);
            }
            s.write_region(Area::from_xywh(0, y as i32, w, 1), &row);
        }
    }
    app.session
        .edit("かみ", move |doc, _| {
            if let Some(id) = id {
                doc.remove(id);
            }
            doc.insert_above(Some(doc.layers[0].id), stock);
            Ok(())
        })
        .map_err(|_| CHECK.into())
}
pub(crate) fn grid(ui: &Ui, r: Rect, cell: f32) {
    let c = Color32::from_rgba_unmultiplied(54, 110, 155, 72);
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    for n in 0..=(r.width() / cell) as usize {
        p.vline(r.left() + cell * n as f32, r.y_range(), (1., c));
    }
    for n in 0..=(r.height() / cell) as usize {
        p.hline(r.x_range(), r.top() + cell * n as f32, (1., c));
    }
}

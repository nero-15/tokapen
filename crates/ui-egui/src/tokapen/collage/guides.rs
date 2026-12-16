use super::*;

fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Vec<Pos2> {
    (0..=72)
        .map(|i| {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 72.).sin_cos();
            pos2(x + c * rx, y + s * ry)
        })
        .collect()
}

// All guide paths live in a 160 × 96 design space.
fn paths(subject: usize) -> Vec<Vec<Pos2>> {
    match subject {
        0 => vec![
            oval(92., 48., 62., 43.),
            vec![pos2(34., 42.), pos2(4., 8.), pos2(4., 88.), pos2(34., 54.)],
            oval(124., 38., 6., 6.),
            vec![pos2(130., 60.), pos2(137., 64.), pos2(144., 60.)],
        ],
        1 => {
            let mut flower = vec![oval(80., 33., 10., 10.)];
            for i in 0..6 {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 6.).sin_cos();
                flower.push(oval(80. + c * 21., 33. + s * 21., 11., 11.));
            }
            flower.push(vec![pos2(80., 60.), pos2(80., 91.)]);
            flower.push(oval(94., 77., 14., 6.));
            flower
        }
        _ => vec![
            vec![
                pos2(17., 66.),
                pos2(17., 41.),
                pos2(42., 41.),
                pos2(59., 17.),
                pos2(101., 17.),
                pos2(121., 41.),
                pos2(142., 41.),
                pos2(142., 66.),
                pos2(17., 66.),
            ],
            oval(48., 70., 14., 14.),
            oval(114., 70., 14., 14.),
            vec![pos2(65., 25.), pos2(96., 25.), pos2(109., 41.), pos2(54., 41.), pos2(65., 25.)],
        ],
    }
}
#[derive(Default)]
pub(super) struct Guide {
    reference: Option<(Item, TextureHandle)>,
    zoom: bool,
    left: bool,
    hidden: bool,
    subject: usize,
    step: usize,
    template: bool,
}
impl Guide {
    pub fn reference(ctx: &Context, doc: &Document, source: Item) -> Self {
        Self { reference: Some((source, texture(ctx, doc, 1100))), ..Default::default() }
    }
    pub fn fish() -> Self {
        Self { template: true, ..Default::default() }
    }
    pub fn show(&mut self, state: &mut State, app: &mut PhotocraftApp, ui: &mut Ui, l: &Layout) -> Result<Option<Page>, String> {
        let mut pane = l.pane;
        let size = dims(&app.session.active().ok_or(FAIL)?.doc);
        let idle = app.live_stroke.is_none();
        let r = fit(pane.shrink(8. * l.s), size);
        let design = fit(r, vec2(160., 96.));
        if let Some((source, reference)) = &self.reference {
            let available = source.available(state);
            if !available {
                // Keep routing a live pen to its original canvas until release.
                // The revoked image is suppressed immediately.
                if idle {
                    return Ok(Some(Page::Menu));
                }
            }
            l.title(ui, "おてほん");
            if l.btn(ui, 2, if self.hidden { "みせる" } else { "かくす" }, !self.hidden) && idle {
                self.hidden = !self.hidden;
            }
            if l.btn(ui, 3, "ひだりに", self.left) && idle {
                self.left = true;
            }
            if l.btn(ui, 4, "みぎに", !self.left) && idle {
                self.left = false;
            }
            if l.btn(ui, 5, if self.zoom { "ちいさく" } else { "おおきく" }, self.zoom) {
                self.zoom = !self.zoom;
            }
            if !self.hidden {
                let narrow = ui.max_rect().width() < 760.;
                let mut preview = pane;
                if !narrow {
                    if self.left {
                        preview.set_width(pane.width() * 0.33);
                        pane.set_left(preview.right() + 6. * l.s);
                    } else {
                        preview.set_left(pane.right() - pane.width() * 0.33);
                        pane.set_right(preview.left() - 6. * l.s);
                    }
                }
                let mut area = fit(preview, reference.size_vec2());
                if self.zoom {
                    area = Rect::from_center_size(area.center(), area.size() * 1.8);
                }
                if available {
                    ui.painter().with_clip_rect(preview).image(reference.id(), area, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);
                }
                if narrow {
                    return Ok(None);
                }
            }
        } else if self.template {
            l.title(ui, "さかなに いろや もようを かこう");
            for (i, text) in ["およがせる", "シールにする"].into_iter().enumerate() {
                if l.btn(ui, 2 + i, text, true) && idle {
                    let st = app.session.active().ok_or(FAIL)?;
                    let fish = play::decorated(&st.doc, st.active_layer.ok_or(FAIL)?)?;
                    if i == 1 {
                        files::register(&book(false), &fish).map_err(|_| FAIL)?;
                        return Ok(Some(Page::Menu));
                    }
                    let mut sea = play::Sea::default();
                    sea.add(texture(ui.ctx(), &fish, 340));
                    return Ok(Some(Page::Sea(sea)));
                }
            }
        } else {
            l.title(ui, "なぞってみよう");
            for (i, name) in ["さかな", "はな", "くるま"].into_iter().enumerate() {
                if l.btn(ui, 2 + i, name, i == self.subject) && idle {
                    self.step = 0;
                    self.subject = i;
                }
            }
            let n = paths(self.subject).len();
            if l.half(ui, 5, 0, 2, "← まえ", false) {
                self.step = self.step.saturating_sub(1);
            }
            if l.half(ui, 5, 1, 2, "つぎ →", false) {
                self.step = (self.step + 1).min(n);
            }
            if l.btn(ui, 6, if self.hidden { "みせる" } else { "かくす" }, false) {
                self.hidden = !self.hidden;
            }
        }
        for (i, color) in [3, 10, 15, 22, 34, 43].into_iter().enumerate() {
            let cell = vec2(l.side.width() / 3., l.side.height() / 12.);
            let rect = Rect::from_min_size(l.side.min + cell * vec2((i % 3) as f32, 7. + (i / 3) as f32), cell).shrink(3. * l.s);
            let [r, g, b] = super::super::screen::COLORS[color];
            let rgb = Color32::from_rgb(r, g, b);
            ui.painter().circle(
                rect.center(),
                rect.height().min(rect.width()) * 0.4,
                rgb,
                Stroke::new(if state.kit.rgb() == [r, g, b] { 3. } else { 1. }, INK),
            );
            if ui.interact(rect, ui.make_persistent_id(("guide-color", i)), Sense::click()).clicked() && idle {
                state.kit.select(super::super::model::Pen::Ink);
                state.kit.color(color);
                state.kit.apply(app)?;
            }
        }
        if l.btn(ui, 9, "もどす", false) && idle {
            state.step_history(app, false)?;
        }
        if l.btn(ui, 10, "けしごむ", false) && idle {
            state.kit.select(super::super::model::Pen::Eraser);
            state.kit.apply(app)?;
        }
        state.paint_pane(app, ui, pane, l.s);
        if self.reference.is_none() && !self.hidden {
            let steps = paths(self.subject);
            for (i, path) in steps.iter().enumerate() {
                if !self.template && i != self.step {
                    continue;
                }
                let pts = path.iter().map(|p| design.min + design.size() * (p.to_vec2() / vec2(160., 96.))).collect::<Vec<_>>();
                ui.painter().extend(egui::Shape::dashed_line(&pts, Stroke::new(2., EDGE), 6., 5.));
                if !self.template {
                    ui.painter().circle(pts[0], 7. * l.s, SUN, Stroke::new(1., INK));
                }
            }
        }
        Ok(None)
    }
}

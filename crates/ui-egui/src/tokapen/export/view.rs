use super::*;
use egui::{Align, DragValue, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, UiBuilder, pos2};

pub(super) enum Action {
    None,
    Back,
    Choose,
    Save,
}
pub(super) struct Drag {
    start: Pos2,
    initial: Area,
    handle: Option<usize>,
}

fn panel(ui: &mut Ui, rect: Rect) -> Ui {
    let mut page = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    page.set_clip_rect(rect);
    page.spacing_mut().item_spacing = vec2(7., 8.);
    page.spacing_mut().interact_size.y = 34.;
    page
}

impl Preview {
    pub(super) fn ui(&mut self, ui: &mut Ui, grants: &mut Option<Grant>) -> Action {
        let full = ui.max_rect().shrink(12.);
        let mut outcome = Action::None;
        let mut top = panel(ui, Rect::from_min_size(full.min, vec2(full.width(), 50.)));
        top.horizontal(|ui| {
            if action(ui, "もどる", false, 106.) {
                outcome = Action::Back;
            }
            heading(ui, if self.choosing { "保存先を選ぶ" } else { "書き出し" });
            if full.width() > 660. {
                ui.label("元の作品はそのまま残ります");
            }
        });
        let body = Rect::from_min_max(full.min + vec2(0., 57.), full.max);
        let (paper, controls) = if full.width() < 695. {
            let y = body.top() + body.height() * 0.38;
            (Rect::from_min_max(body.min, pos2(body.right(), y - 8.)), Rect::from_min_max(pos2(body.left(), y), body.max))
        } else {
            let x = body.right() - (body.width() * 0.45).clamp(410., 520.);
            (Rect::from_min_max(body.min, pos2(x - 12., body.bottom())), Rect::from_min_max(pos2(x, body.top()), body.max))
        };
        ui.painter().rect_filled(paper, 14., Color32::from_rgb(224, 235, 243));
        ui.painter().rect_filled(controls, 14., Color32::WHITE);
        let inner = controls.shrink(14.);
        let mut fields = panel(ui, Rect::from_min_max(inner.min, inner.max - vec2(0., 84.)));
        egui::ScrollArea::vertical().id_salt(("export-fields", self.choosing)).auto_shrink([false, false]).show(&mut fields, |ui| {
            if self.choosing {
                self.panel.fields(ui, self.kind, grants);
                ui.label(format!("{}　{} × {} px", self.kind.label(), self.plan.size[0], self.plan.size[1]));
            } else {
                self.settings(ui);
            }
        });
        let mut preview = panel(ui, paper.shrink(14.));
        if self.plan.validate().is_ok() {
            self.preview(&mut preview);
        } else {
            preview.label(self.plan.validate().unwrap_err());
            let [w, h] = self.plan.source;
            preview.label(format!("原寸 {w} × {h} px で書き出せます。"));
        }
        let mut footer = panel(ui, Rect::from_min_max(pos2(inner.left(), inner.bottom() - 82.), inner.max));
        let can_save = self.plan.validate().is_ok() && (!self.choosing || self.panel.name.is_empty() || files::valid_name(&self.panel.name));
        let [w, h] = self.plan.size;
        let msg = if let Some(error) = self.retry {
            error
        } else if !can_save && !self.choosing {
            self.plan.validate().err().unwrap_or(plan::LIMIT)
        } else if self.choosing {
            "確認してから書き出します。"
        } else if w > self.plan.area().w || h > self.plan.area().h {
            "拡大すると線が粗くなることがあります。"
        } else {
            "画像サイズを変えても元の絵は変わりません。"
        };
        footer.label(RichText::new(msg).size(14.).color(INK));
        footer.add_enabled_ui(can_save, |ui| {
            if action(ui, if self.choosing { "書き出す" } else { "保存先を選ぶ" }, true, ui.available_width()) {
                outcome = if self.choosing { Action::Save } else { Action::Choose };
            }
        });
        outcome
    }

    fn settings(&mut self, ui: &mut Ui) {
        heading(ui, "ファイル形式");
        ui.horizontal_wrapped(|ui| {
            for kind in FORMATS {
                if option(ui, kind.label(), kind == self.kind) {
                    self.kind = kind;
                }
            }
        });
        ui.label(format!(".{}　{}", self.kind.ext(), self.kind.hint()));
        if self.kind == Kind::WebP {
            ui.checkbox(&mut self.plan.lossless, "可逆圧縮（画質を保つ）");
            if !self.plan.lossless {
                ui.label("非可逆圧縮（容量を抑える）");
            }
        }
        if self.kind == Kind::Jpeg || (self.kind == Kind::WebP && !self.plan.lossless) {
            ui.add(egui::Slider::new(&mut self.plan.quality, 1..=100).text("画質"));
        }
        if self.kind.alpha() && self.ink.is_some() {
            ui.checkbox(&mut self.plan.transparent, "描いた部分だけ（背景を透明に）");
        }
        if self.kind == Kind::Pdf {
            ui.horizontal_wrapped(|ui| {
                for (value, label) in [(Paper::A4, "A4"), (Paper::A5, "A5"), (Paper::Postcard, "はがき")] {
                    if option(ui, label, self.plan.paper == value) {
                        self.plan.paper = value;
                    }
                }
                if option(ui, "横", !self.plan.portrait) {
                    self.plan.portrait = false;
                }
                if option(ui, "縦", self.plan.portrait) {
                    self.plan.portrait = true;
                }
            });
            let (w, h) = self.plan.paper.mm(self.plan.portrait);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{w} × {h} mm　余白"));
                ui.add(DragValue::new(&mut self.plan.margin).range(0..=30).suffix(" mm"));
            });
        }
        ui.separator();
        heading(ui, "使い方を選ぶ");
        ui.horizontal_wrapped(|ui| {
            if option(ui, "原寸", self.plan.source == self.plan.size && self.plan.crop.is_none()) {
                self.plan.reset();
            }
            if option(ui, "正方形", self.plan.size == [1080, 1080]) {
                self.plan.preset([1080, 1080]);
            }
            if option(ui, "壁紙", matches!(self.plan.size, [1920, 1080] | [1080, 1920])) {
                self.plan.preset([1920, 1080]);
            }
            if option(ui, "縦横を入替", false) {
                self.plan.flip();
            }
            if option(ui, "印刷用", self.kind == Kind::Pdf) {
                self.kind = Kind::Pdf;
                self.plan.reset();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if option(ui, "全体を入れる", self.plan.crop.is_none()) {
                self.plan.crop = None;
            }
            if option(ui, "切り抜く", self.plan.crop.is_some()) {
                self.plan.crop = Some(Area::fit(self.plan.source, self.plan.size));
            }
            if option(ui, "全体に戻す", false) {
                self.plan.reset();
            }
        });
        if self.plan.crop.is_some() {
            ui.horizontal_wrapped(|ui| {
                for (label, ratio) in [("原寸比", self.plan.source), ("1:1", [1, 1]), ("4:3", [4, 3]), ("16:9", [16, 9])] {
                    if option(ui, label, false) {
                        let area = Area::fit(self.plan.source, ratio);
                        self.plan.crop = Some(area);
                        self.plan.size = area.size();
                        self.plan.ratio = Some(ratio);
                    }
                }
                if option(ui, "自由", self.plan.ratio.is_none()) {
                    self.plan.ratio = None;
                }
            });
            self.offset_fields(ui);
        }
        ui.separator();
        heading(ui, "画像サイズ");
        ui.horizontal_wrapped(|ui| {
            for side in [0, 1] {
                let mut n = self.plan.size[side];
                ui.label(if side == 0 { "幅" } else { "高さ" });
                if ui.add(DragValue::new(&mut n).range(1..=32766).speed(4).suffix(" px")).changed() {
                    self.plan.change_side(side, n);
                }
            }
            let mut locked = self.plan.ratio.is_some();
            if ui.checkbox(&mut locked, "比率固定").changed() {
                self.plan.ratio = locked.then_some(self.plan.size);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, m, d) in [("半分", 1, 2), ("等倍", 1, 1), ("2倍", 2, 1)] {
                let mut plan = self.plan;
                plan.scale(m, d);
                let valid = plan.validate().is_ok();
                if ui.add_enabled(valid, button(label, self.plan.size == plan.size)).on_disabled_hover_text(plan::LIMIT).clicked() {
                    self.plan = plan;
                }
                if !valid && m == 2 {
                    ui.label("2倍は画素数の上限を超えます。");
                }
            }
        });
    }

    fn offset_fields(&mut self, ui: &mut Ui) {
        let [w, h] = self.plan.source;
        let Some(a) = &mut self.plan.crop else { return };
        ui.horizontal_wrapped(|ui| {
            ui.label("左");
            ui.add(DragValue::new(&mut a.x).range(0..=w - a.w));
            ui.label("上");
            ui.add(DragValue::new(&mut a.y).range(0..=h - a.h));
            ui.label("切り抜く幅");
            let mut width = a.w;
            let mut height = a.h;
            let changed = ui.add(DragValue::new(&mut width).range(1..=w - a.x)).changed();
            ui.label("高さ");
            let other = ui.add(DragValue::new(&mut height).range(1..=h - a.y)).changed();
            if changed || other {
                if let Some(ratio) = self.plan.ratio {
                    let limit = if changed { [width, h - a.y] } else { [w - a.x, height] };
                    let fit = Area::fit(limit, ratio);
                    a.w = fit.w;
                    a.h = fit.h;
                } else {
                    a.w = width;
                    a.h = height;
                    self.plan.size = [width, height];
                }
            }
        });
    }

    fn preview(&mut self, ui: &mut Ui) {
        let region = ui.max_rect();
        let stage = Rect::from_min_max(region.min, region.max - vec2(0., 36.));
        if !stage.is_positive() {
            return;
        }
        let [w, h] = self.plan.size;
        let [sw, sh] = self.plan.source;
        let tex = self.layers().1.id();
        let transparent = self.kind.alpha() && self.plan.transparent;
        let full = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let editing = !self.choosing && self.plan.crop.is_some();
        let desc = if editing {
            let paper = fit(stage, sw as f32, sh as f32);
            backing(ui, paper, transparent);
            ui.painter().image(tex, paper, full, Color32::WHITE);
            self.crop_handle(ui, paper);
            "枠で移動、四隅で拡大・縮小".to_owned()
        } else {
            let area = self.plan.area();
            let out = if self.kind == Kind::Pdf {
                let (pw, ph) = self.plan.points();
                let sheet = fit(stage, pw as f32, ph as f32);
                ui.painter().rect_filled(sheet, 0., Color32::WHITE);
                let (_, _, rw, rh) = image::place(w, h, (pw, ph), self.plan.paper_margin());
                Rect::from_center_size(sheet.center(), vec2(sheet.width() * (rw / pw) as f32, sheet.height() * (rh / ph) as f32))
            } else {
                fit(stage, w as f32, h as f32)
            };
            backing(ui, out, transparent);
            let [x, y, cw, ch] = self.plan.content();
            let bounds = map(out, [w, h], Area { x, y, w: cw, h: ch });
            ui.painter().image(tex, bounds, map(full, self.plan.source, area), Color32::WHITE);
            format!("原画 {sw} × {sh} px　→　{w} × {h} px")
        };
        ui.painter().text(region.center_bottom() - vec2(0., 12.), egui::Align2::CENTER_CENTER, desc, egui::FontId::proportional(14.), INK);
    }
    fn crop_handle(&mut self, ui: &mut Ui, paper: Rect) {
        let src = self.plan.source;
        let mut a = self.plan.area();
        let frame = map(paper, src, a);
        let response = ui.interact(paper.expand(10.), ui.make_persistent_id("tokapen-crop"), Sense::click_and_drag());
        let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom()];
        if response.drag_started()
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
        {
            let handle = corners.iter().position(|p| p.distance(start) <= 16.);
            if handle.is_some() || frame.contains(start) {
                self.drag = Some(Drag { start, initial: a, handle });
            }
        }
        if let Some(drag) = &self.drag
            && let Some(pos) = response.interact_pointer_pos()
        {
            let dx = ((pos.x - drag.start.x) * src[0] as f32 / paper.width()).round() as i32;
            let dy = ((pos.y - drag.start.y) * src[1] as f32 / paper.height()).round() as i32;
            a = adjust(drag.initial, drag.handle, src, dx, dy, self.plan.ratio);
            if drag.handle.is_some() && self.plan.ratio.is_none() {
                self.plan.size = a.size();
            }
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        if response.has_focus() {
            use egui::Key;
            let (x, y) = ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32,
                    i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32,
                )
            });
            a.move_to([a.x as i32 + x, a.y as i32 + y], src);
        }
        self.plan.crop = Some(a);
        let frame = map(paper, src, a);
        let painter = ui.painter();
        for r in [
            Rect::from_min_max(paper.min, pos2(frame.left(), paper.bottom())),
            Rect::from_min_max(pos2(frame.right(), paper.top()), paper.max),
            Rect::from_min_max(pos2(frame.left(), paper.top()), frame.right_top()),
            Rect::from_min_max(frame.left_bottom(), pos2(frame.right(), paper.bottom())),
        ] {
            if r.is_positive() {
                painter.rect_filled(r, 0., Color32::from_rgba_unmultiplied(28, 61, 96, 140));
            }
        }
        painter.rect_stroke(frame, 0., Stroke::new(2., EDGE), StrokeKind::Inside);
        for p in [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom()] {
            painter.circle(p, 7., Color32::WHITE, Stroke::new(2., EDGE));
        }
    }
}

pub(super) fn adjust(mut a: Area, corner: Option<usize>, src: [u32; 2], dx: i32, dy: i32, ratio: Option<[u32; 2]>) -> Area {
    let Some(corner) = corner else {
        a.move_to([a.x as i32 + dx, a.y as i32 + dy], src);
        return a;
    };
    let left = matches!(corner, 0 | 3);
    let top = matches!(corner, 0 | 1);
    let anchor_x = if left { a.x + a.w } else { a.x };
    let anchor_y = if top { a.y + a.h } else { a.y };
    let w = (a.w as i32 + if left { -dx } else { dx }).clamp(1, if left { anchor_x } else { src[0] - anchor_x } as i32) as u32;
    let h = (a.h as i32 + if top { -dy } else { dy }).clamp(1, if top { anchor_y } else { src[1] - anchor_y } as i32) as u32;
    let [w, h] = ratio.map_or([w, h], |r| Area::fit([w, h], r).size());
    Area { x: if left { anchor_x - w } else { anchor_x }, y: if top { anchor_y - h } else { anchor_y }, w, h }
}

fn fit(rect: Rect, w: f32, h: f32) -> Rect {
    Rect::from_center_size(rect.center(), vec2(w, h) * (rect.width() / w).min(rect.height() / h))
}
fn map(rect: Rect, src: [u32; 2], a: Area) -> Rect {
    let x = rect.width() / src[0] as f32;
    let y = rect.height() / src[1] as f32;
    Rect::from_min_size(rect.min + vec2(a.x as f32 * x, a.y as f32 * y), vec2(a.w as f32 * x, a.h as f32 * y))
}
fn backing(ui: &Ui, rect: Rect, transparent: bool) {
    let painter = ui.painter();
    painter.rect_filled(rect, 0., Color32::WHITE);
    if transparent {
        let size = 16.;
        for y in 0..(rect.height() / size).ceil() as usize {
            for x in (y % 2..(rect.width() / size).ceil() as usize).step_by(2) {
                let tile = Rect::from_min_size(rect.min + vec2(x as f32, y as f32) * size, vec2(size, size));
                painter.rect_filled(rect.intersect(tile), 0., Color32::from_gray(219));
            }
        }
    }
}

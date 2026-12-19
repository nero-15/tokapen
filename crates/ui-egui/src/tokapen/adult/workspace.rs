//! The studio uses PhotoCraft's own command dispatcher, tools, dock and document history.
//! Queue actions until the end of the shell pass so a switch cannot invalidate a visible pane.
use super::{Action, EDGE, INK, SKY, TEAL, blocked, describe, import::Source, waiting};
use crate::{
    PhotocraftApp, panel_docking,
    tokapen::{backgrounds, screen, typography},
};
use craft::{
    behavior::dock::Action as Dock,
    ui::shell::{AppShell, Slot, SlotSize},
};
use egui::{Align2, Color32, Context, FontId, Key, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

const WHITE: Color32 = Color32::WHITE;
const LINE: Color32 = Color32::from_rgb(202, 219, 231);
const PAPER: Color32 = Color32::from_rgb(244, 249, 252);

impl PhotocraftApp {
    pub(crate) fn studio_overlay(&self) -> bool {
        self.tokapen.as_ref().is_some_and(|s| s.adult_menu.search_open || s.adult_menu.import.is_some() || s.photo_job.is_some())
    }

    // Child imports only borrow the desktop file service. Keep document names, menus and
    // other tabs out of the backdrop while the picker and its review are open.
    pub(crate) fn studio_child_import(&mut self, ui: &mut Ui) -> bool {
        if !self.tokapen.as_ref().and_then(|s| s.adult_menu.import.as_ref()).is_some_and(|i| i.from_album) {
            return false;
        }
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, PAPER);
        brand(ui, Rect::from_min_size(area.min + vec2(16., 12.), vec2(126., 36.)));
        // Non-native chooser and picker recovery use the regular dialog host.
        crate::dialogs::run(self, ui);
        if self.dialog_open() {
            crate::shortcuts::escape_keys(self, ui.ctx());
        }
        true
    }

    pub(crate) fn studio_keys(&mut self, ctx: &Context) -> bool {
        if self.tokapen.is_none() || self.dialog_open() {
            return false;
        }
        if self.studio_overlay() {
            return true;
        }
        if !self.file_dialog_open()
            && !ctx.text_edit_focused()
            && self.ui.text_edit.is_none()
            && !ctx.any_popup_open()
            && self.live_stroke.is_none()
            && !craft::ui::runtime::focus::keyboard_in_menu(ctx)
            && ctx.input_mut(|i| !i.modifiers.alt && i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P))
        {
            if let Some(s) = self.tokapen.as_mut() {
                s.adult_menu.show_search(ctx);
            }
            return true;
        }
        false
    }

    pub(crate) fn studio_shell<'a>(&self, shell: AppShell<'a, Self>) -> AppShell<'a, Self> {
        if self.tokapen.is_none() {
            return shell;
        }
        // A named top slot reserves the strip above the tool options and document tabs.
        shell.top(Slot::new("tokapen-studio").label("スタジオ").size(SlotSize::Content), |_| None, |ui, _, app| app.studio_header(ui))
    }

    fn studio_offer(&mut self, action: Action) {
        if !self.studio_overlay()
            && !self.dialog_open()
            && !self.file_dialog_open()
            && self.discard.is_none()
            && let Some(s) = self.tokapen.as_mut()
        {
            s.adult_menu.pending = Some(action);
        }
    }

    fn studio_header(&mut self, ui: &mut Ui) {
        if let Some(s) = self.tokapen.as_mut() {
            s.adult_menu.header_pass = Some(ui.ctx().cumulative_pass_nr());
        }
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(bar, 0, WHITE);
        p.hline(bar.x_range(), bar.bottom() - 1., (1., LINE));
        let edit = self.session.active().is_some();
        let width = bar.width();
        let gutter = if width >= 620. { 10. } else { 5. };
        let mut x = bar.left() + gutter;
        let mut cell = |w: f32| {
            let r = Rect::from_min_size(pos2(x, bar.top() + 6.), vec2(w, 33.));
            x += w + 5.;
            r
        };
        let dialog = (self.file_dialog_open() || self.discard.is_some() || self.dialog_open()).then_some("開いている画面を閉じてください。");
        if chip(ui, cell(120.), "子ども画面へ", Face::Back, dialog).clicked() {
            self.studio_offer(Action::Child);
        }
        if width >= 560. {
            let logo = cell(if width >= 1_130. { 160. } else { 80. });
            if edit && logo.width() > 100. {
                brand(ui, Rect::from_min_size(logo.left_center() - vec2(0., 11.), vec2(78., 22.)));
            }
            p.text(logo.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, "スタジオ", FontId::proportional(16.), INK);
        }
        if chip(ui, cell(95.), "機能一覧", Face::Find, dialog)
            .on_hover_text(if cfg!(target_os = "macos") { "機能を検索  ⌘⇧P" } else { "機能を検索  Ctrl+Shift+P" })
            .clicked()
        {
            self.studio_offer(Action::Search);
        }
        if edit {
            let wait = waiting(self, false);
            if width >= 935. {
                for (w, label, source) in [(86., "写真を選ぶ", Source::Files), (120., "フォルダから追加", Source::Folder)] {
                    if chip(ui, cell(w), label, Face::Plain, wait).on_hover_text("子ども用の写真に追加").clicked() {
                        self.studio_offer(Action::Import(source));
                    }
                }
            }
            let mut right = bar.right() - gutter;
            for (min, w, label, cmd) in [
                (430., 78., "書き出し", "file.export.exportAs"),
                (430., 50., "保存", "file.saveAs"),
                (1_130., 96., "画像を開く", "file.open"),
                (620., 68., "やり直す", "edit.redo"),
                (620., 43., "戻す", "edit.undo"),
            ] {
                if width < min {
                    continue;
                }
                let r = Rect::from_min_size(pos2(right - w, bar.top() + 6.), vec2(w, 33.));
                let why = blocked(self, cmd, wait);
                let face = if cmd == "file.export.exportAs" { Face::Primary } else { Face::Plain };
                let response = chip(ui, r, label, face, why);
                if response.clicked() {
                    self.studio_offer(Action::Run(cmd));
                }
                if cmd == "file.saveAs" {
                    response.on_hover_text("別名で保存して元の画像を残す");
                }
                right -= w + 5.;
            }
            if width >= 740. {
                for (w, label, action, on) in [
                    (60., "パネル", Action::ToggleInspector, inspector_expanded(self).unwrap_or(false)),
                    (46., "道具", Action::ToggleTools, panel_docking::is_shown(self, "toolbar")),
                ] {
                    let r = Rect::from_min_size(pos2(right - w, bar.top() + 6.), vec2(w, 33.));
                    if chip(ui, r, label, Face::Panel(on), None).clicked() {
                        self.studio_offer(action);
                    }
                    right -= w + 5.;
                }
            }
        }
        if let Some(msg) = self.tokapen.as_ref().and_then(|s| s.adult_menu.status) {
            ui.label(RichText::new(msg).size(14.).color(INK).background_color(SKY));
        }
    }

    // A full-screen canvas or Tab may hide the entire shell, including its top slots.
    pub(super) fn studio_hidden_header(&mut self, ctx: &Context) {
        if self.studio_overlay() || self.tokapen.as_ref().is_none_or(|s| s.adult_menu.header_pass == Some(ctx.cumulative_pass_nr())) {
            return;
        }
        egui::Area::new(egui::Id::unique("studio-hidden-return")).movable(false).anchor(Align2::LEFT_TOP, vec2(8., 8.)).show(ctx, |ui| {
            if ui.add(super::button("子ども画面へ", false)).clicked() {
                self.studio_offer(Action::Child);
            }
            if let Some(msg) = self.tokapen.as_ref().and_then(|s| s.adult_menu.status) {
                ui.label(RichText::new(msg).color(INK).background_color(SKY));
            }
        });
    }

    pub(crate) fn studio_photo_actions(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let wait = waiting(self, false);
            let reason = blocked(self, "image.adjustments.brightnessContrast", wait);
            let adjust = ui.add_enabled(reason.is_none(), egui::Button::new("明るさ"));
            describe(ui, &adjust, reason);
            if adjust.clicked() {
                self.studio_offer(Action::Run("image.adjustments.brightnessContrast"));
            }
            if ui.add_enabled(wait.is_none(), egui::Button::new("切り抜き")).clicked() {
                self.studio_offer(Action::Crop);
            }
        });
    }
}

fn inspector_expanded(app: &PhotocraftApp) -> Option<bool> {
    let layout = app.ui.docking.layout();
    let column = layout.column(&layout.place(&"layers".to_owned())?)?;
    panel_docking::is_shown(app, "properties").then_some(!column.iconic)
}

pub(super) fn toggle_inspector(app: &mut PhotocraftApp) -> Result<(), String> {
    // Respect custom workspaces and panel locks; never replace an entire dock with a preset.
    if let Some(expanded) = inspector_expanded(app) {
        let panel = "layers".to_owned();
        let mut changes = vec![Dock::set_iconic(panel.clone(), expanded)];
        if expanded {
            changes.push(Dock::resize_iconic(panel, None));
        }
        panel_docking::apply(app, changes)?;
    } else {
        for id in ["properties", "layers"] {
            panel_docking::show_panel(app, id, Some(true))?;
        }
    }
    Ok(())
}

enum Face {
    Back,
    Find,
    Panel(bool),
    Plain,
    Primary,
}

fn chip(ui: &Ui, r: Rect, label: &str, face: Face, why: Option<&str>) -> egui::Response {
    let hit = if let Face::Panel(on) = face {
        let hit = ui.interact(r, ui.make_persistent_id(("studio-panel", label)), Sense::click());
        hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, label));
        hit
    } else {
        screen::state_hit(ui, r, "", label, why.is_none(), None)
    };
    let p = ui.painter();
    let over = hit.hovered() || hit.has_focus();
    let (fill, color) = match face {
        _ if why.is_some() => (PAPER, EDGE),
        Face::Primary => (TEAL, WHITE),
        Face::Back | Face::Panel(true) => (SKY, TEAL),
        _ if over => (SKY, INK),
        Face::Find => (PAPER, INK),
        _ => (WHITE, INK),
    };
    let edge = if over {
        Stroke::new(1.5, TEAL)
    } else if matches!(face, Face::Find) {
        Stroke::new(1., LINE)
    } else {
        Stroke::NONE
    };
    p.rect(r, 8, fill, edge, StrokeKind::Inside);
    let c = r.left_center() + vec2(18., 0.);
    let line = Stroke::new(1.8, color);
    let icon = match face {
        Face::Back => {
            p.line_segment([c - vec2(7., 0.), c + vec2(7., 0.)], line);
            for y in [-6., 6.] {
                p.line_segment([c - vec2(7., 0.), c + vec2(-1., y)], line);
            }
            true
        }
        Face::Find => {
            p.circle_stroke(c - vec2(2., 2.), 5.6, line);
            p.line_segment([c + vec2(2., 2.), c + vec2(8., 8.)], line);
            true
        }
        _ => false,
    };
    p.text(r.center() + vec2(if icon { 10. } else { 0. }, 0.), Align2::CENTER_CENTER, label, FontId::proportional(14.), color);
    describe(ui, &hit, why);
    if let Some(msg) = why { hit.on_hover_text(msg) } else { hit }
}

fn brand(ui: &Ui, r: Rect) {
    let logo = include_bytes!("../../../../../assets/app-icon/logo.svg");
    if let Some(t) = backgrounds::cached(ui.ctx(), "logo", || egui_extras::image::load_svg_bytes(logo, &Default::default()).ok()) {
        crate::tokapen::home::image(ui, &t, r);
    }
}

// Only synthetic artwork is used here. The user's file history belongs to the file picker.
impl PhotocraftApp {
    pub(crate) fn studio_start(&mut self, ui: &mut Ui) {
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, 0, PAPER);
        let wait = waiting(self, false);
        let resume = self.session.active().is_some();
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical().id_salt("tokapen-studio-start").auto_shrink([false, false]).show(ui, |ui| {
            let narrow = ui.available_width() < 600.;
            let w = (ui.available_width() - 28.).clamp(242., if narrow { 370. } else { 730. });
            let half = if narrow { w } else { (w - 16.) * 0.5 };
            let h = if narrow { 602. } else { 374. };
            let (bounds, _) = ui.allocate_exact_size(vec2(ui.available_width(), room.height().max(h + 28.)), Sense::hover());
            let content = Rect::from_center_size(bounds.center(), vec2(w, h));
            let x = content.left();
            let y = content.top();
            let at = |dx, dy, width, height| Rect::from_min_size(pos2(x + dx, y + dy), vec2(width, height));
            if resume {
                if chip(ui, at(0., 8., w, 42.), "編集中の作品を再開", Face::Back, None).clicked() {
                    self.studio_offer(Action::Resume);
                }
            } else {
                brand(ui, at(0., 6., 130., 40.));
                if !narrow {
                    ui.painter().text(pos2(x + 150., y + 26.), Align2::LEFT_CENTER, "スタジオ", typography::heading(ui, 24.), INK);
                }
            }
            for (index, (label, detail, cmd)) in
                [("新しく描く", "ブラシ・図形・文字", "file.new"), ("画像を開く", "切り抜き・色の調整・文字入れ", "file.open")].into_iter().enumerate()
            {
                let (dx, dy) = match (index, narrow) {
                    (0, _) => (0., 0.),
                    (_, true) => (0., 229.),
                    _ => (half + 16., 0.),
                };
                let r = at(dx, 66. + dy, half, 214.);
                let why = blocked(self, cmd, wait);
                let hit = screen::state_hit(ui, r, cmd, label, why.is_none(), None);
                describe(ui, &hit, why);
                let p = ui.painter();
                let edge = if hit.hovered() || hit.has_focus() { Stroke::new(2., TEAL) } else { Stroke::new(1., LINE) };
                p.rect(r, 16, WHITE, edge, StrokeKind::Inside);
                let art = Rect::from_min_size(r.min + vec2(9., 9.), vec2(half - 18., 126.));
                if index == 0 {
                    shapes(p, art);
                } else {
                    landscape(p, art);
                }
                p.text(r.left_bottom() + vec2(20., -53.), Align2::LEFT_CENTER, label, typography::heading(ui, 20.), INK);
                p.text(r.left_bottom() + vec2(20., -24.), Align2::LEFT_CENTER, detail, FontId::proportional(14.), EDGE);
                p.text(r.right_bottom() - vec2(24., 53.), Align2::RIGHT_CENTER, "→", FontId::proportional(24.), TEAL);
                if hit.clicked() {
                    self.studio_offer(Action::Run(cmd));
                }
            }
            let add_y = h - 42.;
            ui.painter().text(pos2(x, y + add_y - 15.), Align2::LEFT_CENTER, wait.unwrap_or("子ども用の写真に追加"), FontId::proportional(14.), INK);
            let add_w = ((w - 8.) / 2.).min(176.);
            for (dx, label, source) in [(0., "写真を選ぶ", Source::Files), (add_w + 8., "フォルダから追加", Source::Folder)] {
                if chip(ui, at(dx, add_y, add_w, 38.), label, Face::Plain, wait).clicked() {
                    self.studio_offer(Action::Import(source));
                }
            }
        });
    }
}

fn shapes(p: &egui::Painter, art: Rect) {
    let c = art.center();
    p.rect_filled(art, 10, SKY);
    p.rect_filled(Rect::from_center_size(c - vec2(45., 6.), vec2(68., 68.)), 14, Color32::from_rgb(97, 179, 225));
    p.circle_filled(c + vec2(22., 5.), 41., Color32::from_rgb(255, 205, 100));
    let pts = vec![c + vec2(58., -23.), c + vec2(91., 34.), c + vec2(25., 34.)];
    p.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(250, 125, 122), Stroke::NONE));
    let selected = Rect::from_center_size(c - vec2(45., 6.), vec2(79., 79.));
    p.rect_stroke(selected, 0, (1.2, TEAL), StrokeKind::Inside);
    for pos in [selected.left_top(), selected.right_top(), selected.left_bottom(), selected.right_bottom()] {
        p.rect(Rect::from_center_size(pos, vec2(7., 7.)), 1, WHITE, (1., TEAL), StrokeKind::Inside);
    }
}

fn landscape(p: &egui::Painter, art: Rect) {
    let p = p.with_clip_rect(art);
    let c = art.center();
    p.rect_filled(art, 10, Color32::from_rgb(192, 229, 237));
    p.circle_filled(c + vec2(65., -25.), 20., Color32::from_rgb(255, 246, 189));
    for (offset, height, color) in [(-65., 46., Color32::from_rgb(65, 154, 158)), (73., 17., Color32::from_rgb(22, 99, 130))] {
        let base = art.bottom() - 10.;
        p.add(egui::Shape::convex_polygon(vec![pos2(art.left(), base), c + vec2(offset, -height), pos2(art.right(), base)], color, Stroke::NONE));
    }
    p.rect_filled(
        Rect::from_min_max(pos2(art.left(), art.bottom() - 11.), art.max),
        egui::CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 },
        Color32::from_rgb(22, 99, 130),
    );
    p.text(c + vec2(0., 24.), Align2::CENTER_CENTER, "Aa", FontId::proportional(44.), WHITE);
}

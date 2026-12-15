//! Adult shortcuts use the same gating, file pickers and dialogs as the desktop menus.
mod catalog;

use crate::{PhotocraftApp, menus};
use craft::keymap::CommandRef;
use egui::{Button, Color32, Frame, Id, RichText, Stroke, Ui, vec2};

const INK: Color32 = Color32::from_rgb(19, 44, 61);
const EDGE: Color32 = Color32::from_rgb(82, 112, 129);
const SKY: Color32 = Color32::from_rgb(228, 242, 249);
const TEAL: Color32 = Color32::from_rgb(12, 96, 122);

#[derive(Default)]
pub(super) struct MenuState {
    collapsed: bool,
    query: String,
    pub(super) status: Option<&'static str>,
}

enum Action {
    Close,
    Child,
    Photo,
    Reset,
    Run(&'static str),
}

fn button(label: &'static str, primary: bool) -> Button<'static> {
    let (text, fill) = if primary { (Color32::WHITE, TEAL) } else { (INK, Color32::WHITE) };
    Button::new(RichText::new(label).size(15.).color(text)).stroke(Stroke::new(1., EDGE)).fill(fill).corner_radius(8).min_size(vec2(0., 36.))
}

fn enabled(app: &PhotocraftApp, id: &str) -> bool {
    !app.dialog_open() && menus::is_enabled(app, id) && menus::allows(app, &CommandRef::new(id))
}

fn run(app: &mut PhotocraftApp, ctx: &egui::Context, id: &str) -> bool {
    enabled(app, id) && menus::invoke(app, ctx, id, serde_json::json!({})).is_ok()
}

impl MenuState {
    fn panel(&mut self, app: &PhotocraftApp, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let size = ui.ctx().content_rect().size();
        ui.set_width((size.x - 68.).clamp(240., 740.));
        ui.visuals_mut().override_text_color = Some(INK);
        ui.visuals_mut().extreme_bg_color = Color32::WHITE;
        ui.horizontal(|ui| {
            ui.label(RichText::new("機能一覧").strong().size(23.).color(INK));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(button("閉じる", false)).clicked() {
                    action = Some(Action::Close);
                }
            });
        });
        let query = egui::TextEdit::singleline(&mut self.query)
            .id(Id::unique("tokapen-feature-search"))
            .font(egui::FontId::proportional(16.))
            .text_color(INK)
            .desired_width(f32::INFINITY)
            .margin(9)
            .hint_text(RichText::new("機能を検索　例：明るさ、ぼかし、PNG").color(EDGE));
        let changed = ui.add(query).changed();
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((size.y - 190.).clamp(96., 470.));
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(super::photo::ready(app), button("この画像におえかき", true)).clicked() {
                    action = Some(Action::Photo);
                }
                ui.label(RichText::new("A4のコピーをこどもがめんで開きます").size(13.).color(INK));
            });
            let mut any = false;
            for group in catalog::GROUPS {
                let items: Vec<_> = catalog::ITEMS.iter().filter(|item| item.group == *group && item.matches(&self.query)).collect();
                if items.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(5.);
                ui.label(RichText::new(*group).color(TEAL).size(14.).strong());
                let columns = ((ui.available_width() / 173.) as usize).clamp(1, 4);
                for row in items.chunks(columns) {
                    ui.columns(columns, |uis| {
                        for (col, item) in uis.iter_mut().zip(row) {
                            let option = button(item.label, item.command == "file.open").min_size(vec2(col.available_width(), 38.));
                            let response = col.push_id(item.command, |ui| ui.add_enabled(enabled(app, item.command), option)).inner;
                            if response.on_disabled_hover_text("画像を開き、編集できるレイヤーを選んでください").clicked() {
                                action = Some(Action::Run(item.command));
                            }
                        }
                    });
                }
            }
            if !any {
                ui.label("該当する機能がありません。別の言葉で検索してください。");
            }
            ui.add_space(6.);
            if ui.add(button("今日の印刷枚数をリセット", false)).clicked() {
                action = Some(Action::Reset);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add(button("こどもがめんへ", false)).clicked() {
                action = Some(Action::Child);
            }
            if let Some(message) = self.status {
                ui.label(RichText::new(message).color(INK).size(14.));
            }
        });
        action
    }
}

pub(crate) fn adult_controls(app: &mut PhotocraftApp, ui: &mut Ui) {
    if app.child_canvas || app.dialog_open() {
        return;
    }
    let Some(mut state) = app.tokapen.take() else { return };
    let ctx = ui.ctx();
    if state.photo_job.is_some() {
        egui::Modal::new(Id::unique("tokapen-copy")).show(ctx, |ui| {
            ui.spinner();
            ui.label("写真を新しい紙にコピーしています…");
        });
    } else if state.adult_menu.collapsed {
        let origin = ctx.content_rect().center_bottom() - vec2(54., 76.);
        egui::Area::new(Id::unique("tokapen-features-launcher")).default_pos(origin).movable(true).show(ctx, |ui| {
            if ui.add(button("機能一覧", true)).clicked() {
                state.adult_menu.collapsed = false;
                state.adult_menu.status = None;
                ctx.request_repaint();
            }
        });
    } else {
        let frame = Frame::popup(ui.style()).fill(SKY).stroke(Stroke::new(1., EDGE)).corner_radius(15).inner_margin(16);
        let modal = egui::Modal::new(Id::unique("tokapen-features")).frame(frame).show(ctx, |ui| state.adult_menu.panel(app, ui));
        let close = modal.should_close();
        match modal.inner {
            Some(Action::Run(id)) => {
                if run(app, ctx, id) {
                    state.adult_menu.collapsed = true;
                } else {
                    state.adult_menu.status = Some("この操作を実行できません。画像とレイヤーを確認してください。");
                }
            }
            Some(Action::Child) => state.back_to_child(app, ctx),
            Some(Action::Photo) => {
                state.start_photo(app, ctx);
            }
            Some(Action::Reset) => {
                state.adult_menu.status =
                    Some(if state.printer.reset_limit() { "印刷枚数をリセットしました" } else { "リセットできません" });
            }
            Some(Action::Close) => state.adult_menu.collapsed = true,
            None => state.adult_menu.collapsed = close,
        }
    }
    app.tokapen = Some(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_real_desktop_menu_entries() {
        for item in catalog::ITEMS {
            assert!(crate::menu_catalog::CATALOG.iter().any(|row| row.3 == item.command), "{}", item.command);
            assert!(menus::is_live(item.command), "{}", item.command);
        }
    }

    #[test]
    fn resize_enters_the_desktop_dialog_and_prevents_second_edit() {
        let mut session = photocraft_engine::Session::new();
        session.execute("file.new", serde_json::json!({"width": 64, "height": 48})).unwrap();
        let mut app = PhotocraftApp::new(session, Default::default());
        let ctx = app.ctx().clone();
        assert!(run(&mut app, &ctx, "image.imageSize"));
        assert!(app.dialog_open());
        assert!(!run(&mut app, &ctx, "image.imageRotation.90cw"));
        assert_eq!(app.session.active().unwrap().doc.size.width, 64);
    }
}

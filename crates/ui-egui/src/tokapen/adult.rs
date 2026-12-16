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
    rescue_status: Option<String>,
    query: String,
    pending_remove: Option<u128>,
    pub(super) status: Option<&'static str>,
}

enum Action {
    Rescue(std::path::PathBuf),
    Switch(usize),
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
    fn panel(
        &mut self,
        app: &PhotocraftApp,
        ui: &mut Ui,
        album: &mut super::album::Album,
        store: &super::store::Store,
        child: Option<photocraft_doc::DocId>,
        prefs: &mut super::studio::Settings,
        busy: bool,
    ) -> Option<Action> {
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
            let disabled = super::photo::disabled_reason(app).or_else(|| busy.then_some("先ほどの画像を処理中です。少しお待ちください。"));
            if busy {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(disabled.is_none(), button("この画像におえかき", true)).clicked() {
                    action = Some(Action::Photo);
                }
                ui.label(RichText::new(disabled.unwrap_or("写真・ぬりえを選び、A4の余白を確認できます")).size(13.).color(INK));
            });
            ui.collapsing("写真アルバムの管理", |ui| album.manage(ui, &mut self.pending_remove));
            ui.collapsing("書き出し先（画像・PDF）", |ui| {
                if let Some(root) = super::data_dir() {
                    ui.label("画像とPDFを保存すると、次のフォルダーに入ります。");
                    ui.add(egui::Label::new(root.join("exports").display().to_string()).selectable(true).wrap());
                } else {
                    ui.label("保存先を確認できません。ユーザーフォルダーをご確認ください。");
                }
            });
            if let Some((_, hint)) = catalog::intent(&self.query) {
                ui.label(RichText::new(hint).color(INK));
            }
            if !self.query.trim().is_empty() && app.session.active().is_none() {
                ui.label("先に「写真を開く」で画像を選んでください。");
            }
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
                            let allowed = enabled(app, item.command);
                            let response = col.push_id(item.command, |ui| ui.add_enabled(allowed, option)).inner;
                            if !allowed && !self.query.trim().is_empty() {
                                let why = if app.saving() || busy {
                                    "処理中です。完了をお待ちください。"
                                } else if app.session.active().is_none() {
                                    "画像を開いてください。"
                                } else if item.command == "image.crop" {
                                    "画像上の範囲を選択してください。"
                                } else if item.command == "edit.undo" || item.command == "edit.redo" {
                                    "対象の履歴がありません。"
                                } else if app.session.active().is_some_and(|st| {
                                    st.active_layer.is_some_and(|id| {
                                        let locks = st.doc.effective_locks(id);
                                        locks.all || locks.pixels
                                    })
                                }) {
                                    "ロックされていないレイヤーを選択してください。"
                                } else {
                                    "編集できる画像レイヤーを選択してください。"
                                };
                                col.label(RichText::new(why).color(INK));
                            }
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
            for (index, _) in app.session.documents().iter().enumerate().filter(|(_, st)| st.is_dirty() && Some(st.doc.id) != child) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("未保存のタブ {}", index + 1));
                    if app.session.active_index() != Some(index) {
                        if ui.add_enabled(!app.saving(), button("編集に戻る", false)).clicked() {
                            action = Some(Action::Switch(index));
                        }
                    } else {
                        for (label, id) in [("別名で保存する", "file.saveAs"), ("閉じる前に確認", "file.close")] {
                            if ui.add_enabled(!app.saving() && enabled(app, id), button(label, false)).clicked() {
                                action = Some(Action::Run(id));
                            }
                        }
                    }
                });
            }
            ui.collapsing("こどもの筆と表示", |ui| {
                let changed = ui.checkbox(&mut prefs.pressure, "筆圧を使う").changed()
                    | ui.checkbox(&mut prefs.steady, "手ぶれを減らす").changed()
                    | ui.checkbox(&mut prefs.still, "動きを減らす").changed()
                    | ui.checkbox(&mut prefs.left, "色を左側に置く").changed();
                if changed && prefs.save().is_err() {
                    self.status = Some("表示設定を保存できませんでした。");
                }
            });
            ui.collapsing("作品を別の絵として救出", |ui| {
                ui.label("最新の読み取れる世代をコピーします。元の作品は変わりません。");
                for (i, entry) in store.entries.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if let Some(tex) = &entry.preview {
                            ui.add(egui::Image::new(tex).max_size(vec2(70., 50.)));
                        }
                        if ui.button(format!("作品 {} を救出", i + 1)).clicked() {
                            action = Some(Action::Rescue(entry.dir.clone()));
                        }
                    });
                }
                if let Some(msg) = &self.rescue_status {
                    ui.label(msg);
                }
            });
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

enum PreviewAction {
    Cancel,
    Switch(super::photo::Mode),
    Register,
    Confirm,
}

fn preview(job: &super::photo::Job, ui: &mut Ui) -> Option<PreviewAction> {
    use super::photo::Mode;
    let mut action = None;
    let screen = ui.ctx().content_rect().size();
    let width = (screen.x - 68.).clamp(240., 620.).min(((screen.y - 270.) * 3508. / 2480.).max(240.));
    ui.set_width(width);
    ui.visuals_mut().override_text_color = Some(INK);
    ui.label(RichText::new("A4 横 · 仕上がりの確認").strong().size(19.).color(INK));
    ui.horizontal(|ui| {
        for (mode, label) in [(Mode::Photo, "写真"), (Mode::Coloring, "ぬりえ")] {
            let selected = job.mode == mode;
            let option = button(label, selected).min_size(vec2((width - ui.spacing().item_spacing.x) / 2., 36.));
            if ui.add_enabled(job.is_preview(), option).clicked() && !selected {
                action = Some(PreviewAction::Switch(mode));
            }
        }
    });
    ui.add_space(5.);
    let (paper, _) = ui.allocate_exact_size(vec2(width, width * 2480. / 3508.), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(paper, 0, Color32::WHITE);
    if let Some(texture) = job.texture() {
        painter.image(texture.id(), paper, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
    } else {
        painter.text(paper.center(), egui::Align2::CENTER_CENTER, "仕上がりを準備しています…", egui::FontId::proportional(15.), INK);
    }
    painter.rect_stroke(paper, 0, Stroke::new(1., EDGE), egui::StrokeKind::Outside);
    ui.add_space(4.);
    ui.label(RichText::new("白い余白も含めて、新しい紙にコピーします。元の画像はそのまま残ります。").size(13.).color(INK));
    ui.horizontal_wrapped(|ui| {
        if ui.add(button("キャンセル", false)).clicked() {
            action = Some(PreviewAction::Cancel);
        }
        if ui.add_enabled(job.is_preview(), button("アルバムに登録", false)).clicked() {
            action = Some(PreviewAction::Register);
        }
        if ui.add_enabled(job.is_preview(), button("こどもに渡す", true)).clicked() {
            action = Some(PreviewAction::Confirm);
        }
    });
    ui.label(RichText::new("登録した画像はこの端末の「しゃしん」に残ります。機能一覧から解除できます。").size(13.).color(INK));
    action
}

pub(crate) fn adult_controls(app: &mut PhotocraftApp, ui: &mut Ui) {
    if app.child_canvas || app.dialog_open() {
        return;
    }
    let Some(mut state) = app.tokapen.take() else { return };
    let ctx = ui.ctx();
    if let Some(job) = &state.photo_job {
        let cancel = crate::window_keys::take_escape(ctx);
        let frame = Frame::popup(ui.style()).fill(SKY).stroke(Stroke::new(1., EDGE)).corner_radius(15).inner_margin(16);
        let modal = egui::Modal::new(Id::unique("tokapen-copy")).frame(frame).show(ctx, |ui| preview(job, ui));
        let action = if cancel || modal.should_close() { Some(PreviewAction::Cancel) } else { modal.inner };
        match action {
            Some(PreviewAction::Cancel) => {
                state.photo_job = None;
                ctx.request_repaint();
            }
            Some(PreviewAction::Switch(mode)) => state.switch_photo(mode, ctx),
            Some(PreviewAction::Register) => state.register_photo(app, ctx),
            Some(PreviewAction::Confirm) => state.confirm_photo(app, ctx),
            None => {}
        }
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
        let modal = egui::Modal::new(Id::unique("tokapen-features")).frame(frame).show(ctx, |ui| {
            state.adult_menu.panel(
                app,
                ui,
                &mut state.album,
                &state.store,
                state.paper.map(|p| p.doc),
                &mut state.studio.settings,
                std::sync::Arc::strong_count(&state.photo_worker) > 1,
            )
        });
        let close = modal.should_close();
        match modal.inner {
            Some(Action::Rescue(dir)) => {
                state.adult_menu.rescue_status = Some(match state.store.rescue(&dir) {
                    Ok(()) => "コピーを作品一覧に保存しました。".into(),
                    Err(reason) => reason,
                });
            }
            Some(Action::Switch(index)) => {
                app.session.set_active(index);
                app.sync_views();
                state.adult_menu.collapsed = true;
            }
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

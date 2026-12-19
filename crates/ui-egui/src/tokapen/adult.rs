//! Adult shortcuts use the same gating, file pickers and dialogs as the desktop menus.
mod catalog;
pub(super) mod import;
mod workspace;

use crate::{PhotocraftApp, menus};
use craft::keymap::CommandRef;
use egui::{Button, Color32, Frame, Id, RichText, Stroke, Ui, vec2};

const INK: Color32 = Color32::from_rgb(19, 44, 61);
const EDGE: Color32 = Color32::from_rgb(82, 112, 129);
const SKY: Color32 = Color32::from_rgb(228, 242, 249);
const TEAL: Color32 = Color32::from_rgb(12, 96, 122);

#[derive(Default)]
pub(super) struct MenuState {
    import: Option<import::Import>,
    search_open: bool,
    focus_search: bool,
    return_focus: Option<Id>,
    pending: Option<Action>,
    header_pass: Option<u64>,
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
    Import(import::Source),
    Search,
    Resume,
    ToggleTools,
    ToggleInspector,
    Crop,
    Reset,
    Run(&'static str),
}

fn button(label: &'static str, primary: bool) -> Button<'static> {
    let (text, fill) = if primary { (Color32::WHITE, TEAL) } else { (INK, Color32::WHITE) };
    Button::new(RichText::new(label).size(15.).color(text)).stroke(Stroke::new(1., EDGE)).fill(fill).corner_radius(8).min_size(vec2(0., 36.))
}

fn waiting(app: &PhotocraftApp, busy: bool) -> Option<&'static str> {
    if app.dialog_open() || app.discard.is_some() || app.file_dialog_open() {
        Some("開いている画面を閉じてください。")
    } else if busy {
        Some("先ほどの画像を処理中です。少しお待ちください。")
    } else if app.saving() {
        Some("保存中です。完了をお待ちください。")
    } else if !crate::jobs_ui::open_tabs(app).is_empty() {
        Some("画像を読み込んでいます。完了をお待ちください。")
    } else {
        None
    }
}

fn blocked(app: &PhotocraftApp, id: &str, wait: Option<&'static str>) -> Option<&'static str> {
    if wait.is_some() {
        return wait;
    }
    if menus::is_enabled(app, id) && menus::allows(app, &CommandRef::new(id)) {
        return None;
    }
    let Some(st) = app.session.active() else {
        return Some("画像がありません。「写真を開く」で画像を選んでください。");
    };
    Some(match id {
        "image.crop" => "画像上の範囲を選択してください。",
        "edit.undo" | "edit.redo" => "対象の履歴がありません。",
        _ if st.active_layer.is_some_and(|layer| {
            let locks = st.doc.effective_locks(layer);
            locks.all || locks.pixels
        }) =>
        {
            "ロックされていないレイヤーを選択してください。"
        }
        _ => "編集できる画像レイヤーを選択してください。",
    })
}

fn run(app: &mut PhotocraftApp, ctx: &egui::Context, id: &str, busy: bool) -> bool {
    blocked(app, id, waiting(app, busy)).is_none() && menus::invoke(app, ctx, id, serde_json::json!({})).is_ok()
}

fn describe(ui: &Ui, response: &egui::Response, reason: Option<&str>) {
    if let Some(why) = reason {
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(why));
    }
}

impl MenuState {
    pub(super) fn open_import(&mut self, app: &mut PhotocraftApp, source: import::Source, from_album: bool) {
        let mut import = import::Import::default();
        import.from_album = from_album;
        import.pick(app, source);
        self.import = Some(import);
    }

    fn show_search(&mut self, ctx: &egui::Context) {
        self.return_focus = ctx.memory(|m| m.focused());
        self.search_open = true;
        self.focus_search = true;
        self.query.clear();
        self.status = None;
    }

    pub(super) fn cancel_import(&mut self, app: &mut PhotocraftApp) -> bool {
        let Some(import) = self.import.take() else { return false };
        if import.is_picking() {
            app.cancel_pending_pick();
        }
        import.from_album
    }

    fn panel(
        &mut self,
        app: &PhotocraftApp,
        ui: &mut Ui,
        album: &mut super::album::Album,
        store: &super::store::Store,
        child: Option<super::paper::Paper>,
        prefs: &mut super::studio::Settings,
        busy: bool,
    ) -> Option<Action> {
        let mut action = None;
        let size = ui.ctx().content_rect().size();
        ui.set_width((size.x - 68.).clamp(240., 740.));
        ui.visuals_mut().override_text_color = Some(INK);
        ui.visuals_mut().extreme_bg_color = Color32::WHITE;
        ui.horizontal(|ui| {
            ui.label(RichText::new("機能の検索").strong().size(23.).color(INK));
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
        let field = ui.add(query);
        if std::mem::take(&mut self.focus_search) {
            field.request_focus();
        }
        let changed = field.changed();
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((size.y - 190.).clamp(96., 470.));
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            let wait = waiting(app, busy);
            let empty = app.session.active().is_none();
            let disabled = wait.or_else(|| super::photo::disabled_reason(app));
            if busy {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            ui.horizontal_wrapped(|ui| {
                for (label, source) in [("写真を選ぶ", import::Source::Files), ("フォルダから追加", import::Source::Folder)] {
                    let add = ui.add_enabled(wait.is_none(), button(label, false));
                    describe(ui, &add, wait);
                    if add.clicked() {
                        action = Some(Action::Import(source));
                    }
                }
                let handoff = ui.add_enabled(disabled.is_none(), button("この画像におえかき", true));
                describe(ui, &handoff, disabled);
                if handoff.clicked() {
                    action = Some(Action::Photo);
                }
                let message = if empty && wait.is_none() {
                    "画像がありません。「写真を開く」で画像を選んでください。"
                } else {
                    disabled.unwrap_or("写真・ぬりえを選び、A4の余白を確認できます")
                };
                ui.add(egui::Label::new(RichText::new(message).size(13.).color(INK)).sense(egui::Sense::focusable_noninteractive()));
            });
            for index in super::lifecycle::pending_tabs(app, child) {
                ui.push_id(("pending", index), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("未保存のタブ {}", index + 1)).strong());
                        if app.session.active_index() != Some(index) {
                            if ui.add_enabled(wait.is_none(), button("このタブを選ぶ", false)).clicked() {
                                action = Some(Action::Switch(index));
                            }
                        } else {
                            if ui.add(button("編集を続ける", false)).clicked() {
                                action = Some(Action::Close);
                            }
                            for (label, id) in [("別名で保存する", "file.saveAs"), ("閉じる前に確認", "file.close")] {
                                let why = blocked(app, id, wait);
                                let option = ui.add_enabled(why.is_none(), button(label, false));
                                describe(ui, &option, why);
                                if option.clicked() {
                                    action = Some(Action::Run(id));
                                }
                            }
                        }
                    })
                });
            }
            ui.collapsing("写真アルバムの管理", |ui| album.manage(ui, &mut self.pending_remove));
            ui.collapsing("書き出し先（画像・PDF）", |ui| {
                ui.label("書き出しのたびに保存先とファイル名を確認できます。");
                ui.label("「別のフォルダを選ぶ」で好きな保存先を指定できます。");
                if let Some(root) = super::data_dir() {
                    ui.label("専用フォルダー");
                    ui.add(egui::Label::new(root.join("exports").display().to_string()).selectable(true).wrap());
                }
            });
            if let Some((_, hint)) = catalog::intent(&self.query) {
                ui.label(RichText::new(hint).color(INK));
            }
            let mut any = false;
            for group in catalog::GROUPS {
                let items: Vec<_> = catalog::ITEMS
                    .iter()
                    .filter(|item| item.group == *group && (item.matches(&self.query) || (empty && item.command == "file.open")))
                    .collect();
                if items.is_empty() {
                    continue;
                }
                any |= items.iter().any(|item| item.matches(&self.query));
                ui.add_space(5.);
                ui.label(RichText::new(*group).color(TEAL).size(14.).strong());
                let columns = ((ui.available_width() / 173.) as usize).clamp(1, 4);
                for row in items.chunks(columns) {
                    ui.columns(columns, |uis| {
                        for (col, item) in uis.iter_mut().zip(row) {
                            let option = button(item.label, item.command == "file.open").min_size(vec2(col.available_width(), 38.));
                            let why = blocked(app, item.command, wait);
                            let response = col.push_id(item.command, |ui| ui.add_enabled(why.is_none(), option)).inner;
                            describe(col, &response, why);
                            // Shared reasons are explained once above the grid.
                            if let Some(message) = why.filter(|_| wait.is_none() && !empty) {
                                col.add(egui::Label::new(RichText::new(message).color(INK)).sense(egui::Sense::focusable_noninteractive()));
                            }
                            if response.clicked() {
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
            ui.collapsing("こどもの筆と表示", |ui| {
                let changed = ui.checkbox(&mut prefs.pressure, "筆圧を使う").changed()
                    | ui.checkbox(&mut prefs.steady, "手ぶれを減らす").changed()
                    | ui.checkbox(&mut prefs.still, "動きを減らす").changed()
                    | ui.checkbox(&mut prefs.left, "色を左側に置く").changed();
                if changed && prefs.save().is_err() {
                    self.status = Some("設定は今回のみ有効です。空き容量と保存先を確認してください。");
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
            if ui.add(button("子ども画面へ", false)).clicked() {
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
    ui.label(RichText::new("登録した画像はこの端末の「写真と背景」に残ります。機能一覧から解除できます。").size(13.).color(INK));
    action
}

pub(crate) fn adult_controls(app: &mut PhotocraftApp, ui: &mut Ui) {
    if app.child_canvas || app.dialog_open() {
        if let Some(s) = app.tokapen.as_mut() {
            s.adult_menu.pending = None;
        }
        return;
    }
    app.studio_hidden_header(ui.ctx());
    let Some(mut state) = app.tokapen.take() else { return };
    let ctx = ui.ctx();
    if state.adult_menu.import.is_some() {
        import::show(&mut state, app, ctx);
    } else if let Some(job) = &state.photo_job {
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
    } else {
        let busy = std::sync::Arc::strong_count(&state.photo_worker) > 1;
        let pending = state.adult_menu.pending.take();
        let action = if state.adult_menu.search_open {
            let cancel = crate::window_keys::take_escape(ctx);
            let frame = Frame::popup(ui.style()).fill(Color32::WHITE).stroke(Stroke::new(1., EDGE)).corner_radius(14).inner_margin(16);
            let modal = egui::Modal::new(Id::unique("tokapen-features"))
                .frame(frame)
                .show(ctx, |ui| state.adult_menu.panel(app, ui, &mut state.album, &state.store, state.paper, &mut state.studio.settings, busy));
            if cancel || modal.should_close() { Some(Action::Close) } else { modal.inner }
        } else {
            pending
        };
        if action.is_some() {
            state.adult_menu.status = None;
            ctx.request_repaint();
        }
        match action {
            Some(Action::Search) => state.adult_menu.show_search(ctx),
            Some(Action::Resume) => app.ui.chrome.home = None,
            Some(Action::ToggleTools) => {
                if crate::panel_docking::show_panel(app, "toolbar", None).is_err() {
                    state.adult_menu.status = Some("道具の配置を変更できません。ワークスペースのロックを確認してください。");
                }
            }
            Some(Action::ToggleInspector) => {
                if workspace::toggle_inspector(app).is_err() {
                    state.adult_menu.status = Some("パネルを変更できません。ワークスペースのロックを確認してください。");
                }
            }
            Some(Action::Crop) => {
                if waiting(app, busy).is_none() && app.session.active().is_some() {
                    crate::tool_memory::select(app, crate::state::Tool::Crop);
                }
            }
            Some(Action::Rescue(dir)) => {
                state.adult_menu.rescue_status = Some(match state.store.rescue(&dir) {
                    Ok(()) => "コピーを作品一覧に保存しました。".into(),
                    Err(reason) => reason,
                });
            }
            Some(Action::Switch(index)) => {
                if waiting(app, busy).is_none() && super::lifecycle::pending_tabs(app, state.paper).any(|tab| tab == index) {
                    app.session.set_active(index);
                    app.sync_views();
                    ctx.request_repaint();
                }
            }
            Some(Action::Run(id)) => {
                if run(app, ctx, id, busy) {
                    state.adult_menu.search_open = false;
                } else {
                    state.adult_menu.status = Some("この操作を実行できません。画像とレイヤーを確認してください。");
                }
            }
            Some(Action::Child) => state.back_to_child(app, ctx),
            Some(Action::Import(source)) => {
                if waiting(app, busy).is_none() {
                    state.adult_menu.open_import(app, source, false);
                    ctx.request_repaint();
                }
            }
            Some(Action::Photo) => {
                state.start_photo(app, ctx);
            }
            Some(Action::Reset) => {
                state.adult_menu.status =
                    Some(if state.printer.reset_limit() { "印刷枚数をリセットしました" } else { "リセットできません" });
            }
            Some(Action::Close) => {
                state.adult_menu.search_open = false;
                if let Some(id) = state.adult_menu.return_focus.take() {
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
            None => {}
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
        assert!(run(&mut app, &ctx, "image.imageSize", false));
        assert!(app.dialog_open());
        assert!(!run(&mut app, &ctx, "image.imageRotation.90cw", false));
        assert_eq!(app.session.active().unwrap().doc.size.width, 64);
    }
}

#[cfg(test)]
mod task_tests {
    use super::*;
    use crate::tokapen::store::Store;

    fn panel_text(app: &PhotocraftApp, busy: bool) -> String {
        let ctx = app.ctx().clone();
        let mut state = MenuState::default();
        let store = Store::at(Default::default());
        let mut album = Default::default();
        let mut prefs = Default::default();
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 768.))), ..Default::default() };
        let mut frame = ctx.run_ui(raw, |ui| {
            state.panel(app, ui, &mut album, &store, None, &mut prefs, busy);
        });
        frame.textures_delta.clear();
        frame
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn catalogue_explains_unavailable_actions_even_before_typing_a_query() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        let empty = panel_text(&app, false);
        assert!(empty.contains("写真を開く") && empty.contains("画像がありません"), "{empty}");
        app.run("file.new", serde_json::json!({"width":46,"height":64})).unwrap();
        let ready = panel_text(&app, false);
        assert!(!ready.contains("画像がありません"));
        assert!(panel_text(&app, true).contains("処理中"));
    }

    #[test]
    fn wait_and_discard_confirmation_protect_the_selected_edit() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.run("file.new", serde_json::json!({"width":46,"height":64})).unwrap();
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        let ctx = app.ctx().clone();
        assert!(!run(&mut app, &ctx, "image.imageRotation.90cw", true));
        assert_eq!(app.session.active().unwrap().doc.size.width, 46);
        assert!(run(&mut app, &ctx, "file.close", false));
        assert_eq!(crate::discard_ui::pending_command(&app).unwrap().0, "file.close");
        assert!(!run(&mut app, &ctx, "file.close", false));
        crate::discard_ui::take(&mut app, &ctx);
        let id = app.top_dialog().unwrap();
        crate::dialogs::cancel(&mut app, &ctx, id).unwrap();
        crate::discard_ui::take(&mut app, &ctx);
        assert!(app.session.active().unwrap().is_dirty());
        assert!(crate::discard_ui::pending_command(&app).is_none());
    }
}

#[cfg(test)]
mod workspace_tests;

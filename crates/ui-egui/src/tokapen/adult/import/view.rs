use super::{Import, Row, Source};
use crate::{
    PhotocraftApp,
    tokapen::{
        Scene, State,
        adult::{EDGE, INK, SKY, TEAL, button, waiting},
    },
};
use egui::{Align2, Button, Color32, FontId, Frame, Id, RichText, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;

enum Action {
    Choose(Source),
    Confirm,
    Stop,
    Cancel,
    Back,
}

impl Row {
    fn tile(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(w, w * 0.69), egui::Sense::click());
        if response.clicked() {
            self.selected = !self.selected;
        }
        let label = format!("写真 {}", self.number);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, self.selected, label.clone()));
        let painter = ui.painter().clone();
        let stroke = if self.selected || response.has_focus() { Stroke::new(3., TEAL) } else { Stroke::new(1., EDGE) };
        painter.rect(rect, 12., Color32::WHITE, stroke, StrokeKind::Inside);
        let size = self.texture.size_vec2();
        let outer = rect.shrink(7.);
        let fit = size * (outer.width() / size.x).min(outer.height() / size.y);
        painter.image(
            self.texture.id(),
            egui::Rect::from_center_size(outer.center(), fit),
            egui::Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        let center = rect.left_top() + vec2(21., 21.);
        painter.circle(center, 13., if self.selected { TEAL } else { Color32::WHITE }, Stroke::new(1.5, EDGE));
        if self.selected {
            painter.line_segment([center + vec2(-6., 0.), center + vec2(-2., 4.)], Stroke::new(2., Color32::WHITE));
            painter.line_segment([center + vec2(-2., 4.), center + vec2(7., -5.)], Stroke::new(2., Color32::WHITE));
        }
        let (caption, _) = ui.allocate_exact_size(vec2(w, 26.), egui::Sense::hover());
        painter.text(caption.center(), Align2::CENTER_CENTER, label, FontId::proportional(15.), INK);
    }
}

impl Import {
    fn controls(&mut self, ui: &mut Ui, blocked: Option<&str>) -> Option<Action> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if self.replace.is_some() {
                ui.label("選び直すと、今の候補は取り消されます。");
                if ui.add(button("やめる", false)).clicked() {
                    self.replace = None;
                } else if ui.add_enabled(blocked.is_none(), button("選び直す", true)).clicked() {
                    action = self.replace.take().map(Action::Choose);
                }
            } else {
                for (source, name) in [(Source::Files, "写真を複数選ぶ"), (Source::Folder, "フォルダごと選ぶ")] {
                    if ui.add_enabled(blocked.is_none(), button(name, true)).clicked() {
                        if self.rows.is_empty() {
                            action = Some(Action::Choose(source));
                        } else {
                            self.replace = Some(source);
                        }
                    }
                }
            }
        });
        if let Some(why) = blocked {
            ui.label(why);
        }
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("候補 {} 枚　選択中 {} 枚", self.rows.len(), self.selected())).size(17.).strong());
            for (label, value) in [("すべて選択", true), ("選択解除", false)] {
                if ui.add_enabled(!self.rows.is_empty(), button(label, false)).clicked() {
                    for row in &mut self.rows {
                        row.selected = value;
                    }
                }
            }
        });
        action
    }

    fn body(&mut self, ui: &mut Ui, blocked: Option<&str>) -> Option<Action> {
        let mut action = None;
        let size = ui.ctx().content_rect().size();
        ui.set_width((size.x - 76.).clamp(240., 1120.));
        ui.visuals_mut().override_text_color = Some(INK);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("写真を追加").size(22.).strong());
            if !self.busy() && ui.add(button("写真と背景へ戻る", false)).clicked() {
                action = Some(Action::Back);
            }
        });
        ui.add_space(8.);
        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .max_height((size.y - 196.).clamp(130., 570.))
            .show(ui, |ui| {
                ui.label("選んだ写真のコピーだけをアルバムに追加します。元のファイルは変更しません。");
                ui.label("JPEG・PNG　最大50枚、合計256 MiB。1枚40 MiB・4000万画素まで。サブフォルダは含みません。");
                ui.label("位置情報を取り除きます。同期フォルダから選ぶ場合は、端末の同期設定をご確認ください。");
                ui.add_space(12.);
                if self.busy() {
                    ui.spinner();
                    if self.picker.is_some() {
                        ui.label("写真またはフォルダを選んでください。");
                    } else if self.scan.is_some() {
                        ui.label("向きと内容を確認しています。まだ登録していません。");
                    } else {
                        ui.label(format!("追加中　残り {} 枚", self.queue.len()));
                    }
                } else {
                    action = self.controls(ui, blocked).or_else(|| action.take());
                }
                let counts = &self.counts;
                if let Some(msg) = self.message {
                    ui.label(RichText::new(msg).strong());
                }
                if self.started || counts.excluded + counts.duplicates + counts.unreadable > 0 {
                    ui.label(format!(
                        "追加 {} 枚　重複 {} 枚　対象外 {} 件　読み込み失敗 {} 件",
                        counts.added, counts.duplicates, counts.excluded, counts.unreadable
                    ));
                    if self.started && !self.rows.is_empty() {
                        ui.label(format!("登録失敗 {} 枚", self.rows.len()));
                    }
                }
                if counts.limited > 0 {
                    ui.label(format!("対象外のうち {} 件は上限を超えました。残りを個別に選んでください。", counts.limited));
                }
                if counts.unreadable > 0 {
                    ui.label("読み込み失敗分は、形式と読み取り権限を確認して選び直してください。");
                }
                ui.add_space(10.);
                if !self.busy() {
                    let cols = (ui.available_width() / 210.).floor().clamp(1., 4.) as usize;
                    for line in self.rows.chunks_mut(cols) {
                        ui.columns(cols, |uis| {
                            for (ui, row) in uis.iter_mut().zip(line) {
                                ui.push_id(row.number, |ui| row.tile(ui));
                            }
                        });
                    }
                }
            });
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if self.busy() {
                if self.picker.is_none() && ui.add(button("中止", false)).clicked() {
                    action = Some(Action::Stop);
                }
            } else {
                if ui.add(button("キャンセル", false)).clicked() {
                    action = Some(Action::Cancel);
                }
                let n = self.selected();
                let title = if self.started && n > 0 { format!("失敗した {n} 枚を再試行") } else { format!("{n} 枚をアルバムに追加") };
                let commit = Button::new(RichText::new(title).size(17.).color(INK).strong())
                    .fill(Color32::from_rgb(255, 212, 106))
                    .min_size(vec2(0., 46.))
                    .corner_radius(12);
                if ui.add_enabled(n > 0 && self.replace.is_none() && blocked.is_none(), commit).clicked() {
                    action = Some(Action::Confirm);
                }
            }
        });
        action
    }
}

pub(in crate::tokapen::adult) fn show(state: &mut State, app: &mut PhotocraftApp, ctx: &egui::Context) {
    if !matches!(state.scene, Scene::Adult) {
        state.adult_menu.cancel_import(app);
        return;
    }
    let Some(import) = state.adult_menu.import.as_mut() else { return };
    import.poll(&mut state.album, ctx, &state.photo_worker);
    if import.leave {
        let message = import.message;
        if import.from_album {
            state.back_to_child(app, ctx);
            if state.error.is_none() {
                state.error = message.map(str::to_owned);
            }
        } else {
            state.adult_menu.cancel_import(app);
            state.adult_menu.status = message;
        }
        ctx.request_repaint();
        return;
    }
    let blocked = waiting(app, Arc::strong_count(&state.photo_worker) > 1);
    let frame = Frame::popup(&ctx.global_style()).fill(SKY).stroke(Stroke::new(1., EDGE)).corner_radius(16).inner_margin(22);
    let close = crate::window_keys::take_escape(ctx);
    let modal = egui::Modal::new(Id::unique("tokapen-album-import")).frame(frame).show(ctx, |ui| import.body(ui, blocked));
    let action = if close && import.picker.is_none() { Some(if import.busy() { Action::Stop } else { Action::Cancel }) } else { modal.inner };
    match action {
        Some(Action::Choose(source)) if blocked.is_none() => import.pick(app, source),
        Some(Action::Confirm) if blocked.is_none() => import.confirm(),
        Some(Action::Stop) => import.stop_processing(),
        Some(exit @ (Action::Back | Action::Cancel)) => {
            let album = matches!(exit, Action::Back) || (import.from_album && import.counts.added > 0);
            if import.from_album || album {
                state.back_to_child(app, ctx);
                if album && matches!(state.scene, Scene::Gallery | Scene::Home | Scene::Album) {
                    state.scene = Scene::Album;
                }
            } else {
                state.adult_menu.cancel_import(app);
            }
        }
        _ => return,
    }
    ctx.request_repaint();
}

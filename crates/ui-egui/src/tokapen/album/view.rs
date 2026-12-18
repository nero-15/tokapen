//! One shelf for approved photos, local backgrounds and vehicles.
use super::*;
use crate::tokapen::{
    gallery,
    screen::{self, EDGE, INK, SELECTED, SUN},
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, pos2};

const WHITE: Color32 = Color32::WHITE;
const BLUE: Color32 = Color32::from_rgb(20, 104, 151);
const LINE: Color32 = Color32::from_rgb(191, 215, 227);
const THEMES: &[(&str, usize, usize)] = &[("海と空", 0, 5), ("季節と自然", 5, 5), ("まちと乗り物", 10, 5), ("物語", 15, 5)];
const VEHICLES: &[(&str, usize, usize)] = &[("京急", 20, 4), ("日産", 24, 3), ("トヨタ", 27, 3)];

fn title(ui: &Ui, r: Rect, label: &str, size: f32) {
    let width = r.width() / (label.chars().count() as f32 + 0.5);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size.min(width)), INK);
}

fn image(ui: &Ui, r: Rect, texture: &TextureHandle) {
    let size = texture.size_vec2();
    let fit = size * (r.width() / size.x).min(r.height() / size.y);
    let paper = Rect::from_center_size(r.center(), fit);
    ui.painter().image(texture.id(), paper, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);
    ui.painter().rect_stroke(paper, 2, Stroke::new(1., LINE), StrokeKind::Outside);
}

fn photo_guide(ui: &Ui, panel: Rect, s: f32, drawing: bool) {
    use crate::tokapen::model::Pen;
    let mut rows = [
        (Pen::Ink, "新しい紙", "写真の上に絵を描く"),
        (Pen::Bucket, "ぬりえ", "線を残して色を塗る"),
        (Pen::Star, "シール", "大きさと位置を決めて貼る"),
        (Pen::Mirror, "お手本", "紙の横に置いて見ながら描く"),
    ];
    if drawing {
        rows.rotate_left(2);
    }
    let step = (panel.height() / 5.).min(93. * s);
    let top = panel.center() - vec2(0., 2. * step);
    let p = ui.painter();
    p.text(top, Align2::CENTER_CENTER, "写真の使い方", FontId::proportional(21. * s), INK);
    for (i, (tool, name, hint)) in rows.into_iter().enumerate() {
        let center = top + vec2(0., (i + 1) as f32 * step);
        let left = center - vec2(136. * s, 0.);
        screen::icons::tool_icon(p, left + vec2(31. * s, 0.), 0.70 * s, tool);
        p.text(left + vec2(75., -12.) * s, Align2::LEFT_CENTER, name, FontId::proportional(17. * s), INK);
        p.text(left + vec2(75., 12.) * s, Align2::LEFT_CENTER, hint, FontId::proportional(14. * s), EDGE);
    }
}

fn bottom(r: Rect, h: f32) -> Rect {
    Rect::from_min_max(r.left_bottom() - vec2(0., h), r.max)
}

fn slot(row: Rect, i: usize, cols: usize, gap: f32) -> Rect {
    let width = (row.width() + gap) / cols as f32;
    Rect::from_min_size(row.min + vec2(width * i as f32, 0.), vec2(width - gap, row.height()))
}

fn option(ui: &Ui, r: Rect, id: &str, label: &str, selected: bool) -> bool {
    let response = screen::state_hit(ui, r, id, label, true, Some(selected));
    let stroke = if response.has_focus() {
        Stroke::new(3., INK)
    } else if selected || response.hovered() {
        Stroke::new(2., BLUE)
    } else {
        Stroke::new(1., LINE)
    };
    ui.painter().rect(r, 10, if selected { SELECTED } else { WHITE }, stroke, StrokeKind::Inside);
    title(ui, r.shrink(3.), label, (0.40 * r.height()).min(21.));
    response.clicked()
}

fn tile(ui: &Ui, r: Rect, name: &str, id: &str, selected: bool, texture: Option<&TextureHandle>, s: f32) -> bool {
    let response = screen::state_hit(ui, r, id, name, texture.is_some(), Some(selected));
    let stroke = if response.has_focus() {
        Stroke::new(3., INK)
    } else if selected {
        Stroke::new(3., BLUE)
    } else if response.hovered() {
        Stroke::new(2., EDGE)
    } else {
        Stroke::new(1., LINE)
    };
    ui.painter().rect(r, 10, if selected { SELECTED } else { WHITE }, stroke, StrokeKind::Inside);
    let label = bottom(r, (24. * s).min(r.height() * 0.27));
    let mut body = r;
    body.set_bottom(label.top());
    if let Some(texture) = texture {
        image(ui, body.shrink(5. * s), texture);
        let caption = name.split_once(' ').filter(|(group, _)| matches!(*group, "京急" | "日産" | "トヨタ")).map_or(name, |(_, scene)| scene);
        title(ui, label, caption, 14. * s);
    } else {
        title(ui, r, "開けません", 15. * s);
    }
    response.clicked()
}

struct Layout {
    s: f32,
    back: Rect,
    heading: Rect,
    add: Rect,
    tabs: Rect,
    shelf: Rect,
    preview: Rect,
}

impl Layout {
    fn new(area: Rect) -> Self {
        let portrait = area.width() < area.height();
        let s = if portrait { (area.width() / 565.).min(area.height() / 945.) } else { (area.width() / 970.).min(area.height() / 585.) }.min(1.18);
        let mut body = area.shrink(15. * s);
        let row = Rect::from_min_size(body.min, vec2(body.width(), 46. * s));
        let back = Rect::from_min_size(row.min, vec2(94. * s, row.height()));
        let add = Rect::from_min_size(row.right_top() - vec2(212. * s, 0.), vec2(212. * s, row.height()));
        let heading = Rect::from_min_max(back.right_top(), pos2(if portrait { add.left() } else { back.right() + 170. * s }, row.bottom()));
        let tabs = if portrait { row.translate(vec2(0., 56. * s)) } else { Rect::from_min_max(heading.right_top(), add.left_bottom() - vec2(12. * s, 0.)) };
        body.set_top(tabs.bottom() + 12. * s);
        let mut shelf = body;
        let mut preview = body;
        if portrait {
            preview.set_top(body.bottom() - (body.height() * 0.48).min(510. * s));
            shelf.set_bottom(preview.top() - 10. * s);
        } else {
            preview.set_left(body.right() - (body.width() * 0.35).min(475. * s));
            shelf.set_right(preview.left() - 14. * s);
        }
        Self { s, back, heading, add, tabs, shelf, preview }
    }
}

impl Album {
    fn tabs(&mut self, ui: &Ui, l: &Layout) -> Result<(), String> {
        let labels =
            [(Tab::Photos, "写真", "album.photos"), (Tab::Backgrounds, "背景 20", "album.backgrounds"), (Tab::Vehicles, "乗り物 10", "album.vehicles")];
        for (i, (tab, name, id)) in labels.into_iter().enumerate() {
            if option(ui, slot(l.tabs, i, 3, 6. * l.s), id, name, self.tab == tab) && self.tab != tab {
                self.choice = None;
                self.tab = tab;
                ui.ctx().request_repaint();
            }
        }
        if self.choice.is_none() {
            match self.tab {
                Tab::Photos => {}
                Tab::Backgrounds => self.choose_background(ui.ctx(), self.last_background)?,
                Tab::Vehicles => self.choose_background(ui.ctx(), self.last_vehicle)?,
            }
        }
        Ok(())
    }

    fn backgrounds(&mut self, ui: &Ui, l: &Layout) -> Result<(), String> {
        let list = if self.tab == Tab::Vehicles { VEHICLES } else { THEMES };
        let pitch = l.shelf.height() / list.len() as f32;
        for (line, &(theme, start, count)) in list.iter().enumerate() {
            let point = l.shelf.min + vec2(0., pitch * line as f32);
            ui.painter().text(point + vec2(3., 11.) * l.s, Align2::LEFT_CENTER, theme, FontId::proportional(15. * l.s), INK);
            let row = Rect::from_min_size(point + vec2(0., 23. * l.s), vec2(l.shelf.width(), pitch - 28. * l.s));
            for i in 0..count {
                let index = start + i;
                let name = backgrounds::NAMES[index];
                let texture = backgrounds::thumbnail(ui.ctx(), index);
                let selected = self.choice.as_ref().is_some_and(|c| c.subject == Subject::Background(index));
                let r = slot(row, i, count, 7. * l.s);
                if tile(ui, r, name, &format!("album.background.{index}"), selected, texture.as_ref(), l.s) && !selected {
                    self.choose_background(ui.ctx(), index)?;
                }
            }
        }
        Ok(())
    }

    fn photos(&mut self, ui: &Ui, l: &Layout) -> Result<(), String> {
        let s = l.s;
        if self.load(ui.ctx()).is_err() {
            title(ui, l.shelf, "写真を読み込めません。大人に確認してください。", 19. * s);
            return Ok(());
        }
        let ids = self.ids.as_deref().unwrap_or_default();
        if ids.is_empty() {
            let area = l.shelf;
            let heading = Rect::from_center_size(area.center() - vec2(0., 126.) * s, vec2(area.width(), 38. * s));
            title(ui, heading, "まだ写真がありません", 23. * s);
            title(ui, heading.translate(vec2(0., 36. * s)), "大人と一緒に「フォルダから追加」を長押ししてください。", 16. * s);
            let row = Rect::from_center_size(area.center() + vec2(0., 42.) * s, vec2(area.width() * 0.88, 174. * s));
            for (i, (name, index)) in [("背景 20枚を見る", self.last_background), ("乗り物 10枚を見る", self.last_vehicle)].into_iter().enumerate()
            {
                let texture = backgrounds::thumbnail(ui.ctx(), index);
                if tile(ui, slot(row, i, 2, 15. * s), name, &format!("album.empty.{i}"), false, texture.as_ref(), s) {
                    self.choose_background(ui.ctx(), index)?;
                    break;
                }
            }
            return Ok(());
        }
        let mut gallery = l.shelf;
        gallery.set_bottom(gallery.bottom() - 58. * s);
        let mut clicked = None;
        for (i, texture) in self.previews.iter().enumerate() {
            let position = self.page * PAGE + i;
            let subject = Subject::Photo(ids[position]);
            let selected = self.choice.as_ref().is_some_and(|c| c.subject == subject);
            let name = format!("写真 {}", position + 1);
            let origin = gallery.min + vec2(0., gallery.height() * 0.5 * (i / 3) as f32);
            let row = Rect::from_min_size(origin, vec2(gallery.width(), gallery.height() * 0.5 - 8. * s));
            if tile(ui, slot(row, i % 3, 3, 8. * s), &name, &format!("album.photo.{position}"), selected, texture.as_ref(), s) && !selected {
                clicked = Some((subject, name));
            }
        }
        if let Some((subject, name)) = clicked {
            self.choice = Some(Choice::new(ui.ctx(), self, subject, name)?);
            ui.ctx().request_repaint();
        }
        let footer = l.shelf.center_bottom() - vec2(0., 25. * s);
        let caption = format!("{} 枚　{} / {}", ids.len(), self.page + 1, self.pages());
        title(ui, Rect::from_center_size(footer, vec2(141., 44.) * s), &caption, 17. * s);
        for (x, label, next) in [(-133., "前へ", self.page.checked_sub(1)), (133., "次へ", (self.page + 1 < self.pages()).then_some(self.page + 1))] {
            let r = Rect::from_center_size(footer + vec2(x * s, 0.), vec2(94., 45.) * s);
            if let Some(next) = next
                && screen::button(ui, r, label, WHITE, false).clicked()
            {
                self.change_page(next, ui.ctx());
            }
        }
        Ok(())
    }

    fn preview(&mut self, ui: &Ui, l: &Layout) -> Result<bool, String> {
        let s = l.s;
        ui.painter().rect(l.preview, 16, WHITE, Stroke::new(1., LINE), StrokeKind::Inside);
        let panel = l.preview.shrink(13. * s);
        let Some(choice) = &mut self.choice else {
            photo_guide(ui, panel, s, self.from_drawing);
            return Ok(false);
        };
        let photo = choice.subject.photo().is_some();
        let caption = Rect::from_min_size(panel.min, vec2(panel.width(), 29. * s));
        title(ui, caption, &choice.name, 21. * s);
        let confirm = bottom(panel, 51. * s);
        let mut row = confirm.translate(vec2(0., -54. * s));
        row.set_height(43. * s);
        let mut plan = choice.plan;
        if photo {
            for (i, label) in ["全体を入れる", "切り抜く"].into_iter().enumerate() {
                if option(ui, slot(row, i, 3, 5. * s), &format!("album.fit.{i}"), label, plan.crop == (i == 1)) {
                    plan.crop = i == 1;
                }
            }
            let turn = format!("回転 {}°", 90 * u16::from(plan.turns));
            if screen::named_button(ui, slot(row, 2, 3, 5. * s), &turn, WHITE, false, "album.rotate").clicked() {
                plan.turns = (plan.turns + 1) % 4;
            }
            row = row.translate(vec2(0., -50. * s));
        }
        let mut modes =
            [(Use::Paper, if photo { "新しい紙" } else { "そのまま" }), (Use::Coloring, "ぬりえ"), (Use::Sticker, "シール"), (Use::Reference, "お手本")];
        if photo && self.from_drawing {
            modes.rotate_left(2);
        }
        let cols = if photo && row.width() >= 345. * s { 4 } else { 2 };
        if photo && cols == 2 {
            row = row.translate(vec2(0., -50. * s));
        }
        for (i, (mode, name)) in modes.into_iter().take(if photo { 4 } else { 2 }).enumerate() {
            let r = slot(row.translate(vec2(0., (i / cols) as f32 * 50. * s)), i % cols, cols, 6. * s);
            if option(ui, r, &format!("album.mode.{i}"), name, mode == plan.use_as) {
                plan.use_as = mode;
            }
        }
        choice.update(ui.ctx(), plan)?;
        let (hint, action) = match plan.use_as {
            Use::Paper => ("A4 横  ・  写真や背景の上に描けます", "新しい紙に描く"),
            Use::Coloring => ("A4 横  ・  線を残して色をぬれます", "新しいぬりえを作る"),
            Use::Sticker => ("次に位置と大きさを決めます", if self.from_drawing { "今の紙に貼る" } else { "新しい紙に貼る" }),
            Use::Reference => ("お手本は印刷されません", if self.from_drawing { "今の紙の横に置く" } else { "新しい紙の横に置く" }),
        };
        let info = Rect::from_min_size(row.min - vec2(0., 33. * s), vec2(row.width(), 30. * s));
        title(ui, info, hint, 15. * s);
        image(ui, Rect::from_min_max(caption.left_bottom(), info.right_top()).shrink(6. * s), &choice.preview);
        Ok(screen::named_button(ui, confirm, action, SUN, false, "album.confirm").clicked())
    }
}

impl State {
    pub(in crate::tokapen) fn show_album(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let l = Layout::new(ui.max_rect());
        if screen::named_button(ui, l.back, "← 戻る", WHITE, false, "album.back").clicked() {
            self.leave_album();
            ui.ctx().request_repaint();
            return Ok(());
        }
        title(ui, l.heading, "写真と背景", 22. * l.s);
        if gallery::adult_hold(ui, l.add, "album.import", "フォルダから追加　2秒長押し") {
            return self.request_import(app, ui.ctx());
        }
        self.album.tabs(ui, &l)?;
        match self.album.tab {
            Tab::Photos => self.album.photos(ui, &l)?,
            Tab::Vehicles | Tab::Backgrounds => self.album.backgrounds(ui, &l)?,
        }
        if self.album.preview(ui, &l)? {
            self.confirm_choice(app, ui.ctx())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_focus_reaches_all_ten_vehicle_tiles_and_enter_previews_the_last() {
        use egui_kittest::{
            Harness,
            kittest::{NodeT, Queryable},
        };
        let mut album = Album::default();
        album.browse(true);
        // As in tokapen_workflow, the headless test has no system Japanese fonts.
        // The AccessKit labels and actual key events must still be present.
        let mut harness = Harness::builder().allow_missing_glyphs().with_size(vec2(800., 600.)).build_ui_state(
            |ui, album: &mut Album| {
                let layout = Layout::new(ui.max_rect());
                album.backgrounds(ui, &layout).unwrap();
            },
            album,
        );
        let mut visited = std::collections::HashSet::new();
        for _ in 0..22 {
            harness.key_press(egui::Key::Tab);
            harness.run_steps(2);
            let focused = harness.root().query_all(egui_kittest::kittest::by()).find(|node| node.is_focused()).and_then(|n| n.accesskit_node().label());
            if let Some(name) = focused
                && let Some(index) = backgrounds::NAMES.iter().position(|&n| n == name)
            {
                visited.insert(index);
                if index == 29 && visited.len() == 10 {
                    break;
                }
            }
        }
        assert_eq!(visited.len(), 10);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(harness.state().choice.as_ref().is_some_and(|choice| choice.subject == Subject::Background(29)));
    }

    #[test]
    fn every_group_is_reachable_without_scrolling_even_on_a_small_screen() {
        let ids: Vec<_> = THEMES.iter().chain(VEHICLES).flat_map(|&(_, first, n)| first..first + n).collect();
        assert_eq!(ids, (0..30).collect::<Vec<_>>());
        for (w, h) in [(1366., 768.), (1024., 640.), (800., 600.), (600., 800.), (480., 730.)] {
            let area = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let l = Layout::new(area);
            for r in [l.shelf, l.preview, l.back, l.add, l.tabs] {
                assert!(area.contains_rect(r));
                assert!(r.is_positive());
            }
            assert!(!l.shelf.intersects(l.preview));
            assert!(!l.tabs.intersects(l.back));
            assert!(!l.tabs.intersects(l.add));
            assert!(l.shelf.height() / 4. - 28. * l.s >= 44.);
            assert!(l.preview.height() > 300. * l.s);
        }
    }
}

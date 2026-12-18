//! Selection, sorting and position use stable artwork directories, never screen slots.
use super::{
    home::{button, image, tile},
    screen::{self, EDGE, INK, PANEL as PALE, SELECTED, SUN},
    store::{Entry, Store},
};
use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
#[cfg(test)]
mod tests;
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Browse,
    Export,
    Duplicate,
}
pub(super) enum Action {
    Home,
    Back,
    New,
    Open(PathBuf),
    Adult,
    Copy(PathBuf),
    Export(PathBuf),
    Batch(Vec<PathBuf>),
    Edit(usize, String, bool),
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Density {
    Small,
    #[default]
    Medium,
    Large,
    List,
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Sort {
    #[default]
    Updated,
    Created,
    Title,
}
#[derive(Default)]
pub(super) struct Shelf {
    density: Density,
    sort: Sort,
    stars: bool,
    anchor: Option<PathBuf>,
    selecting: bool,
    selected: Vec<PathBuf>,
    editing: Option<(PathBuf, String)>,
    confirm_hidden: bool,
}

impl Shelf {
    fn order(&self, entries: &[Entry]) -> Vec<usize> {
        let mut list: Vec<_> = (0..entries.len()).filter(|&i| !self.stars || entries[i].star).collect();
        match self.sort {
            Sort::Updated => (),
            Sort::Created => list.sort_by_key(|&i| std::cmp::Reverse(entries[i].created_ms)),
            Sort::Title => list.sort_by_cached_key(|&i| name(&entries[i], i)),
        }
        list
    }
    fn toggle(&mut self, dir: &Path) {
        self.confirm_hidden = false;
        if let Some(i) = self.selected.iter().position(|p| p == dir) {
            self.selected.remove(i);
        } else if self.selected.len() < 48 {
            self.selected.push(dir.to_owned());
        }
    }
    fn page(&self, entries: &[Entry], order: &[usize], count: usize) -> usize {
        self.anchor.as_ref().and_then(|a| order.iter().position(|&i| entries[i].dir == *a)).unwrap_or(0) / count
    }
    pub(super) fn cancel(&mut self) -> bool {
        if self.editing.take().is_some() {
            return true;
        }
        if self.confirm_hidden {
            self.confirm_hidden = false;
            return true;
        }
        if !self.selecting {
            return false;
        }
        self.selecting = false;
        self.selected.clear();
        true
    }
}

pub(super) fn thumbnail(ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let bytes = photocraft_format::read_file_limited(path, 1024 * 1024).ok()?;
    let options = photocraft_codecs::DecodeOptions {
        limits: photocraft_codecs::Limits { max_width: 256, max_height: 256, max_pixels: 256 * 256, max_alloc: 4 * 1024 * 1024 },
        ..Default::default()
    };
    let image = photocraft_codecs::decode_with(&bytes, &options).ok()?;
    let rgba = image.convert(photocraft_codecs::ChannelLayout::Rgba, photocraft_codecs::SampleType::U8);
    let size = [rgba.width() as usize, rgba.height() as usize];
    if size.contains(&0) || size[0] * size[1] * 4 != rgba.data().len() {
        return None;
    }
    let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.data());
    Some(ctx.load_texture("tokapen-art", image, egui::TextureOptions::LINEAR))
}

pub(super) fn preview<'a>(ctx: &egui::Context, entry: &'a mut Entry) -> Option<&'a egui::TextureHandle> {
    if !entry.tried {
        entry.preview = thumbnail(ctx, &entry.dir.join("thumb.png"));
        entry.tried = true;
    }
    entry.preview.as_ref()
}
pub(super) fn name(e: &Entry, i: usize) -> String {
    if e.title.is_empty() { format!("作品 {}", i + 1) } else { e.title.clone() }
}
fn date(ms: Option<i64>) -> String {
    let Some(t) = ms.and_then(chrono::DateTime::from_timestamp_millis) else { return "復旧を確認".into() };
    let day = t.with_timezone(&chrono::Local).date_naive();
    match chrono::Local::now().date_naive().signed_duration_since(day).num_days() {
        0 => "今日".into(),
        1 => "昨日".into(),
        _ => day.format("%m/%d").to_string(),
    }
}
struct Layout {
    area: Rect,
    grid: Rect,
    cols: usize,
    rows: usize,
    s: f32,
    density: Density,
}
impl Layout {
    fn new(area: Rect, density: Density) -> Self {
        let s = (area.width() / 1366.).min(area.height() / 768.).clamp(0.48, 1.45);
        let grid = Rect::from_min_max(area.min + vec2(23., 115.) * s, area.max - vec2(23., 65.) * s);
        let (cols, rows) = match density {
            Density::Small => (10, 6),
            Density::Medium => (8, 4),
            Density::Large => (6, 3),
            Density::List => (1, 7),
        };
        let cols = cols.min((grid.width() / ((if density == Density::Large { 158. } else { 105. }) * s).max(95.)).floor() as usize).max(1);
        let rows = rows.min((grid.height() / ((if density == Density::Small { 77. } else { 74. }) * s).max(68.)).floor() as usize).max(1);
        Self { area, grid, cols, rows, s, density }
    }
    fn count(&self) -> usize {
        self.cols * self.rows
    }
    fn card(&self, i: usize) -> Rect {
        let size = self.grid.size() / vec2(self.cols as f32, self.rows as f32);
        Rect::from_min_size(self.grid.min + size * vec2((i % self.cols) as f32, (i / self.cols) as f32), size).shrink(4. * self.s)
    }
    fn row(&self, y: f32, idx: usize, count: usize) -> Rect {
        let w = self.grid.width() / count as f32;
        Rect::from_min_size(pos2(self.grid.left() + idx as f32 * w, self.area.top() + y * self.s), vec2(w, 45. * self.s)).shrink2(vec2(3. * self.s, 0.))
    }
}

pub(super) fn gate_hold(input: &egui::InputState, rect: Rect, mut start: Option<f64>) -> Option<(f64, bool)> {
    use egui::{Event, PointerButton};
    if !input.focused || input.events.iter().any(|e| matches!(e, Event::WindowFocused(false))) {
        return None;
    }
    for event in &input.events {
        match *event {
            Event::PointerButton { button: PointerButton::Primary, pos, pressed: true, .. } => {
                start = rect.contains(pos).then_some(input.time);
            }
            Event::PointerButton { button: PointerButton::Primary, pos, pressed: false, .. } => {
                // A release may be the first repaint after the two-second deadline.
                // Touch screens can send PointerGone immediately after it.
                if !input.pointer.primary_down() {
                    return rect.contains(pos).then_some((start?, false));
                }
                start = None;
            }
            Event::PointerMoved(pos) if !rect.contains(pos) => start = None,
            Event::PointerGone => start = None,
            _ => {}
        }
    }
    if input.pointer.primary_down() && rect.contains(input.pointer.press_origin()?) && rect.contains(input.pointer.latest_pos()?) {
        Some((start?, true))
    } else {
        None
    }
}

pub(super) fn adult_hold(ui: &Ui, rect: Rect, id: &'static str, label: &str) -> bool {
    let gate = super::screen::state_hit(ui, rect, id, label, true, None);
    let p = ui.painter();
    let lock = gate.id.with("adult-hold");
    let hint = gate.id.with("adult-hint");
    let start = ui.ctx().data_mut(|d| d.remove_temp::<f64>(lock));
    let (now, hold) = ui.input(|i| (i.time, gate_hold(i, rect, start)));
    let active = gate.has_focus() || gate.hovered();
    p.rect(rect, 10, if active { super::screen::SELECTED } else { Color32::WHITE }, Stroke::new(if active { 2. } else { 1. }, EDGE), StrokeKind::Inside);
    let size = (rect.width() / (label.chars().count() as f32 + 0.6)).min(rect.height() * 0.45).min(16.);
    p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(size), INK);
    if ui.is_enabled() {
        if let Some((begin, down)) = hold {
            if now - begin >= 2. {
                return true;
            }
            if down {
                ui.ctx().data_mut(|d| d.insert_temp(lock, begin));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(45));
                p.hline(rect.left()..=rect.left() + rect.width() * ((now - begin) * 0.5) as f32, rect.bottom() - 2., Stroke::new(4., EDGE));
            }
        }
        if gate.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(hint, now + 2.5));
        }
        if ui.ctx().data_mut(|d| d.get_temp::<f64>(hint)).is_some_and(|end| end > now) {
            let tip = Rect::from_center_size(
                pos2(
                    rect.center().x.clamp(ui.max_rect().left() + 94., ui.max_rect().right().max(ui.max_rect().left() + 188.) - 94.),
                    rect.center().y + if rect.center().y > ui.max_rect().center().y { -48. } else { 48. },
                ),
                vec2(182., 35.),
            );
            let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, hint));
            fg.rect_filled(tip, 8, INK);
            fg.text(tip.center(), Align2::CENTER_CENTER, "2秒長押しで大人用へ", FontId::proportional(15.), Color32::WHITE);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
    false
}

fn paper(ui: &Ui, r: Rect, index: usize, entry: &mut Entry, shelf: &mut Shelf, l: &Layout) -> Option<Action> {
    let s = l.s;
    let p = ui.painter();
    let title = name(entry, index);
    let when = date(entry.modified_ms);
    let number = shelf.selected.iter().position(|d| *d == entry.dir).map(|x| x + 1);
    let selected = number.is_some() && shelf.selecting;
    let end = if l.density == Density::Small { 0. } else { 24. * s };
    let list = l.density == Density::List;
    let label = format!("さくひん {}　{title}　{when}", index + 1);
    let rkey = entry.dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let star = Rect::from_min_size(r.right_top() - vec2(32. * s, 0.), vec2(32., 30.) * s);
    let edit = star.translate(vec2(0., 32. * s));
    let hit = tile(ui, r, &format!("art.{rkey}"), &label, true, if selected { SELECTED } else { Color32::WHITE });
    let art = if list { Rect::from_min_size(r.min, vec2(r.height() * 1.42, r.height())) } else { Rect::from_min_max(r.min, r.max - vec2(0., end)) };
    let missing = preview(ui.ctx(), entry).map(|t| image(ui, t, art.shrink(3.))).is_none();
    if missing {
        p.text(art.center(), Align2::CENTER_CENTER, "見本なし", FontId::proportional(13. * s), EDGE);
    }
    if selected {
        p.rect_stroke(r, 11, Stroke::new(3. * s, INK), StrokeKind::Inside);
        let center = r.min + vec2(17., 17.) * s;
        p.circle_filled(center, 14. * s, INK);
        p.text(center, Align2::CENTER_CENTER, number.unwrap(), FontId::monospace(15. * s), Color32::WHITE);
    }
    if list {
        p.with_clip_rect(r.shrink(3.)).text(
            art.right_center() + vec2(10. * s, 0.),
            Align2::LEFT_CENTER,
            format!("{title}　　 作成 {}　 更新 {when}", date(Some(entry.created_ms))),
            FontId::proportional(16. * s),
            INK,
        );
    } else if end > 0. {
        let bottom = pos2(r.left() + 6. * s, r.bottom() - end / 2.);
        let cut = r.right() - 60. * s;
        p.with_clip_rect(Rect::from_min_max(r.min, pos2(cut, r.bottom()))).text(bottom, Align2::LEFT_CENTER, &title, FontId::proportional(14. * s), INK);
        p.text(pos2(r.right() - 6. * s, bottom.y), Align2::RIGHT_CENTER, &when, FontId::proportional(13. * s), EDGE);
    }
    if !shelf.selecting {
        let star_hit = screen::state_hit(ui, star, &format!("favorite.{rkey}"), "お気に入り", true, Some(entry.star));
        p.circle_filled(star.center(), 14. * s, if entry.star { SUN } else { Color32::WHITE });
        p.text(star.center(), Align2::CENTER_CENTER, if entry.star { "★" } else { "☆" }, FontId::proportional(18. * s), INK);
        if star_hit.clicked() {
            return Some(Action::Edit(index, entry.title.clone(), !entry.star));
        }
        if edit.bottom() < r.bottom() {
            if button(ui, edit, &format!("rename.{rkey}"), "名前", Color32::WHITE, 12. * s) {
                shelf.editing = Some((entry.dir.clone(), entry.title.clone()));
                return None;
            }
        }
    }
    if hit.clicked() {
        if shelf.selecting {
            shelf.toggle(&entry.dir);
        } else {
            shelf.anchor = Some(entry.dir.clone());
            return Some(Action::Open(entry.dir.clone()));
        }
    }
    None
}

pub(super) fn show(ui: &mut Ui, store: &mut Store, mode: &mut Mode, can_return: bool) -> Option<Action> {
    let a = ui.max_rect();
    if a.width() < 256. || a.height() < 240. {
        return None;
    }
    let entries = &mut store.entries;
    let shelf = &mut store.shelf;
    let l = Layout::new(a, shelf.density);
    let s = l.s;
    ui.painter().rect_filled(a, 0, PALE);
    if let Some((dir, title)) = &mut shelf.editing {
        let i = entries.iter().position(|e| e.dir == *dir);
        let field = Rect::from_center_size(a.center(), vec2(a.width().min(460.) - 20., 42.));
        ui.painter().text(field.center_top() - vec2(0., 24.), Align2::CENTER_BOTTOM, "作品の名前", FontId::proportional(24.), INK);
        ui.put(field, egui::TextEdit::singleline(title).char_limit(32).hint_text("名前なし"));
        let w = field.width() / 2. - 4.;
        if button(ui, Rect::from_min_size(field.left_bottom() + vec2(0., 18.), vec2(w, 44.)), "art.cancel", "やめる", Color32::WHITE, 16.) {
            shelf.editing = None;
            return None;
        }
        if button(ui, Rect::from_min_size(field.left_bottom() + vec2(w + 8., 18.), vec2(w, 44.)), "art.save", "決定", SUN, 16.) {
            let (_, title) = shelf.editing.take()?;
            return i.map(|i| Action::Edit(i, title.trim().to_string(), entries[i].star));
        }
        return None;
    }
    let top = |i, label, fill| button(ui, l.row(9., i, 6), &format!("gallery.action.{i}"), label, fill, 16. * s);
    if shelf.selecting {
        if top(0, "やめる", Color32::WHITE) {
            shelf.confirm_hidden = false;
            shelf.cancel();
            return None;
        }
        if top(1, "解除", Color32::WHITE) {
            shelf.selected.clear();
            shelf.confirm_hidden = false;
        }
        let hidden = shelf.selected.iter().filter(|path| !entries.iter().any(|e| e.dir == **path && (!shelf.stars || e.star))).count();
        let n = shelf.selected.len();
        let msg = if hidden > 0 {
            format!("{n}枚（非表示 {hidden}枚）")
        } else if n == 48 {
            "上限48枚・解除して追加".into()
        } else {
            format!("{n} / 48枚")
        };
        ui.painter().text(l.row(9., 2, 6).union(l.row(9., 3, 6)).center(), Align2::CENTER_CENTER, msg, FontId::proportional(16. * s), INK);
        if n > 0 {
            if n == 1 && hidden == 0 && top(4, "コピー", Color32::WHITE) {
                return Some(Action::Copy(shelf.selected[0].clone()));
            }
            let rect = if n == 1 && hidden == 0 { l.row(9., 5, 6) } else { l.row(9., 4, 6).union(l.row(9., 5, 6)) };
            let run = button(
                ui,
                rect,
                "gallery.batch",
                if shelf.confirm_hidden {
                    "非表示も含めて進む"
                } else if n == 1 {
                    "書き出す"
                } else {
                    "画像・絵本PDFへ"
                },
                SUN,
                16. * s,
            );
            if run {
                if hidden > 0 && !shelf.confirm_hidden {
                    shelf.confirm_hidden = true;
                } else {
                    shelf.confirm_hidden = false;
                    return Some(if n == 1 { Action::Export(shelf.selected[0].clone()) } else { Action::Batch(shelf.selected.clone()) });
                }
            }
        }
    } else if *mode == Mode::Browse {
        if top(0, "トップ", Color32::WHITE) {
            return Some(Action::Home);
        }
        if can_return && top(1, "← かく", Color32::WHITE) {
            return Some(Action::Back);
        }
        if top(2, "新しく描く", SUN) {
            return Some(Action::New);
        }
        if !entries.is_empty() {
            if top(3, "選ぶ", SELECTED) {
                shelf.selecting = true;
            }
            if top(4, "コピー", Color32::WHITE) {
                *mode = Mode::Duplicate;
            }
            if top(5, "書き出す", Color32::WHITE) {
                *mode = Mode::Export;
            }
        }
    } else {
        if top(0, "やめる", Color32::WHITE) {
            *mode = Mode::Browse;
        }
        ui.painter().text(
            l.row(9., 2, 6).right_center(),
            Align2::CENTER_CENTER,
            if *mode == Mode::Duplicate { "コピーする作品を選ぶ" } else { "書き出す作品を選ぶ" },
            FontId::proportional(17. * s),
            INK,
        );
    }
    for (i, (d, label)) in [(Density::Small, "小"), (Density::Medium, "中"), (Density::Large, "大"), (Density::List, "リスト")].into_iter().enumerate() {
        if button(ui, l.row(62., i, 8), &format!("gallery.size.{i}"), label, if shelf.density == d { SELECTED } else { Color32::WHITE }, 16. * s) {
            shelf.density = d;
        }
    }
    for (i, (sort, label)) in [(Sort::Updated, "更新順"), (Sort::Created, "作成順"), (Sort::Title, "名前順")].into_iter().enumerate() {
        if button(ui, l.row(62., 4 + i, 8), &format!("gallery.sort.{i}"), label, if shelf.sort == sort { SELECTED } else { Color32::WHITE }, 16. * s) {
            shelf.sort = sort;
        }
    }
    if button(ui, l.row(62., 7, 8), "gallery.stars", "★ お気に入り", if shelf.stars { SUN } else { Color32::WHITE }, 15. * s) {
        shelf.stars = !shelf.stars;
        shelf.confirm_hidden = false;
    }
    let order = shelf.order(entries);
    let per = l.count();
    let page = shelf.page(entries, &order, per);
    store.page = page;
    let pages = order.len().div_ceil(per).max(1);
    let start = page * per;
    if order.is_empty() {
        ui.painter().text(
            a.center(),
            Align2::CENTER_CENTER,
            if shelf.stars { "お気に入りはまだありません" } else { "新しく描くと、ここに作品が並びます" },
            FontId::proportional(20. * s),
            INK,
        );
    }
    // Read only thumbnails; evict off-screen textures except one adjacent row on either side.
    let mut keep = vec![false; entries.len()];
    for &i in order.iter().take(start + per + l.cols).skip(start.saturating_sub(l.cols)) {
        keep[i] = true;
        preview(ui.ctx(), &mut entries[i]);
    }
    for (i, e) in entries.iter_mut().enumerate() {
        if !keep[i] && e.preview.take().is_some() {
            e.tried = false;
        }
    }
    for (slot, &i) in order.iter().skip(start).take(per).enumerate() {
        if let Some(action) = paper(ui, l.card(slot), i, &mut entries[i], shelf, &l) {
            return Some(action);
        }
    }
    let y = a.bottom() - 33. * s;
    let pager = a.center().x - (335. * s * 2. - a.width()).max(0.) * 0.5;
    let by = |x, w| Rect::from_center_size(pos2(x, y), vec2(w, 44.) * s);
    if adult_hold(ui, by(a.right() - 84. * s, 143.), "gallery.adult", "大人用　2秒長押し") {
        return Some(Action::Adult);
    }
    ui.painter().text(pos2(pager, y), Align2::CENTER_CENTER, format!("{} / {pages}", page + 1), FontId::monospace(16. * s), INK);
    let wheel = ui.input(|i| {
        i.events
            .iter()
            .find_map(|e| match e {
                egui::Event::MouseWheel { unit, delta, .. } if delta.y != 0. => {
                    Some(if matches!(unit, egui::MouseWheelUnit::Point) { delta.y } else { delta.y.signum() * 40. })
                }
                _ => None,
            })
            .unwrap_or_default()
    });
    for (d, enabled, label) in [(-1, page > 0, "前へ"), (1, page + 1 < pages, "次へ")] {
        if enabled
            && (button(ui, by(pager + d as f32 * 107. * s, 92.), &format!("gallery.page.{d}"), label, Color32::WHITE, 16. * s) || wheel * (d as f32) < -10.)
        {
            shelf.anchor = Some(entries[order[page.saturating_add_signed(d) * per]].dir.clone());
            ui.ctx().request_repaint();
        }
    }
    None
}

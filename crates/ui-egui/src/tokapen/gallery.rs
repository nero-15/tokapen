//! Large, direct targets: a blank page followed by the most recently edited drawings.
use super::store::{Entry, Store};
use egui::emath::Rot2;
use egui::{Align2, Button, Color32, FontId, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
#[cfg(test)]
mod tests;
use std::path::{Path, PathBuf};

use super::screen::{EDGE, INK, PANEL as PALE};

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

fn button(label: &str, size: f32) -> Button<'static> {
    Button::new(RichText::new(label.to_owned()).size(size).strong().color(INK)).fill(PALE).stroke(Stroke::new(2., EDGE)).corner_radius(14)
}

const PAGE: usize = 7;
fn pages(items: usize) -> usize {
    items.div_ceil(PAGE).max(1)
}

struct Layout {
    area: Rect,
    scale: f32,
}

impl Layout {
    fn new(area: Rect) -> Self {
        let scale = (area.width() / 1366.).min(area.height() / 768.).clamp(0.45, 1.35);
        Self { area, scale }
    }

    fn header(&self) -> f32 {
        self.area.top() + 94. * self.scale
    }

    fn footer(&self) -> f32 {
        self.area.bottom() - 96. * self.scale
    }

    fn rope_y(&self, row: usize, t: f32) -> f32 {
        let step = (self.footer() - self.header()) * 0.5;
        self.header() + step * row as f32 + (25. + 64. * t * (1. - t)) * self.scale
    }

    fn paper(&self, slot: usize) -> Rect {
        let step = (self.footer() - self.header()) * 0.5;
        let width = (self.area.width() * 0.194).min((step - 88. * self.scale) * 1.414).max(1.);
        let t = 0.146 + (slot % 4) as f32 * 0.236;
        let x = self.area.left() + self.area.width() * t;
        Rect::from_min_size(pos2(x - width / 2., self.rope_y(slot / 4, t)), vec2(width, width * 0.707))
    }
}

fn label(entry: &Entry, index: usize) -> String {
    use chrono::Datelike;
    let Some(time) = entry.modified_ms.and_then(chrono::DateTime::from_timestamp_millis) else {
        return format!("さくひん {index}");
    };
    let date = time.with_timezone(&chrono::Local).date_naive();
    match chrono::Local::now().date_naive().signed_duration_since(date).num_days() {
        0 => "きょう".to_owned(),
        1 => "きのう".to_owned(),
        _ => format!("{}がつ {}にち", date.month(), date.day()),
    }
}

fn card(ui: &mut Ui, layout: &Layout, slot: usize, index: usize, entry: Option<&mut Entry>) -> Option<Action> {
    let paper = layout.paper(slot);
    let s = layout.scale;
    let hit = paper.expand2(vec2(0., 20. * s));
    let response = ui.interact(hit, ui.make_persistent_id(("tokapen-paper", index)), Sense::click());
    let caption = entry.as_deref().map_or_else(|| "あたらしい かみ".into(), |e| label(e, index));
    let accessible = if slot == 0 { caption.clone() } else { format!("{caption} さくひん {index}") };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &accessible));
    let angle = [-0.028, 0.034, -0.036, 0.021, 0.026, -0.015, 0.033, -0.029][slot];
    let rotation = Rot2::from_angle(angle);
    let pin = paper.center_top();
    let corners = [paper.left_top(), paper.right_top(), paper.right_bottom(), paper.left_bottom()].map(|p| pin + rotation * (p - pin));
    let painter = ui.painter();
    let focus = response.hovered() || response.has_focus() || response.is_pointer_button_down_on();
    let border = if focus { Stroke::new(4., INK) } else { Stroke::new(1.5, EDGE) };
    painter.add(Shape::convex_polygon(corners.to_vec(), Color32::WHITE, border));
    let action = if let Some(entry) = entry {
        if !entry.tried {
            entry.preview = thumbnail(ui.ctx(), &entry.dir.join("thumb.png"));
            entry.tried = true;
        }
        if let Some(texture) = &entry.preview {
            let size = texture.size_vec2();
            let factor = ((paper.width() - 8.) / size.x).min((paper.height() - 8.) / size.y);
            let mut mesh = Mesh::with_texture(texture.id());
            mesh.add_rect_with_uv(Rect::from_center_size(paper.center(), size * factor), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
            mesh.rotate(rotation, pin);
            painter.add(mesh);
        } else {
            painter.text(paper.center(), Align2::CENTER_CENTER, format!("さくひん {index}"), FontId::proportional(19. * s), INK);
        }
        response.clicked().then(|| Action::Open(entry.dir.clone()))
    } else {
        let center = pin + rotation * (paper.center() - pin);
        for axis in [vec2(1., 0.), vec2(0., 1.)] {
            let d = rotation * axis * (paper.height() * 0.16);
            painter.line_segment([center - d, center + d], Stroke::new(9. * s, INK));
        }
        response.clicked().then_some(Action::New)
    };
    let pins = [Color32::from_rgb(255, 211, 100), Color32::from_rgb(243, 153, 137), Color32::from_rgb(127, 206, 182), Color32::from_rgb(157, 189, 239)];
    let clip = Rect::from_center_size(pin, vec2(21., 38.) * s);
    painter.rect_filled(clip, 5., pins[(slot + slot / 4) % pins.len()]);
    painter.rect_stroke(clip, 5., Stroke::new(2.5 * s, INK), StrokeKind::Inside);
    painter.circle_filled(pin, 2.5 * s, INK);
    painter.text(paper.center_bottom() + vec2(0., 15. * s), Align2::CENTER_TOP, caption, FontId::proportional(22. * s), INK);
    action
}

// The click target can disappear during a long press. Follow the physical
// press in event order, including an exit and return between repaints.
fn gate_hold(input: &egui::InputState, rect: Rect, mut start: Option<f64>) -> Option<(f64, bool)> {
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

fn footer(ui: &mut Ui, layout: &Layout, store: &mut Store) -> Option<Action> {
    let s = layout.scale;
    let y = layout.footer() + 48. * s;
    let x = layout.area.center().x;
    let count = pages(store.entries.len());
    if count > 1 {
        ui.painter().text(pos2(x, y), Align2::CENTER_CENTER, format!("{} / {count}", store.page + 1), FontId::proportional(22. * s), INK);
        for (direction, visible, symbol) in [(-1, store.page > 0, "←"), (1, store.page + 1 < count, "→")] {
            if visible {
                let bounds = Rect::from_center_size(pos2(x + 119. * direction as f32 * s, y), vec2(96., 76.) * s);
                if ui.put(bounds, button(symbol, 40. * s)).clicked() {
                    // Keep GPU memory bounded by the visible page.
                    for entry in store.entries.iter_mut().skip(store.page * PAGE).take(PAGE) {
                        if entry.preview.take().is_some() {
                            entry.tried = false;
                        }
                    }
                    store.page = store.page.saturating_add_signed(direction);
                    ui.ctx().request_repaint();
                }
            }
        }
    }
    let bounds = Rect::from_center_size(pos2(layout.area.right() - 120. * s, y), vec2(200., 76.) * s);
    let gate = ui.put(bounds, button("おとな・写真\n2秒長押し", 21. * s));
    let press_id = gate.id.with("adult-press");
    let started = ui.ctx().data_mut(|data| data.remove_temp::<f64>(press_id));
    let (now, hold) = ui.input(|i| (i.time, gate_hold(i, gate.rect, started)));
    if let Some((start, down)) = hold {
        let elapsed = now - start;
        if elapsed >= 2. {
            return Some(Action::Adult);
        }
        if down {
            ui.ctx().data_mut(|data| data.insert_temp(press_id, start));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            ui.painter().hline(gate.rect.left()..=gate.rect.left() + gate.rect.width() * (elapsed as f32 * 0.5), gate.rect.bottom(), Stroke::new(4., EDGE));
        }
    }
    None
}

pub(super) fn show(ui: &mut Ui, store: &mut Store, mode: &mut Mode, can_return: bool) -> Option<Action> {
    let layout = Layout::new(ui.available_rect_before_wrap());
    let (area, s) = (layout.area, layout.scale);
    ui.painter().rect_filled(area, 0., PALE);
    let center = pos2(area.center().x, area.top() + 48. * s);
    let title = match mode {
        Mode::Browse => "さくひん",
        Mode::Export => "かきだす えを えらぼう",
        Mode::Duplicate => "コピーする えを えらぼう",
    };
    ui.painter().text(center, Align2::CENTER_CENTER, title, FontId::proportional(34. * s), INK);
    let mut action = None;
    let mut control = |x: f32, label: &str| ui.put(Rect::from_center_size(pos2(x, center.y), vec2(154., 64.) * s), button(label, 23. * s)).clicked();
    if *mode == Mode::Browse {
        if control(area.left() + 92. * s, "トップ") {
            action = Some(Action::Home);
        }
        if can_return && control(area.left() + 262. * s, "← かく") {
            action = Some(Action::Back);
        }
        if store.has_art() {
            if control(area.right() - 262. * s, "コピー") {
                *mode = Mode::Duplicate;
            }
            if control(area.right() - 92. * s, "かきだす") {
                *mode = Mode::Export;
            }
        }
    } else if control(area.left() + 92. * s, "やめる") {
        *mode = Mode::Browse;
    }
    for row in 0..2 {
        let rope = (0..=40)
            .map(|i| {
                let t = i as f32 / 40.;
                pos2(area.left() + t * area.width(), layout.rope_y(row, t))
            })
            .collect();
        ui.painter().line(rope, Stroke::new(4. * s, EDGE));
    }
    let start = store.page * PAGE;
    if *mode == Mode::Browse {
        action = action.or_else(|| card(ui, &layout, 0, 0, None));
    } else {
        ui.painter().text(
            layout.paper(0).center(),
            Align2::CENTER_CENTER,
            if *mode == Mode::Export { "かきだす →" } else { "コピー →" },
            FontId::proportional(28. * s),
            INK,
        );
    }
    for (i, entry) in store.entries.iter_mut().enumerate().skip(start).take(PAGE) {
        action = action.or_else(|| card(ui, &layout, i - start + 1, i + 1, Some(entry)));
    }
    action.or_else(|| footer(ui, &layout, store))
}

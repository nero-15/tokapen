//! Preview the same sampled tips as the canvas on an isolated, disposable surface.
use super::{EDGE, INK, PANEL, SELECTED, WHITE, button, icons::tool_icon, state_hit};
use crate::tokapen::{
    brushes,
    model::{Kit, Pen},
};
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, vec2};
use photocraft_color::PixelFormat;
use photocraft_paint::{StrokePoint, render_stroke};
use photocraft_raster::Surface;

const W: usize = 480;
const H: usize = 160;
const EFFECTS: [(Pen, &str); 3] = [(Pen::Neon, "ねおん"), (Pen::Stardust, "ほしくず"), (Pen::Pearl, "しんじゅ")];

#[derive(Default)]
pub(crate) struct Pad {
    texture: Option<TextureHandle>,
    points: Vec<StrokePoint>,
    choice: Option<Pen>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    #[test]
    fn trying_a_different_effect_and_cancelling_preserves_the_kit() {
        let ctx = egui::Context::default();
        let mut kit = Kit::default();
        kit.select(Pen::Pearl);
        kit.select(Pen::Ink);
        kit.magic_open = true;
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(960., 640.));
        for (delta, expected) in [(vec2(0., -137.), None), (vec2(0., 48.), None), (vec2(-130., 211.), Some(false))] {
            let pos = bounds.center() + delta;
            let button = |pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
            let mut result = None;
            for event in [Event::PointerMoved(pos), button(true), button(false)] {
                let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
                ctx.run_ui(input, |ui| result = show(ui, &mut kit).or(result)).textures_delta.clear();
            }
            assert_eq!(result, expected);
        }
        assert_eq!(kit.pen, Pen::Ink);
        assert_eq!(kit.magic_pen, Pen::Pearl);
        assert_eq!(kit.pad.choice, Some(Pen::Stardust));
        assert_eq!(kit.pad.points.len(), 1);
    }
}

fn paint(points: &[StrokePoint], pen: Pen, width: usize, rgb: [u8; 3]) -> egui::ColorImage {
    let mut surface = Surface::new(PixelFormat::RGBA32F);
    let mut brush = brushes::settings(pen, width);
    brush.size *= 0.34;
    let [r, g, b] = rgb.map(|v| v as f32 / 255.);
    brush.color = [r, g, b, 1.];
    render_stroke(&mut surface, &brush, points, None, false, 1.);
    let mut pixels = vec![[0; 4]; W * H];
    surface.read_rgba8_into(photocraft_doc::Rect::new(0, 0, W as i32, H as i32), &mut pixels);
    egui::ColorImage::from_rgba_unmultiplied([W, H], pixels.as_flattened())
}

fn trial(ui: &Ui, r: Rect, kit: &mut Kit, pen: Pen) {
    let rgb = kit.rgb();
    let width = kit.magic_width(pen);
    let pad = &mut kit.pad;
    let response = ui.interact(r, ui.make_persistent_id("tokapen-magic-pad"), Sense::click_and_drag());
    let mut changed = pad.texture.is_none();
    if changed {
        pad.points = (0..=48)
            .map(|i| {
                let t = i as f64 / 48.;
                StrokePoint::new(40. + 400. * t, 80. + 39. * (t * std::f64::consts::TAU).sin(), 1.)
            })
            .collect();
    }
    if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos().filter(|p| r.contains(*p))
    {
        let uv = (pos - r.min) / r.size();
        if ui.input(|i| i.pointer.primary_pressed()) || response.clicked() && pad.points.len() > 1 {
            pad.points.clear();
        }
        if pad.points.len() < 512 && (pad.points.is_empty() || ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)) {
            pad.points.push(StrokePoint::new(uv.x as f64 * W as f64, uv.y as f64 * H as f64, 1.));
            changed = true;
        }
    }
    if changed {
        let image = paint(&pad.points, pen, width, rgb);
        match &mut pad.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => pad.texture = Some(ui.ctx().load_texture("tokapen-magic", image, egui::TextureOptions::LINEAR)),
        }
    }
    let background = if rgb.iter().all(|&v| v > 224) { EDGE } else { WHITE };
    ui.painter().rect(r, 12, background, Stroke::new(1.5, EDGE), StrokeKind::Inside);
    if let Some(texture) = &pad.texture {
        ui.painter().image(texture.id(), r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), WHITE);
    }
}

pub(super) fn show(ui: &Ui, kit: &mut Kit) -> Option<bool> {
    let bounds = ui.max_rect();
    let s = (bounds.width() / 880.).min(bounds.height() / 600.).min(1.35);
    let at = |x, y| bounds.center() + vec2(x, y) * s;
    let p = ui.painter();
    p.text(at(0., -239.), Align2::CENTER_CENTER, "まほうを ためそう", FontId::proportional(32. * s), INK);
    let mut chosen = kit.pad.choice.unwrap_or(kit.magic_pen);
    for (i, (pen, label)) in EFFECTS.into_iter().enumerate() {
        let c = at((i as f32 - 1.) * 242., -137.);
        let r = Rect::from_center_size(c, vec2(224., 112.) * s);
        let active = chosen == pen;
        if state_hit(ui, r, label, true, Some(active)).clicked() && !active {
            kit.pad = Pad { choice: Some(pen), ..Default::default() };
            chosen = pen;
            ui.ctx().request_repaint();
        }
        p.rect(
            r,
            (16. * s) as u8,
            if active { SELECTED } else { WHITE },
            if active { Stroke::new(3. * s, INK) } else { Stroke::new(1. * s, EDGE) },
            StrokeKind::Inside,
        );
        tool_icon(p, c - vec2(0., 19.) * s, s, pen);
        p.text(c + vec2(0., 28.) * s, Align2::CENTER_CENTER, label, FontId::proportional(23. * s), INK);
    }
    trial(ui, Rect::from_center_size(at(0., 48.), vec2(630., 210.) * s), kit, chosen);
    for (accept, label) in [(false, "やめる"), (true, "つかう")] {
        let r = Rect::from_center_size(at(if accept { 130. } else { -130. }, 211.), vec2(228., 76.) * s);
        if button(ui, r, label, if accept { SELECTED } else { PANEL }, accept).clicked() {
            if accept {
                kit.magic_pen = chosen;
            }
            return Some(accept);
        }
    }
    None
}

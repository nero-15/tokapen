//! A single gesture on a synthetic example, without access to a document.
use super::*;
use egui::{Color32, Shape};
#[derive(Default)]
pub(super) struct Hint {
    start: Option<f64>,
    mix: bool,
}

pub(super) fn show(ui: &Ui, kit: &mut Kit, s: f32) -> Option<bool> {
    let at = |x, y| ui.max_rect().center() + vec2(x, y) * s;
    let p = ui.painter();
    let [r, g, b] = kit.rgb();
    let color = Color32::from_rgb(r, g, b);
    let hint = &mut kit.pad.hint;
    let now = ui.input(|i| i.time);
    let t = hint.start.map_or(1., |start| ((now - start) / 1.6).clamp(0., 1.) as f32);
    if t < 1. {
        ui.ctx().request_repaint();
    }
    let frame = Rect::from_center_size(at(0., 10.), vec2(640., 245.) * s);
    p.rect_filled(frame, 16, if color == WHITE { SELECTED } else { WHITE });
    let (title, dot) = if hint.mix {
        for (x, c) in [(-195., Color32::RED), (0., Color32::BLUE), (195., Color32::from_rgb(128, 0, 128))] {
            if x < 100. || t > 0.85 {
                p.circle_filled(at(x, 10.), 57. * s, c);
            }
        }
        ("２つの いろを えらんで まぜよう", at(-195. + 390. * t, 10.))
    } else if kit.pen == Bucket {
        p.circle(at(0., 10.), 84. * s, if t > 0.65 { color } else { WHITE }, Stroke::new(6. * s, INK));
        ("ぬりたい ところで ゆびを はなそう", at(160. * (1. - t), 10.))
    } else {
        let mirror = kit.pen == Mirror;
        if mirror {
            p.line_segment([at(0., -100.), at(0., 120.)], Stroke::new(2. * s, EDGE));
        }
        let trace = |u: f32, d: f32| at(d * (45. + 190. * u), 10. + 64. * (u * std::f32::consts::TAU).sin());
        for d in [1., -1.] {
            if d < 0. && !mirror {
                continue;
            }
            let points = (0..=48).map(|i| trace(i as f32 / 48. * t, d)).collect();
            p.add(Shape::line(points, Stroke::new(14. * s, color)));
        }
        (if mirror { "かたほうに かくと はんたいにも！" } else { "ゆびを すべらせて かこう" }, trace(t, 1.))
    };
    p.circle(dot, 14. * s, super::super::SUN, Stroke::new(2., INK));
    p.text(at(0., -153.), Align2::CENTER_CENTER, title, FontId::proportional(26. * s), INK);
    for (i, label) in ["もどる", "うごかす", "とめる", if hint.mix { "どうぐ" } else { "まぜかた" }].into_iter().enumerate() {
        if button(ui, Rect::from_center_size(at(-285. + i as f32 * 190., 218.), vec2(175., 74.) * s), label, WHITE, false).clicked() {
            match i {
                0 => return Some(false),
                1 => hint.start = Some(now),
                2 => hint.start = None,
                _ => {
                    hint.mix = !hint.mix;
                    hint.start = None;
                }
            }
            ui.ctx().request_repaint();
        }
    }
    None
}

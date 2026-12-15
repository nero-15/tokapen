use super::{INK, Pen, SELECTED, SUN, WHITE};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

pub(super) fn glyph(p: &Painter, center: Pos2, s: f32, kind: usize) {
    let at = |x: f32, y: f32| center + vec2(x, y) * s;
    let box_at = |x, y, w, h| Rect::from_center_size(at(x, y), vec2(w, h) * s);
    let line = Stroke::new(3. * s, INK);
    let rect = |x, y, w, h, c| {
        p.rect(box_at(x, y, w, h), 4, c, line, StrokeKind::Middle);
    };
    match kind {
        0 => {
            rect(-3., -3., 34., 29., SELECTED);
            rect(3., 3., 34., 29., WHITE);
            p.circle_filled(at(11., -4.), 3.5 * s, SUN);
            p.add(Shape::line(vec![at(-12., 11.), at(-4., 2.), at(3., 9.), at(8., 5.), at(17., 12.)], line));
        }
        1 | 2 => {
            let d = if kind == 1 { 1. } else { -1. };
            let mut curve = vec![at(-18. * d, -6.), at(4. * d, -6.)];
            for i in 0..=20 {
                let a = i as f32 * std::f32::consts::PI / 20.;
                curve.push(at((4. + 11. * a.sin()) * d, 5. - 11. * a.cos()));
            }
            curve.push(at(-4. * d, 16.));
            p.add(Shape::line(curve, Stroke::new(4. * s, INK)));
            p.add(Shape::line(vec![at(-8. * d, -16.), at(-18. * d, -6.), at(-8. * d, 4.)], Stroke::new(4. * s, INK)));
        }
        _ => {
            rect(0., -10., 28., 19., WHITE);
            rect(0., 1., 42., 19., SELECTED);
            rect(0., 12., 28., 15., WHITE);
            p.circle_filled(at(14., 0.), 2. * s, INK);
            p.line_segment([at(-8., 11.), at(8., 11.)], Stroke::new(1.5 * s, INK));
        }
    }
}

pub(super) fn tool_icon(p: &Painter, c: Pos2, s: f32, pen: Pen) {
    let at = |x, y| c + vec2(x, y) * s;
    let line = Stroke::new(2.5 * s, INK);
    let poly = |points: &[(f32, f32)], fill| {
        p.add(Shape::convex_polygon(points.iter().map(|&(x, y)| at(x, y)).collect(), fill, line));
    };
    let body = |x, w, h, fill| {
        p.rect(Rect::from_center_size(at(x, 0.), vec2(w, h) * s), 4, fill, line, StrokeKind::Middle);
    };
    match pen {
        Pen::Ink | Pen::Chalk => {
            let chalk = pen == Pen::Chalk;
            let h = if chalk { 12. } else { 9. };
            let color = if chalk { Color32::from_rgb(236, 144, 135) } else { Color32::from_rgb(149, 203, 217) };
            poly(&[(12., -h), (24., -h), (39., -2.), (39., 2.), (24., h), (12., h)], if chalk { color } else { Color32::from_rgb(249, 222, 186) });
            body(-7., 59., 2. * h, color);
            p.line_segment([at(-23., -h), at(-23., h)], line);
            if chalk {
                p.line_segment([at(10., -h), at(10., h)], line);
            } else {
                p.circle_filled(at(37., 0.), 4. * s, INK);
            }
        }
        Pen::Soft => {
            poly(&[(-40., 0.), (-35., -4.), (10., -7.), (10., 7.), (-35., 4.)], Color32::from_rgb(154, 205, 156));
            body(10., 13., 17., WHITE);
            poly(&[(17., -7.), (24., -12.), (33., -10.), (43., 1.), (29., 10.), (22., 10.), (17., 6.)], Color32::from_rgb(175, 111, 78));
        }
        Pen::Eraser => {
            body(0., 57., 31., WHITE);
            body(-9., 39., 32., Color32::from_rgb(183, 210, 237));
            p.line_segment([at(-20., 0.), at(1., 0.)], line);
        }
        Pen::Bucket => {
            poly(&[(-23., 1.), (-1., -19.), (18., 0.), (-5., 20.)], SELECTED);
            p.line_segment([at(-22., 1.), at(17., 1.)], line);
            p.line_segment([at(-8., -21.), at(0., -5.)], line);
            p.circle_filled(at(22., 12.), 6. * s, Color32::from_rgb(56, 148, 183));
        }
    }
}

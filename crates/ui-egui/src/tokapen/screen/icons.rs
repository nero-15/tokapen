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

pub(in crate::tokapen) fn tool_icon(p: &Painter, c: Pos2, s: f32, pen: Pen) {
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
        Pen::Dots => {
            for (x, y, r, color) in [
                (-31., 6., 7., SELECTED),
                (-10., -6., 10., Color32::from_rgb(248, 150, 166)),
                (13., -10., 6., SUN),
                (32., 3., 9., Color32::from_rgb(94, 202, 212)),
            ] {
                p.circle(at(x, y), r * s, color, line);
            }
        }
        Pen::Spray => {
            let mint = Color32::from_rgb(121, 209, 187);
            body(-17., 25., 36., mint);
            body(-17., 25., 14., WHITE);
            p.rect(Rect::from_center_size(at(-14., -21.), vec2(14., 7.) * s), 2, WHITE, line, StrokeKind::Middle);
            for (x, y, r) in
                [(0., -19., 2.), (10., -16., 3.), (18., -21., 2.), (19., -8., 2.), (29., -15., 3.), (32., -2., 3.), (42., -20., 2.), (41., -8., 2.)]
            {
                p.circle_filled(at(x, y), r * s, Color32::from_rgb(18, 127, 131));
            }
        }
        Pen::Marker => {
            let pink = Color32::from_rgb(250, 137, 180);
            poly(&[(20., -8.), (32., -8.), (40., 7.), (20., 7.)], pink);
            body(18., 16., 19., WHITE);
            body(-12., 54., 26., pink);
            p.line_segment([at(-28., -12.), at(-28., 12.)], line);
            p.line_segment([at(-19., -6.), at(5., -6.)], Stroke::new(3. * s, WHITE));
        }
        Pen::Rainbow => {
            for (i, [r, g, b]) in [[240, 88, 91], [255, 177, 48], [69, 181, 135], [60, 132, 224], [149, 98, 193]].into_iter().enumerate() {
                let radius = 35. - 5. * i as f32;
                let points = (0..=32)
                    .map(|j| {
                        let angle = j as f32 * std::f32::consts::PI / 32.;
                        at(radius * angle.cos(), 13. - radius * angle.sin())
                    })
                    .collect();
                p.add(Shape::line(points, Stroke::new(5.5 * s, Color32::from_rgb(r, g, b))));
            }
            for x in [-25., 25.] {
                p.circle(at(x, 13.), 8. * s, WHITE, line);
            }
        }
        Pen::Star => {
            let mut points = Vec::new();
            for i in 0..10 {
                let a = i as f32 * std::f32::consts::PI / 5.;
                let r = if i % 2 == 0 { 25. } else { 12. };
                points.push(at(r * a.sin(), -r * a.cos()));
            }
            // The star is concave. Fill its ten wedges separately.
            for i in 0..10 {
                p.add(Shape::convex_polygon(vec![c, points[i], points[(i + 1) % 10]], SUN, Stroke::new(1. * s, SUN)));
            }
            p.add(Shape::closed_line(points, line));
            for x in [-33., 33.] {
                p.line_segment([at(x - 5., -8.), at(x + 5., -8.)], line);
                p.line_segment([at(x, -13.), at(x, -3.)], line);
            }
        }
        Pen::Mirror => {
            for y in [-23., -13., -3., 7., 17.] {
                p.line_segment([at(0., y), at(0., y + 6.)], line);
            }
            for d in [-1., 1.] {
                poly(
                    &[(6. * d, 0.), (20. * d, -16.), (32. * d, -19.), (37. * d, -12.), (34. * d, -1.), (22. * d, 5.), (8. * d, 5.)],
                    Color32::from_rgb(122, 204, 241),
                );
                poly(&[(6. * d, 5.), (22. * d, 5.), (26. * d, 12.), (22. * d, 19.), (14. * d, 20.), (7. * d, 14.)], Color32::from_rgb(188, 166, 238));
                p.circle_filled(at(26. * d, -8.), 4. * s, WHITE);
            }
        }
        Pen::Firework => {
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.;
                let ray = vec2(a.cos(), a.sin()) * s;
                let color = [Color32::from_rgb(216, 67, 101), Color32::from_rgb(21, 142, 165), Color32::from_rgb(116, 81, 187)][i % 3];
                p.line_segment([c + ray * 9., c + ray * 19.], Stroke::new(4. * s, color));
                p.circle_filled(c + ray * 25., 3. * s, color);
            }
            p.circle(c, 5. * s, SUN, line);
        }
        Pen::Flower => {
            for i in 0..5 {
                let a = i as f32 * std::f32::consts::TAU / 5.;
                p.circle(at(15. * a.sin(), -15. * a.cos()), 10. * s, Color32::from_rgb(255, 165, 192), line);
            }
            p.circle(c, 8. * s, SUN, line);
        }
        Pen::Heart => {
            let pink = Color32::from_rgb(244, 100, 137);
            for d in [-1., 1.] {
                let points = vec![
                    at(0., -11.),
                    at(7. * d, -18.),
                    at(16. * d, -20.),
                    at(24. * d, -16.),
                    at(28. * d, -8.),
                    at(26. * d, 1.),
                    at(19. * d, 10.),
                    at(0., 24.),
                ];
                p.add(Shape::convex_polygon(points.clone(), pink, Stroke::new(s, pink)));
                p.add(Shape::line(points, line));
            }
            p.circle_filled(at(-16., -10.), 4. * s, WHITE);
        }
        Pen::Confetti => {
            for (x, y, angle, color) in [
                (-34., -9., 0.45_f32, SUN),
                (-23., 12., -0.9, Color32::from_rgb(231, 112, 159)),
                (-11., -14., -0.5, SELECTED),
                (1., 5., 0.3, Color32::from_rgb(82, 199, 164)),
                (15., -10., 0.8, Color32::from_rgb(181, 140, 234)),
                (28., 13., -0.6, SUN),
                (36., -8., 0.2, Color32::from_rgb(244, 129, 100)),
            ] {
                let u = vec2(angle.cos(), angle.sin()) * 4. * s;
                let v = vec2(-angle.sin(), angle.cos()) * 7. * s;
                let q = at(x, y);
                p.add(Shape::convex_polygon(vec![q - u - v, q + u - v, q + u + v, q - u + v], color, Stroke::new(1.7 * s, INK)));
            }
        }
        Pen::Neon => {
            for (width, color) in [(27., Color32::from_rgb(215, 181, 245)), (16., Color32::from_rgb(153, 69, 221)), (6., WHITE)] {
                p.line_segment([at(-26., 10.), at(26., -10.)], Stroke::new(width * s, color));
            }
        }
        Pen::Stardust => {
            for (x, y, r) in [(-26., 8., 11.), (2., -6., 21.), (32., 6., 9.)] {
                p.line_segment([at(x - r, y), at(x + r, y)], Stroke::new(7. * s, INK));
                p.line_segment([at(x, y - r), at(x, y + r)], Stroke::new(7. * s, INK));
            }
        }
        Pen::Pearl => {
            for (x, y) in [(-26., 6.), (0., -7.), (26., 6.)] {
                p.circle(at(x, y), 13. * s, Color32::from_rgb(136, 205, 229), line);
                p.circle_filled(at(x - 3., y - 4.), 5. * s, WHITE);
            }
        }
        Pen::Bucket => {
            poly(&[(-23., 1.), (-1., -19.), (18., 0.), (-5., 20.)], SELECTED);
            p.line_segment([at(-22., 1.), at(17., 1.)], line);
            p.line_segment([at(-8., -21.), at(0., -5.)], line);
            p.circle_filled(at(22., 12.), 6. * s, Color32::from_rgb(56, 148, 183));
        }
        _ => {
            p.line_segment([at(-18., 16.), at(14., -12.)], Stroke::new(7. * s, INK));
            for (x, y) in [(13., -11.), (-16., -10.), (19., 12.)] {
                p.circle_filled(at(x, y), 5. * s, Color32::from_rgb(255, 184, 50));
            }
        }
    }
}

pub(super) fn focus_icon(p: &Painter, c: Pos2, s: f32, focused: bool) {
    for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let (corner, tip) = if focused { (3., 10.) } else { (10., 3.) };
        let points = vec![c + vec2(x * tip, y * corner) * s, c + vec2(x * corner, y * corner) * s, c + vec2(x * corner, y * tip) * s];
        p.add(Shape::line(points, Stroke::new(2. * s, INK)));
    }
}

pub(in crate::tokapen) fn clear_icon(p: &Painter, c: Pos2, s: f32) {
    let line = Stroke::new(1.7 * s, INK);
    let at = |x, y| c + vec2(x, y) * s;
    p.rect(Rect::from_center_size(c, vec2(21., 27.) * s), 2, WHITE, line, StrokeKind::Middle);
    for (x, y) in [(-15., -10.), (13., 4.)] {
        p.circle_filled(at(x, y), 6. * s, WHITE);
        p.line_segment([at(x - 4., y), at(x + 4., y)], line);
        p.line_segment([at(x, y - 4.), at(x, y + 4.)], line);
    }
}

pub(super) fn replay_icon(p: &Painter, c: Pos2, s: f32) {
    let triangle = [(-6., -10.), (10., 0.), (-6., 10.)];
    p.add(Shape::convex_polygon(triangle.into_iter().map(|(x, y)| c + vec2(x, y) * s).collect(), INK, Stroke::NONE));
}

pub(super) fn mix_icon(p: &Painter, c: Pos2, s: f32) {
    for (x, y, color) in [(-6., -3., Color32::from_rgb(248, 154, 148)), (6., -3., Color32::from_rgb(126, 194, 234)), (0., 5., Color32::from_rgb(185, 157, 221))]
    {
        p.circle(c + vec2(x, y) * s, 7. * s, color, Stroke::new(1.3 * s, INK));
    }
}

/// Category pictograms share a small grid so the tabs remain useful to non-readers.
pub(super) fn magic_icon(p: &Painter, c: Pos2, s: f32, index: usize) {
    let at = |x, y| c + vec2(x, y) * s;
    let line = Stroke::new(2.1 * s, INK);
    let segment = |x, y, a, b| {
        p.line_segment([at(x, y), at(a, b)], line);
    };
    match index {
        0 => {
            segment(-11., 0., 11., 0.);
            segment(0., -12., 0., 12.);
            p.circle(c, 5. * s, SUN, line);
        }
        1 => {
            for x in [-6., 6.] {
                segment(x, -11., x, 11.);
            }
            for y in [-7., 0., 7.] {
                segment(-10., y, 10., y);
            }
        }
        2 => {
            for sign in [-1., 1.] {
                p.add(Shape::convex_polygon(vec![c, at(sign * 11., -9.), at(sign * 11., 9.)], Color32::from_rgb(244, 145, 161), line));
            }
        }
        3 => {
            for (x, y) in [(-6., 3.), (6., 3.), (0., -4.)] {
                p.circle(at(x, y), 6.5 * s, WHITE, line);
            }
        }
        4 => {
            for i in 0..6 {
                let v = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 6.);
                p.line_segment([c, c + v * 11. * s], line);
                p.circle_filled(c + v * 11. * s, 2. * s, INK);
            }
        }
        5 => {
            p.rect_filled(Rect::from_center_size(c, vec2(23., 23.) * s), 4, INK);
            p.line_segment([at(-7., 6.), at(7., -6.)], Stroke::new(4. * s, SUN));
        }
        6 => {
            p.circle(at(0., 4.), 8. * s, Color32::LIGHT_BLUE, line);
            segment(0., -11., -7., 0.);
            segment(0., -11., 7., 0.);
        }
        7 => {
            p.circle(c, 10. * s, SELECTED, line);
            p.circle_filled(c, 5. * s, WHITE);
        }
        8 => {
            p.add(Shape::line((0..40).map(|i| c + egui::Vec2::angled(i as f32 * 0.3) * (i as f32 * 0.3 * s)).collect(), line));
        }
        9 => {
            p.rect_stroke(Rect::from_center_size(c, vec2(18., 18.) * s), 2, line, StrokeKind::Inside);
        }
        10 => {
            for x in [-6., 6.] {
                for y in [-6., 6.] {
                    p.rect_filled(Rect::from_center_size(at(x, y), vec2(9., 9.) * s), 1, if x == y { INK } else { SUN });
                }
            }
        }
        _ => {
            p.circle(at(0., -3.), 8. * s, SUN, line);
            segment(-4., 8., 4., 8.);
            segment(-2., 11., 2., 11.);
        }
    }
}

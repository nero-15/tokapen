//! Child brushes share PhotoCraft's live stroke, commit and undo paths.
use super::model::{Kit, Pen};
use crate::{PhotocraftApp, state::Tool};
use photocraft_paint::{BrushSettings, Control, Dynamic, GrayTile, ResponseCurve, TipShape, procedural};
use serde_json::json;

fn star_tip() -> GrayTile {
    // Fold around the five axes. In each half-sector, test against the
    // straight edge joining the outer point to the next inner corner.
    let half = std::f32::consts::PI / 5.;
    let (dx, dy) = (0.42 * half.sin(), 1. - 0.42 * half.cos());
    GrayTile::from_fn(96, 96, |x, y| {
        let (x, y) = (x as f32 - 47.5, 47.5 - y as f32);
        let angle = (x.atan2(y) + half).rem_euclid(2. * half) - half;
        let (s, c) = angle.sin_cos();
        let boundary = 46. * dx / (dx * c + dy * s.abs());
        (boundary - x.hypot(y) + 0.5).clamp(0., 1.)
    })
}

fn flower_tip() -> GrayTile {
    // Six round petals with a transparent eye so the paper shows through.
    GrayTile::from_fn(96, 96, |x, y| {
        let (x, y) = (x as f32 - 47.5, y as f32 - 47.5);
        let sector = std::f32::consts::TAU / 6.;
        let angle = (x.atan2(y) / sector).round() * sector;
        let (s, c) = angle.sin_cos();
        let petal = 18. - (x - 28. * s).hypot(y - 28. * c);
        (petal.min(x.hypot(y) - 13.) + 0.5).clamp(0., 1.)
    })
}

fn heart_tip() -> GrayTile {
    // Lift both sides of an ellipse to form the cleft and the lower point.
    GrayTile::from_fn(96, 96, |x, y| {
        let x = (x as f32 - 47.5) / 44.;
        let y = (y as f32 - 47.5 - 9. + 26. * x.abs().powf(2. / 3.)) / 36.;
        ((1. - x.hypot(y)) * 36. + 0.5).clamp(0., 1.)
    })
}

fn confetti_tip() -> GrayTile {
    // Each tap should scatter several scraps even without moving the pen.
    let scraps = [(0., 0., 0.7_f32), (-31., -9., 1.2), (-10., -31., -0.4), (24., -22., 0.8), (31., 10., -0.6), (4., 32., 0.2), (-24., 22., 1.5)];
    let pieces = scraps.map(|(x, y, angle)| (x, y, angle.sin_cos()));
    GrayTile::from_fn(96, 96, |x, y| {
        let (x, y) = (x as f32 - 47.5, y as f32 - 47.5);
        pieces
            .iter()
            .map(|&(cx, cy, (s, c))| {
                let (x, y) = (x - cx, y - cy);
                (4. - (x * c + y * s).abs()).min(8. - (y * c - x * s).abs()) + 0.5
            })
            .fold(0., f32::max)
            .min(1.)
    })
}

fn bubble_tip() -> GrayTile {
    // Leave two glints unpainted, like light reflecting on a soap bubble.
    GrayTile::from_fn(64, 64, |x, y| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let rim = 31. - (x - 32.).hypot(y - 32.);
        let shine = ((x - 21.).hypot(y - 19.) - 6.).min((x - 14.).hypot(y - 29.) - 2.5);
        (rim.min(shine) + 0.5).clamp(0., 1.)
    })
}

fn magic_tip(pen: Pen) -> GrayTile {
    GrayTile::from_fn(96, 96, |x, y| {
        let (x, y) = (x as f32 - 47.5, y as f32 - 47.5);
        let r = x.hypot(y);
        match pen {
            Pen::Neon => (9. - r).clamp(0., 1.).max(0.6 * (1. - r / 46.).clamp(0., 1.).powi(2)),
            Pen::Pearl => {
                let shine = ((x + 12.).hypot(y + 13.) - 8.).clamp(0., 1.);
                let shade = (0.55 + (x + y) / 140. + 0.4 * (r / 44.).powi(3)).clamp(0., 1.);
                (44. - r).clamp(0., 1.) * shade * shine
            }
            Pen::Stardust => [(0., 0., 27.), (32., -26., 12.), (-28., 28., 9.)]
                .into_iter()
                .map(|(cx, cy, r)| {
                    let u = (x - cx).abs().sqrt() + (y - cy).abs().sqrt();
                    (r - u * u + 0.5).clamp(0., 1.)
                })
                .fold(0., f32::max),
            _ => unreachable!(),
        }
    })
}

pub(super) fn settings(pen: Pen, width: usize) -> BrushSettings {
    let size = match pen {
        Pen::Eraser => [38., 95., 180.],
        Pen::Ink | Pen::Mirror | Pen::Firework => [10., 25., 56.],
        Pen::Neon => [52., 92., 158.],
        Pen::Pearl => [36., 80., 128.],
        Pen::Stardust => [84., 130., 196.],
        Pen::Rainbow => [40., 72., 120.],
        Pen::Star | Pen::Flower | Pen::Heart | Pen::Confetti => [64., 120., 192.],
        Pen::Spray => [48., 96., 156.],
        Pen::Marker => [36., 74., 144.],
        _ => [20., 56., 120.],
    }[width];
    let mut brush = BrushSettings { size, ..Default::default() };
    brush.smoothing.amount = 0.2;
    match pen {
        Pen::Chalk => {
            brush.noise = true;
            brush.hardness = 0.76;
            brush.opacity = 0.82;
        }
        Pen::Soft => brush.hardness = 0.1,
        Pen::Neon | Pen::Stardust | Pen::Pearl => {
            brush.tip = TipShape::Sampled(magic_tip(pen)).into();
            brush.spacing = match pen {
                Pen::Neon => 0.075,
                Pen::Stardust => 0.91,
                _ => 1.04,
            };
        }
        Pen::Dots => brush.spacing = 1.65,
        Pen::Spray => {
            brush.tip = TipShape::Sampled(procedural::spatter_tip(64, 77, 24)).into();
            brush.spacing = 0.48;
            brush.flow = 0.72;
            brush.shape_dynamics.enabled = true;
            brush.shape_dynamics.angle = Dynamic::jitter(1.);
            brush.scattering.enabled = true;
            brush.scattering.both_axes = true;
            brush.scattering.scatter = Dynamic::jitter(0.55);
        }
        Pen::Marker => {
            brush.roundness = 0.36;
            brush.angle = 52.;
            brush.opacity = 0.52;
            brush.spacing = 0.055;
        }
        Pen::Rainbow | Pen::Confetti => {
            if pen == Pen::Confetti {
                brush.spacing = 0.62;
                brush.tip = TipShape::Sampled(confetti_tip()).into();
                brush.shape_dynamics.enabled = true;
                brush.shape_dynamics.angle = Dynamic::jitter(1.);
            } else {
                brush.spacing = 1.32;
                brush.tip = TipShape::Sampled(bubble_tip()).into();
            }
            let color = &mut brush.color_dynamics;
            color.enabled = true;
            color.per_tip = true;
            color.hue_jitter = 1.;
            // Mix in white before the hue shift so even black gives bright dabs.
            color.fg_bg = Dynamic { control: Control::Fade, curve: ResponseCurve::new(&[[0., 0.1], [1., 0.25]]), ..Default::default() };
            color.purity = 0.88;
        }
        Pen::Star => {
            brush.tip = TipShape::Sampled(star_tip()).into();
            brush.spacing = 1.42;
        }
        Pen::Flower | Pen::Heart => {
            brush.tip = TipShape::Sampled(if pen == Pen::Flower { flower_tip() } else { heart_tip() }).into();
            brush.spacing = 1.25;
        }
        Pen::Ink | Pen::Mirror | Pen::Firework | Pen::Bucket | Pen::Eraser => {}
    }
    brush
}

impl Kit {
    pub(super) fn apply(&self, app: &mut PhotocraftApp) -> Result<(), String> {
        app.ui.tool = match self.pen {
            Pen::Bucket => Tool::PaintBucket,
            Pen::Eraser => Tool::Eraser,
            _ => Tool::Brush,
        };
        crate::paint_mouse::sync_tool_brush(app);
        *app.session.tools.brush = settings(self.pen, self.width());
        let [r, g, b] = self.rgb();
        app.run("tools.setColors", json!({"foreground":format!("#{r:02x}{g:02x}{b:02x}"),"background":"#ffffff"})).map_err(|_| "いろを かえられなかったよ")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Pen, settings};
    use photocraft_color::PixelFormat;
    use photocraft_paint::{StrokePoint, render_stroke};
    use photocraft_raster::Surface;

    fn paint(pen: Pen, width: usize, end: f64) -> Surface {
        let mut brush = settings(pen, width);
        brush.color = [0.0, 0.0, 0.0, 1.0];
        let mut points = vec![StrokePoint::new(128., 128., 1.)];
        if end > 128. {
            points.push(StrokePoint::new(end, 128., 1.));
        }
        let mut surface = Surface::new(PixelFormat::RGBA32F);
        render_stroke(&mut surface, &brush, &points, None, false, 1.);
        surface
    }

    #[test]
    fn magic_tips_leave_distinct_marks_on_white() {
        let neon = paint(Pen::Neon, 1, 128.);
        assert!(neon.rgba(128, 128)[3] > neon.rgba(128, 149)[3]);
        assert!(neon.rgba(128, 149)[3] > 0.);
        let pearls = paint(Pen::Pearl, 1, 128.);
        assert!(pearls.rgba(128, 128)[3] > pearls.rgba(118, 117)[3]);
        let stars = paint(Pen::Stardust, 1, 128.);
        assert!(stars.rgba(128, 128)[3] > 0.);
        assert!((148..180).any(|x| (85..130).any(|y| stars.rgba(x, y)[3] > 0.)));
    }

    #[test]
    fn decorative_strokes_leave_visible_space_between_marks_at_every_width() {
        for pen in [Pen::Dots, Pen::Rainbow, Pen::Star, Pen::Flower, Pen::Heart] {
            for width in 0..3 {
                let surface = paint(pen, width, 1250.);
                // A real gap crosses the entire row of stamps, including the star's points.
                let mut gap = 0;
                let mut separated = 0;
                for x in 128..1250 {
                    if (0..256).any(|y| surface.rgba(x, y)[3] > 0.05) {
                        if gap >= 8 {
                            separated += 1;
                        }
                        gap = 0;
                    } else {
                        gap += 1;
                    }
                }
                assert!(separated >= 3, "{pen:?} at width {width} joined into a stripe");
            }
        }
    }

    #[test]
    fn dots_leave_gaps_and_spray_reaches_outside_the_line() {
        let dots = paint(Pen::Dots, 1, 640.);
        let gaps = (129..620).filter(|&x| dots.rgba(x, 128)[3] == 0.).count();
        assert!((60..400).contains(&gaps));
        let spray = paint(Pen::Spray, 1, 640.);
        let drops = (129..620).filter(|&x| spray.rgba(x, 93)[3] > 0.).count();
        assert!((1..490).contains(&drops));
    }

    #[test]
    fn marker_is_translucent_and_rainbow_varies_even_from_black() {
        let marker = paint(Pen::Marker, 1, 640.);
        let alpha = marker.rgba(300, 128)[3];
        assert!((0.2..0.85).contains(&alpha));
        // Sample a full sheet so the randomized hues cover enough individual stamps.
        let rainbow = paint(Pen::Rainbow, 1, 3400.);
        for channel in 0..3 {
            assert!((130..3400).any(|x| {
                let c = rainbow.rgba(x, 128);
                c[channel] > 0.5 && c[channel] > c[(channel + 1) % 3] + 0.3 && c[channel] > c[(channel + 2) % 3] + 0.3
            }));
        }
    }

    #[test]
    fn star_has_a_solid_center_and_five_separate_points() {
        let star = paint(Pen::Star, 1, 128.);
        assert!(star.rgba(128, 128)[3] > 0.95);
        let radius = settings(Pen::Star, 1).size * 0.32;
        let filled = |i: i32| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 180.).sin_cos();
            star.rgba((128. + s * radius) as i32, (128. + c * radius) as i32)[3] > 0.5
        };
        assert_eq!((0..180).filter(|&i| filled(i) && !filled(i + 1)).count(), 5);
    }

    #[test]
    fn flower_has_a_hollow_center_and_heart_has_two_lobes() {
        let flower = paint(Pen::Flower, 1, 128.);
        assert!(flower.rgba(128, 128)[3] < 0.05);
        assert!(flower.rgba(128, 90)[3] > 0.95);
        let heart = paint(Pen::Heart, 1, 128.);
        assert!(heart.rgba(128, 84)[3] < 0.05);
        assert!(heart.rgba(98, 84)[3] > 0.95 && heart.rgba(158, 84)[3] > 0.95);
        assert!(heart.rgba(128, 168)[3] > 0.95 && heart.rgba(98, 168)[3] < 0.05);
    }

    #[test]
    fn confetti_tap_has_a_separate_center_piece() {
        let confetti = paint(Pen::Confetti, 1, 128.);
        assert!(confetti.rgba(128, 128)[3] > 0.95);
        for y in 0..256 {
            for x in 0..256 {
                if (16.0..24.0).contains(&(x as f32 - 128.).hypot(y as f32 - 128.)) {
                    assert!(confetti.rgba(x, y)[3] < 0.05);
                }
            }
        }
        assert!((0..100).any(|y| (70..186).any(|x| confetti.rgba(x, y)[3] > 0.95)));
    }

    #[test]
    fn every_special_tool_leaves_a_larger_mark_at_each_width() {
        for pen in [Pen::Dots, Pen::Spray, Pen::Marker, Pen::Rainbow, Pen::Star, Pen::Flower, Pen::Heart, Pen::Confetti] {
            let areas = [0, 1, 2].map(|width| {
                let surface = paint(pen, width, 128.);
                (0..256).map(|y| (0..256).filter(|&x| surface.rgba(x, y)[3] > 0.1).count()).sum::<usize>()
            });
            assert!(areas[0] > 0 && areas[0] < areas[1] && areas[1] < areas[2], "{areas:?}");
        }
    }
}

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

fn texture_tip(pen: Pen) -> GrayTile {
    GrayTile::from_fn(96, 96, |x, y| {
        let (x, y) = (x as f32 - 47.5, y as f32 - 47.5);
        if pen == Pen::Foam {
            return [(0., 6., 29.), (-28., -20., 17.), (26., -25., 19.), (34., 24., 10.), (-32., 29., 13.)]
                .into_iter()
                .map(|(cx, cy, r)| {
                    let d = (x - cx).hypot(y - cy);
                    let shine = ((x - cx + r * 0.36).hypot(y - cy + r * 0.42) - r * 0.18).clamp(0., 1.);
                    (r - d).clamp(0., 1.) * shine * (0.23 + 0.77 * (d / r).powi(7)).min(1.)
                })
                .fold(0., f32::max);
        }
        let (x, y) = if pen == Pen::Grass { (x, y) } else { (y, -x) };
        (-3..=3)
            .map(|i| {
                let t = (42. - y) / (86. - (i * i) as f32 * 2.4);
                if !(0.0..=1.).contains(&t) {
                    return 0.;
                }
                let bend = i as f32 * (6. + 6. * t * t) + 4. * t;
                ((if pen == Pen::Grass { 5.5 } else { 2.5 }) * (1. - t) - (x - bend).abs() + 0.5).clamp(0., 1.)
            })
            .fold(0., f32::max)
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
        Pen::Road | Pen::Rails | Pen::Feet | Pen::Band | Pen::Flutter | Pen::Ribbon | Pen::Grass | Pen::Foam | Pen::Fur => [52., 106., 174.],
        Pen::Four | Pen::Six | Pen::Eight | Pen::Snap => [10., 25., 56.],
        Pen::Pull | Pen::Swirl | Pen::Wave => [200., 420., 760.],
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
        Pen::Grass | Pen::Fur | Pen::Foam => {
            brush.tip = TipShape::Sampled(texture_tip(pen)).into();
            brush.spacing = match pen {
                Pen::Fur => 0.11,
                Pen::Grass => 0.34,
                _ => 0.64,
            };
            if pen == Pen::Fur {
                brush.shape_dynamics.enabled = true;
                brush.shape_dynamics.angle = Dynamic { control: Control::Direction, ..Default::default() };
            }
        }
        Pen::Wash => {
            brush.hardness = 0.15;
            brush.opacity = 0.46;
        }
        _ => {}
    }
    brush
}

impl Kit {
    pub(super) fn adjusted(&self, pen: Pen) -> BrushSettings {
        let mut brush = settings(pen, self.magic_width(pen));
        brush.smoothing.amount = if self.steady { 0.28 } else { 0. };
        brush.smoothing.catch_up_on_end = self.steady;
        if self.pressure {
            brush.shape_dynamics.enabled = true;
            brush.shape_dynamics.size = Dynamic { control: Control::PenPressure, minimum: 0.42, ..Default::default() };
        }
        brush
    }
    pub(super) fn apply(&self, app: &mut PhotocraftApp) -> Result<(), String> {
        app.ui.tool = match self.pen {
            _ if self.letter.is_some() || self.custom_stroke() => Tool::PaintBucket,
            Pen::Bucket => Tool::PaintBucket,
            Pen::Eraser => Tool::Eraser,
            _ => Tool::Brush,
        };
        crate::paint_mouse::sync_tool_brush(app);
        *app.session.tools.brush = self.adjusted(self.pen);
        let [r, g, b] = self.rgb();
        app.run("tools.setColors", json!({"foreground":format!("#{r:02x}{g:02x}{b:02x}"),"background":"#ffffff"})).map_err(|_| "いろを かえられなかったよ")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

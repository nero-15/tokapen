//! The same path rasterizer drives the comparison tiles, trial pad and document.
use super::{Pen, Studio};
use egui::{Vec2, vec2};
use photocraft_color::PixelFormat;
use photocraft_doc::Rect;
use photocraft_paint::{BrushSettings, StrokePoint, render_stroke_clipped};
use photocraft_raster::Surface;
use std::f32::consts::TAU;

pub(super) fn pos(p: &StrokePoint) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
fn point(v: Vec2) -> StrokePoint {
    StrokePoint::new(v.x as f64, v.y as f64, 1.)
}

// Carry the unused distance across corners, including very short samples.
pub(super) fn samples(path: &[StrokePoint], step: f32) -> Vec<(Vec2, Vec2)> {
    let mut result = Vec::new();
    let mut next = 0.;
    for segment in path.windows(2) {
        let a = pos(&segment[0]);
        let delta = pos(&segment[1]) - a;
        let length = delta.length();
        if length < 0.001 {
            continue;
        }
        let dir = delta / length;
        while next <= length {
            result.push((a + dir * next, dir));
            if result.len() >= 8192 {
                return result;
            }
            next += step.max(1.);
        }
        next -= length;
    }
    if result.is_empty()
        && let Some(p) = path.first()
    {
        result.push((pos(p), Vec2::X));
    }
    result
}

fn contrast([r, g, b, a]: [f32; 4]) -> [f32; 4] {
    let target = if 0.3 * r + 0.6 * g + 0.1 * b > 0.56 { 0. } else { 1. };
    [0.36 * r + 0.64 * target, 0.36 * g + 0.64 * target, 0.36 * b + 0.64 * target, a]
}

pub(super) fn outline(shape: Pen, c: Vec2, r: f32) -> Vec<Vec2> {
    let count = if shape == Pen::CutStar { 10 } else { 80 };
    (0..=count)
        .map(|i| {
            let (x, y) = (i as f32 * TAU / count as f32).sin_cos();
            c + r * match shape {
                Pen::CutStar if i % 2 != 0 => vec2(x, -y) * 0.45,
                Pen::Leaf => vec2(x * 0.58 * x.abs() - y * 0.46, -y),
                _ => vec2(x, -y),
            }
        })
        .collect()
}

fn stencil(shape: Pen, c: Vec2, r: f32, bounds: Rect) -> Surface {
    let mut mask = Surface::new(PixelFormat::GRAY8);
    let points = outline(shape, c, r);
    let y0 = ((c.y - r).floor() as i32).max(bounds.y0);
    let y1 = ((c.y + r).ceil() as i32).min(bounds.y1);
    for y in y0..y1 {
        let row = y as f32 + 0.5;
        let mut cuts: Vec<f32> = points
            .windows(2)
            .filter_map(|edge| {
                let (a, b) = (edge[0], edge[1]);
                ((a.y > row) != (b.y > row)).then(|| a.x + (b.x - a.x) * (row - a.y) / (b.y - a.y))
            })
            .collect();
        cuts.sort_unstable_by(f32::total_cmp);
        for pair in cuts.chunks_exact(2) {
            let region = Rect::new(pair[0].round() as i32, y, pair[1].round() as i32, y + 1).intersect(&bounds);
            if !region.is_empty() {
                mask.fill_rect(region, &[1.]);
            }
        }
    }
    mask
}

pub(super) fn copies(pen: Pen, path: &[StrokePoint], center: Vec2) -> Vec<Vec<StrokePoint>> {
    let count = match pen {
        Pen::Four => 4,
        Pen::Six | Pen::Firework => 6,
        Pen::Eight => 8,
        Pen::Mirror => 2,
        _ => 1,
    };
    (0..count)
        .map(|i| {
            let mirror = i % 2 == 1 && pen != Pen::Firework;
            let angle = if pen == Pen::Firework { i } else { (i / 2) * 2 } as f32 * TAU / count as f32;
            let (s, c) = angle.sin_cos();
            path.iter()
                .map(|p| {
                    let v = pos(p) - center;
                    let x = if mirror { -v.x } else { v.x };
                    let q = center + vec2(c * x - s * v.y, s * x + c * v.y);
                    StrokePoint { x: q.x as f64, y: q.y as f64, ..*p }
                })
                .collect()
        })
        .collect()
}

pub(super) fn draw(surface: &mut Surface, studio: &Studio, pen: Pen, brush: &BrushSettings, path: &[StrokePoint], bounds: Rect) {
    if path.is_empty() {
        return;
    }
    let size = vec2(bounds.width() as f32, bounds.height() as f32);
    let center = studio.center * size;
    let mask = studio.stencil.map(|shape| stencil(shape, center, studio.radius * size.x.min(size.y), bounds));
    let mut stroke = |b: &BrushSettings, points: &[StrokePoint]| {
        render_stroke_clipped(surface, b, points, mask.as_ref(), false, 1., Some(bounds));
    };
    let w = brush.size;
    let mut b = brush.clone();
    b.smoothing.enabled = false;
    let alt = contrast(brush.color);
    match pen {
        Pen::Road | Pen::Rails | Pen::Feet => {
            let step = w * match pen {
                Pen::Road => 0.9,
                Pen::Rails => 0.38,
                _ => 0.72,
            };
            let stamps = samples(path, step);
            if pen == Pen::Road {
                stroke(brush, path);
            }
            b.color = if pen == Pen::Feet { brush.color } else { alt };
            b.size = (w * 0.12).max(1.);
            for (i, &(c, d)) in stamps.iter().enumerate() {
                let n = vec2(-d.y, d.x) * w;
                match pen {
                    Pen::Road => stroke(&b, &[point(c - d * w * 0.18), point(c + d * w * 0.18)]),
                    Pen::Rails => stroke(&b, &[point(c - n * 0.46), point(c + n * 0.46)]),
                    _ => {
                        let heel = c + n * if i % 2 == 0 { 0.21 } else { -0.21 };
                        b.size = w * 0.22;
                        stroke(&b, &[point(heel - d * w * 0.17)]);
                        b.size = w * 0.3;
                        stroke(&b, &[point(heel + d * w * 0.1), point(heel + d * w * 0.2)]);
                    }
                }
            }
            if pen == Pen::Rails {
                b.color = brush.color;
                for side in [-0.31, 0.31] {
                    let rail = stamps.iter().map(|&(p, d)| point(p + vec2(-d.y, d.x) * w * side)).collect::<Vec<_>>();
                    stroke(&b, &rail);
                }
            }
        }
        Pen::Band | Pen::Flutter | Pen::Ribbon => {
            // Rounded, overlapping sections give even a reversal a closed end.
            let stamps = samples(path, w * 0.11);
            for (i, &(p, d)) in stamps.iter().enumerate() {
                let phase = i as f32 * if pen == Pen::Flutter { 0.37 } else { 0.19 } + d.y.atan2(d.x);
                let twist = if pen == Pen::Band { d.x } else { phase.cos() };
                let sweep = if pen == Pen::Flutter { phase.sin() * 0.19 } else { 0. };
                let n = vec2(-d.y, d.x) * w;
                let half = if pen == Pen::Band { 0.35 } else { 0.34 * twist.abs() };
                b.color = if twist < 0. { alt } else { brush.color };
                b.size = w * 0.27;
                stroke(&b, &[point(p + n * (sweep - half)), point(p + n * (sweep + half))]);
            }
        }
        Pen::Four | Pen::Six | Pen::Eight | Pen::Mirror | Pen::Firework => {
            for points in copies(pen, path, center) {
                stroke(brush, &points);
            }
        }
        _ => stroke(brush, path),
    }
}

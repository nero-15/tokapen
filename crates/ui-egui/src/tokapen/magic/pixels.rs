//! Bounded image operations. Wetness lives in an ordinary non-spot alpha
//! channel, so undo, native save and reopen all carry it with the pixels.
use super::{Pen, engine::pos};
use egui::{Vec2, vec2};
use photocraft_color::PixelFormat;
use photocraft_doc::Rect;
use photocraft_paint::{BrushSettings, StrokePoint, render_stroke_clipped};
use photocraft_raster::Surface;
pub(super) const WET: &str = "とかぺん・みず";
pub(super) const BLACK: [f32; 4] = [0.045, 0.066, 0.14, 1.];

fn prize(x: i32, y: i32, sky: bool) -> [f32; 4] {
    if sky {
        let hash = (x / 55).wrapping_mul(1837) ^ (y / 55).wrapping_mul(719);
        let dx = (x % 55 - 9 - (hash % 37)).abs();
        let dy = (y % 55 - 9 - ((hash / 53) % 37)).abs();
        if dx * dy < 9 && dx + dy < 11 {
            return [1., 0.92, 0.51, 1.];
        }
        return [0.28, 0.36, 0.78, 1.];
    }
    let f = |offset: f32| 0.63 + 0.37 * ((x + y) as f32 / 98. + offset).cos();
    [f(0.), f(2.094), f(4.189), 1.]
}
pub(super) fn paint(surface: &mut Surface, wet: &mut Surface, pen: Pen, brush: &BrushSettings, path: &[StrokePoint], bounds: Rect) {
    let mut mask = Surface::new(PixelFormat::RGBA8);
    let mut b = brush.clone();
    b.color = [1.; 4];
    b.opacity = 1.;
    let area = render_stroke_clipped(&mut mask, &b, path, None, false, 1., Some(bounds)).intersect(&bounds);
    if area.is_empty() {
        return;
    }
    let input = surface.clone();
    let wet_before = wet.clone();
    for y in area.y0..area.y1 {
        let row = Rect::new(area.x0, y, area.x1, y + 1);
        let mut line = input.read_region(row);
        let mut moisture = wet_before.read_region(row);
        let mut changed = false;
        for (i, pixel) in line.chunks_exact_mut(4).enumerate() {
            let x = area.x0 + i as i32;
            let strength = mask.rgba(x, y)[3];
            if strength <= 0. {
                continue;
            }
            changed = true;
            match pen {
                Pen::Cover => pixel.copy_from_slice(&BLACK),
                Pen::Spectrum | Pen::Sky => pixel.copy_from_slice(&prize(x, y, pen == Pen::Sky)),
                Pen::Water => moisture[i] = strength.max(moisture[i]),
                Pen::Dry => moisture[i] = 0.,
                Pen::Wash => {
                    let a = brush.opacity * strength;
                    let mut tint = brush.color;
                    if moisture[i] > 0. {
                        let mut weight = 1.;
                        for (u, v) in [(-5, 0), (5, 0), (0, 5), (0, -5)] {
                            if !bounds.contains(x + u, y + v) {
                                continue;
                            }
                            let neighbor = input.rgba(x + u, y + v);
                            let part = neighbor[3] * wet_before.rgba(x + u, y + v)[0] * moisture[i];
                            weight += part;
                            for k in 0..3 {
                                tint[k] += part * neighbor[k];
                            }
                        }
                        for value in &mut tint[..3] {
                            *value /= weight;
                        }
                    }
                    let old = pixel[3] * (1. - a);
                    for k in 0..3 {
                        pixel[k] = (pixel[k] * old + tint[k] * a) / (a + old);
                    }
                    pixel[3] = a + old;
                }
                _ => return,
            }
        }
        if changed {
            if matches!(pen, Pen::Water | Pen::Dry) {
                wet.write_region(row, &moisture);
            } else {
                surface.write_region(row, &line);
            }
        }
    }
}

pub(super) fn warp(surface: &mut Surface, pen: Pen, path: &[StrokePoint], radius: f32, strength: f32, bounds: Rect) -> Rect {
    let origin = pos(&path[0]);
    let delta = pos(path.last().unwrap()) - origin;
    let shift = delta.normalized() * delta.length().min(radius);
    let area = Rect::new(origin.x as i32, origin.y as i32, origin.x as i32 + 1, origin.y as i32 + 1).inflate(radius.ceil() as i32).intersect(&bounds);
    let input = surface.clone();
    for y in area.y0..area.y1 {
        let row = Rect::new(area.x0, y, area.x1, y + 1);
        let mut pixels = input.read_region(row);
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let p = vec2((area.x0 + i as i32) as f32, y as f32);
            let d = p - origin;
            let falloff = (1. - d.length_sq() / (radius * radius)).max(0.).powi(2) * strength;
            if falloff == 0. {
                continue;
            }
            let q = match pen {
                Pen::Pull => p - shift * falloff,
                Pen::Swirl => {
                    let (s, c) = (falloff * 3.5).sin_cos();
                    origin + vec2(d.x * c - d.y * s, d.y * c + d.x * s)
                }
                _ => p + Vec2::X * (d.y / radius * 12.).sin() * radius * 0.3 * falloff,
            };
            let color = input.rgba((q.x.round() as i32).clamp(0, bounds.x1 - 1), (q.y.round() as i32).clamp(0, bounds.y1 - 1));
            if color[3] > 0. || pixel[3] == 0. {
                pixel.copy_from_slice(&color);
            }
        }
        surface.write_region(row, &pixels);
    }
    area
}

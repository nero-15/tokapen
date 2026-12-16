//! Pixel-only operations. Decorations always start with the untouched drawing.
use super::Border;
use egui::{ColorImage, Context, TextureHandle};
pub(super) use photocraft_io::pdf::PrintImage as Raster;

pub(super) fn white(width: u32, height: u32) -> Raster {
    Raster { width, height, channels: 3, data: vec![255; width as usize * height as usize * 3], icc: None }
}

pub(super) fn dot(image: &mut Raster, x: i32, y: i32, r: i32, rgb: [u8; 3]) {
    let w = image.width as i32;
    let h = image.height as i32;
    for j in (y - r).max(0)..=(y + r).min(h - 1) {
        let reach = ((r * r - (j - y) * (j - y)) as f32).sqrt() as i32;
        for i in (x - reach).max(0)..=(x + reach).min(w - 1) {
            let at = ((j * w + i) * 3) as usize;
            image.data[at..at + 3].copy_from_slice(&rgb);
        }
    }
}

// Scale the source to fit a box, including the last row and column.
fn place(out: &mut Raster, source: &Raster, area: [u32; 4], rotate: bool) {
    let [left, top, width, height] = area;
    let scale = (width as f64 / source.width as f64).min(height as f64 / source.height as f64);
    let w = (source.width as f64 * scale).round().clamp(1., width as f64) as u32;
    let h = (source.height as f64 * scale).round().clamp(1., height as f64) as u32;
    let x0 = left + (width - w) / 2;
    let y0 = top + (height - h) / 2;
    let coord = |v: u32, n: u32, m: u32| {
        let i = if rotate { n - 1 - v } else { v };
        ((i as u64 * (m - 1) as u64 + ((n - 1) / 2) as u64) / (n - 1).max(1) as u64) as u32
    };
    let columns: Vec<_> = (0..w).map(|x| coord(x, w, source.width)).collect();
    for y in 0..h {
        let row = coord(y, h, source.height) * source.width;
        let target = ((y + y0) * out.width + x0) as usize * 3;
        for (p, &x) in out.data[target..target + w as usize * 3].chunks_exact_mut(3).zip(&columns) {
            let i = (row + x) as usize * 3;
            p.copy_from_slice(&source.data[i..i + 3]);
        }
    }
}

pub(super) fn frame(src: &Raster, kind: Border) -> Raster {
    if kind == Border::None {
        return src.clone();
    }
    // Grow outwards to preserve even a single-pixel mark at the edge.
    let (w, h) = (src.width, src.height);
    let dx = w.div_ceil(16);
    let dy = h.div_ceil(16);
    let mut out = white(w + 2 * dx, h + 2 * dy);
    if kind == Border::Flowers {
        let stride = dx.min(dy).max(6);
        let palette = [[240, 119, 101], [48, 156, 147], [250, 188, 58], [119, 120, 206]];
        let mut flower = |x: u32, y: u32, i: usize| {
            let r = (stride / 8).max(1) as i32;
            for (u, v) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                dot(&mut out, x as i32 + u * r, y as i32 + v * r, r, palette[i % palette.len()]);
            }
            dot(&mut out, x as i32, y as i32, r / 2, [255, 253, 225]);
        };
        for (i, x) in (dx..dx + w).step_by(stride as usize).enumerate() {
            flower(x, dy / 2, i);
            flower(x, dy + h + dy / 2, i + 1);
        }
        for (i, y) in (dy..dy + h).step_by(stride as usize).enumerate() {
            flower(dx / 2, y, i);
            flower(dx + w + dx / 2, y, i + 1);
        }
    }
    // Tiny sources can have a one-pixel border. Copy the picture last so the motif cannot reach inside.
    for (y, row) in src.data.chunks_exact(w as usize * 3).enumerate() {
        let start = ((y + dy as usize) * out.width as usize + dx as usize) * 3;
        out.data[start..start + row.len()].copy_from_slice(row);
    }
    out
}

pub(super) fn card(front: &Raster, back: &Raster, fold: bool) -> Raster {
    let mut out = white(3508, 2480);
    // A 6 mm inset on both faces. The upper panel must be inverted on a tent card.
    place(&mut out, back, [71, 71, 3366, 1098], true);
    place(&mut out, front, [71, 1311, 3366, 1098], false);
    if fold {
        for x in (71..3429).step_by(46) {
            for dx in 0..21 {
                dot(&mut out, x + dx, 1240, 1, [107, 122, 139]);
            }
        }
    }
    out
}

pub(super) fn sheet(source: &Raster) -> Raster {
    // Avoid inflating tiny sources to a full 300 dpi sheet.
    let scale = (source.width as f64 / 297.).max(source.height as f64 / 210.).clamp(1., 3508. / 297.);
    let (w, h) = ((297. * scale).round() as u32, (210. * scale).round() as u32);
    let mut page = white(w, h);
    place(&mut page, source, [0, 0, w, h], false);
    page
}

pub(super) fn texture(ctx: &Context, source: &Raster) -> TextureHandle {
    let scale = (1024. / source.width.max(source.height) as f32).min(1.);
    let (w, h) = ((source.width as f32 * scale).round().max(1.) as u32, (source.height as f32 * scale).round().max(1.) as u32);
    let mut image = white(w, h);
    place(&mut image, source, [0, 0, w, h], false);
    ctx.load_texture("tokapen-page", ColorImage::from_rgb([w as usize, h as usize], &image.data), egui::TextureOptions::LINEAR)
}

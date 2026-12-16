//! The floating piece, its hole and the placement preview are all disposable.
//! Only a successful commit enters the editor's undo stack.
use super::*;
use photocraft_algo::transform::{Homography, Interp, warp_surface_clipped};
use photocraft_color::PixelFormat;
use photocraft_doc::{Layer, LayerId, Rect as Pixels, Size};
use photocraft_raster::Surface;

pub(super) struct Cut {
    pub piece: Document,
    pub hole: Document,
    pub center: Pos2,
}

pub(super) fn raster(w: u32, h: u32, bytes: &[u8]) -> Result<Document, String> {
    let mut piece = Document::new("シール", Size::new(w, h), photocraft_doc::ColorMode::Rgb, photocraft_doc::SampleType::U8);
    let mut layer = Layer::raster("シール", piece.pixel_format());
    layer.surface_mut().ok_or(FAIL)?.try_write_interleaved(piece.bounds(), bytes).map_err(|_| FAIL)?;
    piece.layers.push(layer);
    Ok(piece)
}

pub(super) fn valid(doc: &Document, id: LayerId) -> bool {
    let lock = doc.effective_locks(id);
    !doc.is_background(id)
        && !lock.all
        && !lock.pixels
        && !lock.transparency
        && doc.pixel_format() == PixelFormat::RGBA8
        && doc.layers.iter().any(|l| l.id == id && l.visible && l.surface().is_some())
        && doc.size.area() <= 16_000_000
}

pub(super) fn cut(doc: &Document, id: LayerId, points: &[Pos2], photo: bool) -> Result<Cut, String> {
    if points.len() < 3 || !valid(doc, id) {
        return Err(FAIL.into());
    }
    let bound = Rect::from_points(points);
    let r = Pixels::new(bound.left().floor() as i32, bound.top().floor() as i32, bound.right().ceil() as i32, bound.bottom().ceil() as i32)
        .intersect(&doc.bounds());
    if r.is_empty() {
        return Err(FAIL.into());
    }
    let mut hole = doc.clone();
    let layer = hole.layer_mut(id).and_then(Layer::surface_mut).ok_or(FAIL)?;
    let mut bytes = if photo { photocraft_compose::render(doc, r).to_rgba8().pixels } else { layer.try_to_interleaved(r).map_err(|_| FAIL)? };
    let mut left = bytes.clone();
    let mut hits = Vec::new();
    // Even-odd scan conversion works for self-crossing loops too. Erase
    // precisely the same source pixels we take, without changing selection.
    for y in r.y0..r.y1 {
        hits.clear();
        let fy = y as f32 + 0.5;
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            if (a.y > fy) != (b.y > fy) {
                hits.push(a.x + (b.x - a.x) * (fy - a.y) / (b.y - a.y));
            }
        }
        hits.sort_by(f32::total_cmp);
        let mut n = 0;
        for x in r.x0..r.x1 {
            while n < hits.len() && hits[n] <= x as f32 + 0.5 {
                n += 1;
            }
            let p = 4 * ((y - r.y0) as usize * r.width() as usize + (x - r.x0) as usize);
            if n % 2 == 0 || bytes[p + 3] == 0 {
                bytes[p..p + 4].fill(0);
            } else {
                left[p..p + 4].fill(0);
            }
        }
    }
    if !bytes.chunks_exact(4).any(|p| p[3] != 0) {
        return Err("せんを かこんでね".into());
    }
    if !photo {
        layer.try_write_interleaved(r, &left).map_err(|_| FAIL)?;
    }
    Ok(Cut { piece: raster(r.width(), r.height(), &bytes)?, hole, center: pos2((r.x0 + r.x1) as f32 * 0.5, (r.y0 + r.y1) as f32 * 0.5) })
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub center: Pos2,
    pub scale: f32,
    pub angle: f32,
    pub flip: bool,
}
impl Pose {
    pub fn quad(self, size: Vec2) -> [Pos2; 4] {
        let rot = egui::emath::Rot2::from_angle(self.angle);
        let s = size * 0.5 * self.scale;
        [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)].map(|mut p| {
            if self.flip {
                p.x = -p.x;
            }
            self.center + rot * (p * s)
        })
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Stack {
    Behind,
    Front,
    Ink,
}

fn overlay(dst: &mut Surface, src: &Surface, r: Pixels) -> Result<(), String> {
    let mut buf = dst.try_to_interleaved(r).map_err(|_| FAIL)?;
    let over = src.try_to_interleaved(r).map_err(|_| FAIL)?;
    for (d, s) in buf.chunks_exact_mut(4).zip(over.chunks_exact(4)) {
        let a = u32::from(s[3]) * 255;
        if a == 0 {
            continue;
        }
        let b = u32::from(d[3]) * (255 - u32::from(s[3]));
        for i in 0..3 {
            d[i] = ((u32::from(s[i]) * a + u32::from(d[i]) * b + (a + b) / 2) / (a + b)) as u8;
        }
        d[3] = ((a + b + 127) / 255) as u8;
    }
    dst.try_write_interleaved(r, &buf).map_err(|_| FAIL.into())
}

pub(super) fn apply(mut doc: Document, id: LayerId, piece: &Document, pose: Pose, stack: Stack) -> Result<Document, String> {
    if !valid(&doc, id) {
        return Err(FAIL.into());
    }
    let size = dims(piece);
    let matrix = Homography::rect_to_quad([0., 0., size.x as f64, size.y as f64], pose.quad(size).map(|p| [p.x as f64, p.y as f64])).ok_or(FAIL)?;
    let src = piece.layers.first().and_then(Layer::surface).ok_or(FAIL)?;
    let warped = warp_surface_clipped(src, piece.bounds(), &matrix, Interp::Bilinear, doc.bounds()).map_err(|_| FAIL)?;
    let r = warped.content_bounds().intersect(&doc.bounds());
    if r.is_empty() {
        return Err("かみの なかに おいてね".into());
    }
    let i = doc.layers.iter().position(|l| l.id == id).ok_or(FAIL)?;
    if stack == Stack::Ink {
        overlay(doc.layers[i].surface_mut().ok_or(FAIL)?, &warped, r)?;
    } else {
        let mut layer = Layer::raster("しゃしん", doc.pixel_format());
        *layer.surface_mut().ok_or(FAIL)? = warped;
        if stack == Stack::Front {
            // Preserve the old ink behind the photo; the next stroke must
            // still target the original drawing layer ID above the photo.
            let mut old = Layer::raster("したの せん", doc.pixel_format());
            std::mem::swap(old.surface_mut().ok_or(FAIL)?, doc.layers[i].surface_mut().ok_or(FAIL)?);
            doc.layers.insert(i, old);
            doc.layers.insert(i + 1, layer);
        } else {
            doc.layers.insert(i, layer);
        }
    }
    Ok(doc)
}

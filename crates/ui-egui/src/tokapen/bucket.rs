//! Project the visible ink onto a temporary barrier mask. Only the drawing layer receives paint.
use crate::PhotocraftApp;
use egui::{Rect, TextureHandle, Ui};
use photocraft_algo::selection::{Region, wand_region};
use photocraft_doc::{DocId, LayerId};
const FAILED: &str = "ぬれなかったよ";
type Source = (DocId, LayerId, u64);
pub(super) struct Preview {
    source: Source,
    region: Region,
    tiles: Vec<(TextureHandle, Rect)>,
    paper: Rect,
    clip: Rect,
    rgb: [u8; 3],
}

fn source(app: &PhotocraftApp) -> Option<Source> {
    let st = app.session.active()?;
    let id = st.active_layer?;
    (!st.doc.is_background(id)).then_some((st.doc.id, id, st.revision))
}

pub(super) fn region(mut pixels: Vec<[u8; 4]>, area: photocraft_doc::Rect, seed: (i32, i32)) -> Option<Region> {
    if !area.contains(seed.0, seed.1) {
        return None;
    }
    let w = area.width() as usize;
    let index = (seed.1 - area.y0) as usize * w + (seed.0 - area.x0) as usize;
    let reference = pixels[index];
    for p in &mut pixels {
        *p = if p.iter().zip(reference).all(|(&a, b)| a.abs_diff(b) <= 24) { [255; 4] } else { [0, 0, 0, 255] };
    }
    // Mark bridges in green so they cannot create more bridges on the other axis.
    for (lines, len, start, stride) in [(pixels.len() / w, w, w, 1), (w, pixels.len() / w, 1, w)] {
        for i in 0..lines {
            let mut last: Option<usize> = None;
            for j in 0..len {
                let at = i * start + j * stride;
                if pixels[at][0] != 0 {
                    continue;
                }
                if let Some(previous) = last
                    && j - previous <= 7
                {
                    for k in previous + 1..j {
                        pixels[i * start + k * stride][1] = 0;
                    }
                }
                last = Some(j);
            }
        }
    }
    pixels[index] = [255; 4];
    wand_region(&pixels, area, seed, 0., true, false)
}

// Map the last visible paper edge to its last pixel, even when rounding at
// a non-integral screen scale yields exactly 1.0.
fn seed_at(rect: Rect, p: egui::Pos2, w: u32, h: u32) -> (i32, i32) {
    let uv = (p - rect.min) / rect.size();
    (((uv.x * w as f32) as u32).min(w - 1) as i32, ((uv.y * h as f32) as u32).min(h - 1) as i32)
}

#[cfg(test)]
impl Preview {
    pub(super) fn covers(&self, x: i32, y: i32, at: egui::Pos2) -> bool {
        self.region.at(x, y) > 0. && self.tiles.iter().any(|(_, target)| target.contains(at))
    }
}

pub(super) fn update(slot: &mut Option<Preview>, app: &mut PhotocraftApp, ui: &Ui, rect: Rect, rgb: [u8; 3]) -> Result<(), String> {
    let (pressed, down, released, pos, focused) =
        ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), i.focused));
    if !focused || !pos.is_some_and(|p| ui.clip_rect().contains(p)) || !(down || released) || !pos.is_some_and(|p| rect.contains(p)) {
        *slot = None;
        return Ok(());
    }
    if pressed {
        *slot = None;
        let Some(origin) = ui.input(|i| i.pointer.press_origin()).or(pos).filter(|p| rect.contains(*p) && ui.clip_rect().contains(*p)) else { return Ok(()) };
        let source = source(app).ok_or(FAILED)?;
        let size = app.session.active().ok_or(FAILED)?.doc.size;
        let (w, h) = (size.width, size.height);
        if u64::from(w) * u64::from(h) > 16_000_000 || w == 0 || h == 0 {
            return Err(FAILED.into());
        }
        let seed = seed_at(rect, origin, w, h);
        let (area, pixels) = photocraft_engine::selection_cmds::sample_rgba8(&app.session, true).map_err(|_| FAILED)?;
        let Some(region) = region(pixels, area, seed) else { return Ok(()) };
        // A downsampled whole-sheet thumbnail can omit a narrow region and
        // shift the boundary by several pixels. Tile only the visible region
        // and retain a one-to-one correspondence with the commit mask.
        let clip = ui.clip_rect();
        let visible = clip.intersect(rect);
        let (x0, y0) = seed_at(rect, visible.min, w, h);
        let (x1, y1) = seed_at(rect, visible.max, w, h);
        let area = region.bbox.intersect(&photocraft_doc::Rect::new(x0, y0, x1 + 1, y1 + 1));
        let project = |x, y| rect.min + egui::vec2(x as f32 / w as f32, y as f32 / h as f32) * rect.size();
        let mut tiles = Vec::new();
        let step = ui.input(|i| i.max_texture_side).clamp(1, 1024);
        for y in (area.y0..area.y1).step_by(step) {
            for x in (area.x0..area.x1).step_by(step) {
                let end_x = (x + step as i32).min(area.x1);
                let end_y = (y + step as i32).min(area.y1);
                let dims = [(end_x - x) as usize, (end_y - y) as usize];
                let mut data = Vec::with_capacity(dims[0] * dims[1] * 4);
                for v in y..end_y {
                    for u in x..end_x {
                        data.extend_from_slice(&rgb);
                        data.push((region.at(u, v) * 165.) as u8);
                    }
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(dims, &data);
                let texture = ui.ctx().load_texture("fill", image, egui::TextureOptions::NEAREST);
                tiles.push((texture, Rect::from_min_max(project(x, y), project(end_x, end_y))));
            }
        }
        *slot = Some(Preview { source, region, tiles, paper: rect, clip, rgb });
    }
    if slot.as_ref().is_some_and(|p| p.paper != rect || p.clip != ui.clip_rect() || p.rgb != rgb || Some(p.source) != source(app)) {
        *slot = None;
    }
    if released {
        if let Some(p) = slot.take() {
            let color = app.session.tools.foreground;
            app.session
                .edit("Paint Bucket", |doc, layer| {
                    let selection = doc.selection.clone();
                    let (surface, lock) = photocraft_engine::channel_cmds::target_surface(doc, *layer, &serde_json::json!({}))?;
                    photocraft_algo::paint::bucket_fill_region_src(surface, &p.region, 1., selection.as_ref(), lock, |_, _| color);
                    Ok(())
                })
                .map_err(|_| FAILED)?;
        }
    } else if let Some(p) = slot {
        for (texture, dst) in &p.tiles {
            ui.painter().image(texture.id(), *dst, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)), egui::Color32::WHITE);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_bottom_right_hits_last_pixel() {
        let rect = Rect::from_min_size(egui::pos2(-1200.5, -30.2), egui::vec2(2100., 894.));
        assert_eq!(seed_at(rect, rect.max, 3508, 2480), (3507, 2479));
    }
    #[test]
    fn closes_small_breaks_on_both_axes_only() {
        for vertical in [true, false] {
            for gap in [0, 1, 6, 7, 12] {
                let mut pixels = vec![[255; 4]; 32 * 32];
                for y in 4..28 {
                    for x in 4..28 {
                        if (x == 4 && !(9..9 + gap).contains(&y)) || x == 27 || y == 4 || y == 27 {
                            pixels[if vertical { y * 32 + x } else { x * 32 + y }] = [0, 0, 0, 255];
                        }
                    }
                }
                let r = region(pixels, photocraft_doc::Rect::new(0, 0, 32, 32), (16, 16)).unwrap();
                assert_eq!(r.at(16, 16), 1.);
                assert_eq!(r.at(4, 4), 0.);
                assert_eq!(r.at(0, 0) > 0., gap > 6);
            }
        }
    }
}

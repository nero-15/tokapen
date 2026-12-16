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
    texture: TextureHandle,
}

fn source(app: &PhotocraftApp) -> Option<Source> {
    let st = app.session.active()?;
    let id = st.active_layer?;
    (!st.doc.is_background(id)).then_some((st.doc.id, id, st.revision))
}

fn region(mut pixels: Vec<[u8; 4]>, area: photocraft_doc::Rect, seed: (i32, i32)) -> Option<Region> {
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
        let uv = (origin - rect.min) / rect.size();
        let seed = ((uv.x * w as f32) as i32, (uv.y * h as f32) as i32);
        let (area, pixels) = photocraft_engine::selection_cmds::sample_rgba8(&app.session, true).map_err(|_| FAILED)?;
        let Some(region) = region(pixels, area, seed) else { return Ok(()) };
        let step = w.max(h).div_ceil(768);
        let dims = [w.div_ceil(step) as usize, h.div_ceil(step) as usize];
        let mut data = Vec::with_capacity(dims[0] * dims[1] * 4);
        for y in (0..h).step_by(step as usize) {
            for x in (0..w).step_by(step as usize) {
                data.extend_from_slice(&rgb);
                data.push((region.at(x as i32, y as i32) * 165.) as u8);
            }
        }
        let texture = ui.ctx().load_texture("fill", egui::ColorImage::from_rgba_unmultiplied(dims, &data), Default::default());
        *slot = Some(Preview { source, region, texture });
    }
    if released {
        if let Some(p) = slot.take().filter(|p| Some(p.source) == source(app)) {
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
        ui.painter().image(p.texture.id(), rect, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)), egui::Color32::WHITE);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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

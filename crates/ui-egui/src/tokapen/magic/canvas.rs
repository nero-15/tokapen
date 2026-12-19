use super::*;
use crate::PhotocraftApp;
use egui::{Color32, Shape, Vec2};
use photocraft_doc::{AlphaChannel, DocId, LayerId, Rect as Area};
use std::time::Duration;

const FAILED: &str = "かみに かけなかったよ";
type Source = (DocId, LayerId, u64);
#[derive(Default)]
pub(super) struct Gesture {
    pub(super) source: Option<Source>,
    path: Vec<StrokePoint>,
    moved: f64,
    anchor: bool,
    warp: Option<(Surface, TextureHandle, Area)>,
}
fn snap(path: &[StrokePoint]) -> Option<Vec<StrokePoint>> {
    if path.len() < 2 {
        return None;
    }
    let a = engine::pos(path.first()?);
    let b = engine::pos(path.last()?);
    let mut min = a;
    let mut max = a;
    let mut length = 0.;
    for edge in path.windows(2) {
        let p = engine::pos(&edge[1]);
        min = min.min(p);
        max = max.max(p);
        length += (p - engine::pos(&edge[0])).length();
    }
    if length < 30. {
        return None;
    }
    if (b - a).length() > length * 0.91 {
        return Some(vec![path[0], *path.last()?]);
    }
    let radius = (max - min) * 0.5;
    if radius.x.min(radius.y) < 10. || (b - a).length() > radius.length() * 0.48 || length > radius.length() * 7. {
        return None;
    }
    let center = (min + max) * 0.5;
    let mut corners = 0;
    for sx in [-1., 1.] {
        for sy in [-1., 1.] {
            if path.iter().any(|p| ((engine::pos(p) - center) / radius - vec2(sx, sy)).length() < 0.21) {
                corners += 1;
            }
        }
    }
    let vertices = if corners >= 3 {
        vec![min, vec2(max.x, min.y), max, vec2(min.x, max.y), min]
    } else {
        let error = path.iter().map(|p| (((engine::pos(p) - center) / radius).length() - 1.).abs()).sum::<f32>() / path.len() as f32;
        if error > 0.23 {
            return None;
        }
        let radius = if radius.x.max(radius.y) / radius.x.min(radius.y) < 1.12 { Vec2::splat((radius.x + radius.y) * 0.5) } else { radius };
        (0..=96).map(|i| center + Vec2::angled(i as f32 * std::f32::consts::TAU / 96.) * radius).collect()
    };
    // A closed shape starts at a geometric anchor, not necessarily where the pen
    // went down. Keep a uniform weight from this stroke, including light presses.
    let pressure = path.iter().map(|p| p.pressure).sum::<f32>() / path.len() as f32;
    Some(vertices.into_iter().map(|v| StrokePoint::new(v.x as f64, v.y as f64, pressure)).collect())
}

fn source(app: &PhotocraftApp) -> Option<Source> {
    let st = app.session.active()?;
    let id = st.active_layer?;
    let doc = &st.doc;
    let size = doc.size;
    let surface = doc.layer(id)?.surface()?;
    (!doc.is_background(id)
        && size.width > 0
        && size.height > 0
        && u64::from(size.width) * u64::from(size.height) <= 16_000_000
        && matches!(surface.format(), PixelFormat::RGBA8 | PixelFormat::RGBA16 | PixelFormat::RGBA32F))
    .then_some((doc.id, id, st.revision))
}

fn apply_surface(app: &mut PhotocraftApp, surface: Surface, water: Option<Surface>) -> Result<(), String> {
    app.session
        .edit("まほう", move |doc, layer| {
            let (dst, _) = photocraft_engine::channel_cmds::target_surface(doc, *layer, &serde_json::json!({}))?;
            *dst = surface;
            if let Some(wet) = water {
                if let Some(channel) = doc.channels.iter_mut().find(|c| c.name == pixels::WET && c.spot.is_none()) {
                    channel.surface = wet;
                } else {
                    doc.channels.push(AlphaChannel::new(pixels::WET, wet));
                }
            }
            Ok(())
        })
        .map_err(|_| FAILED.into())
}

impl Kit {
    pub(crate) fn custom_stroke(&self) -> bool {
        self.studio.stencil.is_some()
            || matches!(
                self.pen,
                Pen::Road
                    | Pen::Rails
                    | Pen::Feet
                    | Pen::Band
                    | Pen::Flutter
                    | Pen::Ribbon
                    | Pen::Four
                    | Pen::Six
                    | Pen::Eight
                    | Pen::Spectrum
                    | Pen::Sky
                    | Pen::Cover
                    | Pen::Water
                    | Pen::Wash
                    | Pen::Dry
                    | Pen::Pull
                    | Pen::Swirl
                    | Pen::Wave
                    | Pen::Snap
            )
    }

    fn draw_gesture(&mut self, app: &mut PhotocraftApp, ui: &Ui, rect: Rect) -> Result<(), String> {
        let current = source(app).ok_or(FAILED)?;
        let doc = &app.session.active().ok_or(FAILED)?.doc;
        let area = Area::from_size(doc.size);
        let size = vec2(area.width() as f32, area.height() as f32);
        let zoom = rect.width() / size.x;
        let (press, down, release, pos, origin, focused, time) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.focused,
                i.time,
            )
        });
        let visible = rect.intersect(ui.clip_rect());
        let p = ui.painter().with_clip_rect(visible);
        let project = |v: Vec2| rect.min + v * zoom;
        let center = self.studio.center * size;
        let c = project(center);
        let radius = self.studio.radius * size.x.min(size.y);
        let adjustable = self.studio.stencil.is_some() || matches!(self.pen, Pen::Four | Pen::Six | Pen::Eight);
        if adjustable {
            if let Some(shape) = self.studio.stencil {
                let outline = engine::outline(shape, center, radius);
                p.add(Shape::line(outline.into_iter().map(project).collect(), Stroke::new(2., EDGE)));
            }
            p.circle(c, 10., SELECTED, Stroke::new(1.5, INK));
            p.circle_filled(c, 3., INK);
        }
        let wet = doc.channels.iter().find(|ch| ch.name == pixels::WET && ch.spot.is_none()).map(|ch| &ch.surface);
        if matches!(self.pen, Pen::Water | Pen::Dry)
            && let Some(wet) = wet
        {
            let step = (9. / zoom).ceil().max(1.) as usize;
            for y in (0..area.y1).step_by(step) {
                for x in (0..area.x1).step_by(step) {
                    if wet.rgba(x, y)[0] > 0.1 {
                        p.circle_filled(project(vec2(x as f32, y as f32)), 2., Color32::from_rgb(76, 177, 255));
                    }
                }
            }
        }
        let warp = matches!(self.pen, Pen::Pull | Pen::Swirl | Pen::Wave);
        let pen = self.pen;
        let mut brush = self.adjusted(pen);
        let [r, g, b] = self.rgb();
        brush.color = [r as f32 / 255., g as f32 / 255., b as f32 / 255., 1.];
        brush.erase = pen == Pen::Eraser;
        let warp_strength = self.studio.strength(pen);
        let gesture = &mut self.studio.gesture;
        if !focused || gesture.source != Some(current) {
            *gesture = Gesture::default();
        }
        if !focused {
            return Ok(());
        }
        if let Some((_, texture, box_area)) = &gesture.warp {
            let dst = Rect::from_min_max(project(vec2(box_area.x0 as f32, box_area.y0 as f32)), project(vec2(box_area.x1 as f32, box_area.y1 as f32)));
            p.image(texture.id(), dst, uv(), WHITE);
            let s = (visible.width() / 330.).min(1.);
            let at = visible.center_bottom() - vec2(0., 35. * s);
            for (apply, label) in [(false, "やめる"), (true, "これにする")] {
                let button_rect = Rect::from_center_size(at + vec2(if apply { 78. } else { -78. }, 0.) * s, vec2(144., 52.) * s);
                if button(ui, button_rect, label, WHITE, apply).clicked() {
                    let result = gesture.warp.take();
                    *gesture = Gesture::default();
                    if apply && let Some((surface, ..)) = result {
                        self.studio.pending_warp = Some((current, surface));
                    }
                    ui.ctx().request_repaint();
                    break;
                }
            }
            return Ok(());
        }
        if press {
            *gesture = Gesture::default();
            if let Some(start) = origin.or(pos).filter(|q| visible.contains(*q)) {
                gesture.anchor = adjustable && start.distance(c) <= 13.;
                gesture.source = Some(current);
                gesture.moved = time;
            }
        }
        if gesture.source.is_none() {
            return Ok(());
        }
        if !(down || release) {
            *gesture = Gesture::default();
            return Ok(());
        }
        if let Some(q) = pos {
            let at = (rect.clamp(q) - rect.min) / zoom;
            if gesture.anchor {
                self.studio.center = (at / size).clamp(Vec2::splat(0.02), Vec2::splat(0.98));
                if release {
                    *gesture = Gesture::default();
                }
                ui.ctx().request_repaint();
                return Ok(());
            }
            if gesture.path.last().is_none_or(|last| (engine::pos(last) - at).length() * zoom > 0.8) {
                let pressure = app.stylus.pressure();
                let pressure = if self.pressure && pressure.is_finite() { pressure.clamp(0., 1.) } else { 1. };
                if gesture.path.len() >= 4096 {
                    gesture.path = gesture.path.iter().copied().step_by(2).collect();
                }
                gesture.path.push(StrokePoint::new(at.x as f64, at.y as f64, pressure));
                gesture.moved = time;
            }
        }
        if gesture.path.is_empty() {
            return Ok(());
        }
        let snapped = if pen == Pen::Snap && time - gesture.moved >= 0.48 { snap(&gesture.path) } else { None };
        if !release {
            if pen == Pen::Snap && snapped.is_none() {
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
            let color = if matches!(pen, Pen::Water | Pen::Dry) { Color32::LIGHT_BLUE } else { Color32::from_rgb(r, g, b) };
            let points = snapped.as_deref().unwrap_or(&gesture.path);
            let diameter = |point: StrokePoint| {
                use photocraft_paint::dynamics::{StepInput, base_diameter};
                let step = StepInput { point, direction: 0., initial_direction: 0., step: 0, timed: false };
                (base_diameter(&brush, &step) * zoom).max(1.)
            };
            // A snapped line keeps the pressure of each endpoint. A single egui
            // Stroke can only represent constant width, so join two round caps.
            if let Some([first, last]) = snapped.as_deref()
                && self.pressure
                && self.studio.stencil.is_none()
                && first.pressure != last.pressure
            {
                let a = project(engine::pos(first));
                let b = project(engine::pos(last));
                let normal = (b - a).normalized().rot90();
                let r0 = diameter(*first) * 0.5;
                let r1 = diameter(*last) * 0.5;
                p.add(Shape::convex_polygon(vec![a + normal * r0, b + normal * r1, b - normal * r1, a - normal * r0], color, Stroke::NONE));
                p.circle_filled(a, r0, color);
                p.circle_filled(b, r1, color);
                return Ok(());
            }
            let width = if pen == Pen::Snap { points.last().copied().map_or(1., diameter) } else { (brush.size * zoom).max(1.) };
            for path in engine::copies(pen, points, center) {
                let points = path.iter().map(|v| project(engine::pos(v))).collect::<Vec<_>>();
                if warp {
                    p.circle_stroke(points[0], width * 0.5, Stroke::new(2., EDGE));
                } else if points.len() == 1 {
                    p.circle_filled(points[0], width * 0.5, color);
                } else {
                    p.add(Shape::line(points, Stroke::new(if self.studio.stencil.is_some() { 2. } else { width }, color)));
                }
            }
            return Ok(());
        }
        let mut surface = doc.layer(current.1).and_then(|l| l.surface()).ok_or(FAILED)?.clone();
        let path = std::mem::take(&mut gesture.path);
        ui.ctx().request_repaint();
        if warp {
            let radius = brush.size * 0.5;
            let sample = engine::pos(&path[0]);
            let border =
                Area::new(sample.x as i32, sample.y as i32, sample.x as i32 + 1, sample.y as i32 + 1).inflate((radius * 2.).ceil() as i32 + 1).intersect(&area);
            let composite = photocraft_compose::render(doc, border);
            let mut patch = Surface::new(surface.format());
            patch.write_region(border, composite.px.as_flattened());
            let original = patch.clone();
            let region = pixels::warp(&mut patch, pen, &path, radius, warp_strength, area);
            let mut changed = false;
            // Put just the changed pixels on the copy's editable layer. The
            // protected photo itself and everything outside the circle stay intact.
            for y in region.y0..region.y1 {
                let row = Area::new(region.x0, y, region.x1, y + 1);
                let after = patch.read_region(row);
                let before = original.read_region(row);
                if before == after {
                    continue;
                }
                changed = true;
                let mut line = surface.read_region(row);
                for ((dst, old), new) in line.chunks_exact_mut(4).zip(before.chunks_exact(4)).zip(after.chunks_exact(4)) {
                    if new != old {
                        dst.copy_from_slice(new);
                    }
                }
                surface.write_region(row, &line);
            }
            if !changed {
                *gesture = Gesture::default();
            } else if self.studio.direct_warp {
                // Direct tools commit on lift. Only the opt-in preview in
                // Adjust asks for confirmation before duplicating the sheet.
                *gesture = Gesture::default();
                self.studio.pending_warp = Some((current, surface));
            } else {
                gesture.warp = Some((surface, texture(ui, &patch, region), region));
            }
            return Ok(());
        }
        *gesture = Gesture::default();
        if matches!(pen, Pen::Water | Pen::Wash | Pen::Dry | Pen::Spectrum | Pen::Sky | Pen::Cover) {
            let mut water = wet.cloned().unwrap_or_else(|| Surface::new(PixelFormat::GRAY8));
            pixels::paint(&mut surface, &mut water, pen, &brush, &path, area);
            let moisture = matches!(pen, Pen::Water | Pen::Dry).then_some(water);
            return apply_surface(app, surface, moisture);
        }
        let original = surface.clone();
        engine::draw(&mut surface, &self.studio, pen, &brush, &path, area);
        apply_surface(app, surface, None)?;
        if let Some(shape) = snapped {
            let mut surface = original;
            engine::draw(&mut surface, &self.studio, pen, &brush, &shape, area);
            apply_surface(app, surface, None)?;
        }
        Ok(())
    }
}

impl State {
    pub(crate) fn magic_canvas(&mut self, app: &mut PhotocraftApp, ui: &Ui, rect: Rect) -> Result<(), String> {
        self.kit.draw_gesture(app, ui, rect)?;
        if let Some((expected, surface)) = self.kit.studio.pending_warp.take() {
            if source(app) != Some(expected) {
                return Err(FAILED.into());
            }
            if self.kit.studio.warp_copy != Some(expected.0) {
                self.store.flush(app)?;
                let dir = app
                    .session
                    .active()
                    .and_then(|st| st.path.as_deref())
                    .and_then(|name| std::path::Path::new(name).parent())
                    .ok_or("えを かいてから ためしてね")?
                    .to_owned();
                self.store.duplicate(app, &dir)?;
                self.replay = Default::default();
                self.resume(app)?;
                self.kit.studio.warp_copy = app.session.active().map(|st| st.doc.id);
            }
            apply_surface(app, surface, None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stationary_dots_and_short_paths_never_snap() {
        let p = |x, y| StrokePoint::new(x, y, 1.);
        assert!(snap(&[p(1., 3.)]).is_none());
        assert!(snap(&[p(1., 3.), p(5., 4.)]).is_none());
        assert_eq!(snap(&[p(0., 0.), p(15., 1.), p(50., 0.)]).unwrap().len(), 2);
        assert_eq!(snap(&[p(0., 0.), p(40., 0.), p(40., 60.), p(0., 60.), p(0., 0.)]).unwrap().len(), 5);
    }
}

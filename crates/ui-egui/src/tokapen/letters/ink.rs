//! A stamp is paint on the drawing layer. Its hover image and committed coverage
//! use the very same glyph, including the font's native scale for small kana.
use crate::{PhotocraftApp, tokapen::typography};
use egui::{Color32, Event, PointerButton, Pos2, Rect, Ui, pos2, vec2};
use photocraft_algo::selection::Region;
use photocraft_doc::{Rect as Area, Size};
use std::sync::Arc;

const FAILED: &str = "文字を押せませんでした";

struct Glyph {
    key: (char, u32),
    texture: egui::TextureHandle,
    mask: Vec<u8>,
}

fn glyph(ui: &Ui, ch: char, em: u32) -> Option<Arc<Glyph>> {
    // Reusing a few letters (e.g. GT-R) or changing colour should not copy
    // the font atlas. Keep the cache bounded and local to this egui context.
    let id = egui::Id::unique("tokapen.letters.glyph");
    let mut cache = ui.data(|d| d.get_temp::<Arc<Vec<Arc<Glyph>>>>(id)).unwrap_or_default();
    if let Some(glyph) = cache.iter().find(|g| g.key == (ch, em)) {
        return Some(glyph.clone());
    }
    let scale = ui.ctx().pixels_per_point();
    let mut font = typography::heading(ui, em as f32 / scale);
    let (uv, atlas) = ui.fonts_mut(|fonts| {
        if !fonts.has_glyph(&font, ch) {
            font = egui::FontId::proportional(font.size);
            if !fonts.has_glyph(&font, ch) {
                return None;
            }
        }
        let galley = fonts.layout_no_wrap(ch.to_string(), font, Color32::WHITE);
        let uv = galley.rows.first()?.glyphs.first()?.uv_rect;
        if uv.is_nothing() {
            return None;
        }
        Some((uv, fonts.image()))
    })?;
    // Bitmap fallback faces may store a different native resolution in the atlas.
    let [x, y] = uv.min.map(usize::from);
    let [end_x, end_y] = uv.max.map(usize::from);
    let extent = (uv.size * scale).round();
    let [w, h] = [extent.x as usize, extent.y as usize];
    if w == 0 || h == 0 || w > 1024 || h > 1024 || end_x > atlas.width() || end_y > atlas.height() {
        return None;
    }
    let mut mask = Vec::with_capacity(w * h);
    for row in 0..h {
        for col in 0..w {
            mask.push(atlas[(x + col * (end_x - x) / w, y + row * (end_y - y) / h)].a());
        }
    }
    if mask.iter().all(|&a| a == 0) {
        return None;
    }
    let image = egui::ColorImage::new([w, h], mask.iter().copied().map(Color32::from_white_alpha).collect());
    let texture = ui.ctx().load_texture("tokapen.letter", image, egui::TextureOptions::LINEAR);
    let glyph = Arc::new(Glyph { key: (ch, em), texture, mask });
    let entries = Arc::make_mut(&mut cache);
    entries.truncate(7);
    entries.insert(0, glyph.clone());
    ui.data_mut(|d| d.insert_temp(id, cache));
    Some(glyph)
}

impl Glyph {
    // Snap once in document coordinates. A tap on the last pixel still gets a whole letter.
    fn at(&self, point: Pos2, paper: Rect, size: Size) -> Area {
        let relative = (point - paper.min) / paper.size();
        let [w, h] = self.texture.size().map(|n| n as i32);
        let origin = |p: f32, side: u32, span: i32| ((p * side as f32 - span as f32 * 0.5).round() as i32).clamp(0, side as i32 - span);
        let x = origin(relative.x, size.width, w);
        let y = origin(relative.y, size.height, h);
        Area::new(x, y, x + w, y + h)
    }
}

fn em_size(short: u32, width: usize) -> u32 {
    // Keep the three sizes distinct on small imported pictures. Even on a
    // thumbnail the largest glyph should leave some room around the edges.
    let reference = short.clamp(256, 3500).min(short.saturating_mul(5));
    ((reference as f32 * [0.046, 0.085, 0.142][width.min(2)]).round() as u32).max(1)
}

pub(in crate::tokapen) fn paint(app: &mut PhotocraftApp, ui: &Ui, rect: Rect, ch: char, rgb: [u8; 3], width: usize) -> Result<(), String> {
    let visible = rect.intersect(ui.clip_rect());
    if !visible.is_positive() || !ui.input(|i| i.focused) {
        return Ok(());
    }
    // Use the original down coordinates even if a whole drag or several taps
    // arrived together. A shelf drag must never turn into a mark on release.
    let (presses, hover) = ui.input(|i| {
        let presses = i
            .events
            .iter()
            .filter_map(|event| match event {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if visible.contains(*pos) => Some(*pos),
                _ => None,
            })
            .collect::<Vec<_>>();
        (presses, i.pointer.hover_pos().filter(|p| !i.pointer.primary_down() && visible.contains(*p)))
    });
    if presses.is_empty() && hover.is_none() {
        return Ok(());
    }
    let st = app.session.active().ok_or(FAILED)?;
    let size = st.doc.size;
    let short = size.width.min(size.height);
    crate::tokapen::paper::writable(&st.doc, st.active_layer.ok_or(FAILED)?)?;
    if short == 0 || u64::from(size.width) * u64::from(size.height) > 16_000_000 {
        return Err(FAILED.into());
    }
    let em = em_size(short, width);
    let Some(letter) = glyph(ui, ch, em).filter(|g| {
        let [w, h] = g.texture.size();
        w <= size.width as usize && h <= size.height as usize
    }) else {
        return if presses.is_empty() { Ok(()) } else { Err("この文字を表示できません".into()) };
    };
    let [r, g, b] = rgb;
    if presses.is_empty()
        && let Some(pos) = hover
    {
        let area = letter.at(pos, rect, size);
        let zoom = rect.size() / vec2(size.width as f32, size.height as f32);
        let project = |x, y| rect.min + zoom * vec2(x as f32, y as f32);
        let dst = Rect::from_min_max(project(area.x0, area.y0), project(area.x1, area.y1));
        let painter = ui.painter().with_clip_rect(visible);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        // The outline is a placement guide only. White on white and black on
        // scratch paper must both remain visible before pressing.
        let edge = if u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) >= 1280 { Color32::from_black_alpha(100) } else { Color32::from_white_alpha(160) };
        for delta in [egui::Vec2::X, -egui::Vec2::X, egui::Vec2::Y, -egui::Vec2::Y] {
            painter.image(letter.texture.id(), dst.translate(delta), uv, edge);
        }
        painter.rect_stroke(dst.expand(3.), 4., egui::Stroke::new(1., crate::tokapen::screen::EDGE), egui::StrokeKind::Outside);
        painter.image(letter.texture.id(), dst, uv, Color32::from_rgba_unmultiplied(r, g, b, 185));
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    for pos in presses {
        let region = Region { bbox: letter.at(pos, rect, size), mask: letter.mask.clone() };
        let color = [r as f32 / 255., g as f32 / 255., b as f32 / 255., 1.];
        app.session
            .edit("文字スタンプ", |doc, layer| {
                let selection = doc.selection.clone();
                let (surface, lock) = photocraft_engine::channel_cmds::target_surface(doc, *layer, &serde_json::json!({}))?;
                photocraft_algo::paint::bucket_fill_region_src(surface, &region, 1., selection.as_ref(), lock, |_, _| color);
                Ok(())
            })
            .map_err(|_| FAILED)?;
        ui.ctx().request_repaint();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, pos2, vec2};
    use serde_json::json;

    #[test]
    fn widths_stay_distinct_even_on_small_photos() {
        for short in [16, 80, 300, 2480, 4000] {
            let [small, medium, large] = [0, 1, 2].map(|width| em_size(short, width));
            assert!(0 < small && small < medium && medium < large && large <= short);
        }
    }

    #[test]
    fn letters_keep_diacritics_small_kana_and_punctuation() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let local = typography::installed_heading().is_some();
        for scale in [1., 1.25, 2.] {
            let mut input = RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
            ctx.run_ui(input, |ui| {
                let shape = |ch| glyph(ui, ch, 80).unwrap_or_else(|| panic!("missing {ch} at {scale}x"));
                for ch in "210GT-Raz".chars() {
                    let ink = shape(ch);
                    assert!(ink.mask.iter().any(|&a| a > 0));
                    assert!(std::sync::Arc::ptr_eq(&ink, &shape(ch)));
                }
                if local {
                    let face = typography::heading(ui, 24.);
                    for ch in crate::tokapen::letters::Alphabet::ALL.into_iter().flat_map(|a| a.chars().chars()) {
                        assert!(ui.fonts_mut(|f| f.has_glyph(&face, ch) || f.has_glyph(&egui::FontId::proportional(24.), ch)), "missing {ch}");
                    }
                    for ch in "ありがとう！ペンギンきゃっ★。・♪♡".chars() {
                        assert!(shape(ch).mask.iter().any(|&a| a > 0));
                    }
                    for (a, b) in [('は', 'ば'), ('べ', 'ぺ'), ('キ', 'ギ')] {
                        assert_ne!(shape(a).mask, shape(b).mask);
                    }
                    for (small, large) in [('ゃ', 'や'), ('ッ', 'ツ'), ('。', 'あ')] {
                        assert!(shape(small).mask.len() < shape(large).mask.len());
                    }
                }
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn only_presses_starting_on_visible_paper_stamp_and_one_undo_removes_one_letter() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width":400,"height":300,"background":"white"})).unwrap();
        app.run("layer.new.layer", json!({})).unwrap();
        app.session.active_mut().unwrap().history.clear();
        let paper = Rect::from_min_size(pos2(10., 10.), vec2(400., 300.));
        let ctx = egui::Context::default();
        let frame = |app: &mut PhotocraftApp, events| {
            let input = RawInput { screen_rect: Some(paper.expand(10.)), events, ..Default::default() };
            ctx.run_ui(input, |ui| {
                ui.set_clip_rect(Rect::from_min_max(pos2(50., 10.), paper.max));
                paint(app, ui, paper, 'A', [12, 134, 199], 1).unwrap();
            })
            .textures_delta
            .clear();
        };
        let press = |x, pressed| Event::PointerButton { pos: pos2(x, 160.), pressed, button: PointerButton::Primary, modifiers: Default::default() };
        let pixels = |app: &PhotocraftApp| {
            let st = app.session.active().unwrap();
            st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Area::from_size(st.doc.size))
        };
        let blank = pixels(&app);
        frame(&mut app, vec![Event::PointerMoved(paper.center())]);
        frame(&mut app, vec![press(30., true), press(210., false)]);
        assert!(!app.session.active().unwrap().history.can_undo());
        frame(&mut app, vec![press(110., true)]);
        let first = pixels(&app);
        assert!(blank != first);
        assert!(first.chunks_exact(4).any(|p| (p[0] * 255.).round() == 12. && (p[1] * 255.).round() == 134. && (p[2] * 255.).round() == 199. && p[3] == 1.));
        frame(&mut app, vec![Event::PointerMoved(pos2(250., 160.))]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![press(250., false)]);
        assert!(first == pixels(&app));
        frame(&mut app, vec![press(410., true), press(410., false)]);
        let both = pixels(&app);
        assert!(both != first);
        crate::tokapen::history(&mut app, false);
        assert!(first == pixels(&app));
        crate::tokapen::history(&mut app, true);
        assert!(both == pixels(&app));
        crate::tokapen::history(&mut app, false);
        crate::tokapen::history(&mut app, false);
        assert!(blank == pixels(&app));
    }
}

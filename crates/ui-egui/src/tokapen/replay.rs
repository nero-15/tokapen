//! A short in-memory flipbook of committed changes to this sheet only.
use super::screen::{EDGE, INK};
use crate::PhotocraftApp;
use egui::{Align2, Color32, ColorImage, Context, FontId, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};
use photocraft_doc::DocId;
use photocraft_engine::DocState;
use photocraft_raster::Rgba8Image;
use std::{collections::VecDeque, time::Duration};

// Even for square sheets the ring holds at most 32 MiB of RGBA8 pixels.
const MAX_FRAMES: usize = 32;
const SIDE: u32 = 512;
const FRAME_SECONDS: f64 = 0.32;

#[derive(Default)]
pub(super) struct Replay {
    pub(super) still: bool,
    source: Option<(DocId, u64)>,
    frames: VecDeque<Rgba8Image>,
    playing: Option<Movie>,
}

#[derive(Default)]
struct Movie {
    next: usize,
    stopping: bool,
    due: f64,
    texture: Option<TextureHandle>,
}

impl Replay {
    pub(super) fn active(&self) -> bool {
        self.playing.is_some()
    }
    pub(super) fn stop(&mut self) {
        self.playing = None;
    }
    pub(super) fn record(&mut self, app: &PhotocraftApp) {
        match app.session.active() {
            None => *self = Self::default(),
            Some(st) if app.live_stroke.is_none() => self.observe(st),
            Some(st) if self.source.is_some_and(|(id, _)| id != st.doc.id) => *self = Self::default(),
            _ => {}
        }
    }

    fn observe(&mut self, st: &DocState) {
        if self.source.is_some_and(|(id, _)| id != st.doc.id) {
            *self = Self::default();
        }
        let key = (st.doc.id, st.revision);
        if self.source == Some(key) {
            return;
        }
        let previous = self.source.replace(key);
        let (w, h) = photocraft_compose::thumbnail_size(&st.doc, SIDE);
        // Use the navigator's incremental renderer for small strokes. The
        // revision log already includes the reach of any layer effects.
        let image = if let Some(last) = self.frames.back()
            && (last.width, last.height) == (w, h)
            && let Some(damage) = previous.and_then(|(_, rev)| st.damage_since(rev))
        {
            if damage.is_empty() {
                return;
            }
            let patch = photocraft_compose::render_reduced_damage(&st.doc, w, h, damage);
            let r = patch.rect;
            if r.is_empty() {
                return;
            }
            let mut image = last.clone();
            let bytes = patch.to_rgba8();
            for (dy, row) in bytes.pixels.chunks_exact(r.width() as usize * 4).enumerate() {
                let at = ((r.y0 as usize + dy) * w as usize + r.x0 as usize) * 4;
                image.pixels[at..at + row.len()].copy_from_slice(row);
            }
            image
        } else {
            photocraft_compose::thumbnail(&st.doc, SIDE)
        };
        if self.frames.back() != Some(&image) {
            if self.frames.len() == MAX_FRAMES {
                self.frames.pop_front();
            }
            self.frames.push_back(image);
        }
    }

    pub(super) fn start(&mut self, ctx: &Context) -> Result<(), String> {
        if self.frames.len() < 2 {
            return Err("すこし かいてから おしてね".into());
        }
        self.playing = Some(Movie::default());
        ctx.request_repaint();
        Ok(())
    }

    /// Consume the entire stop gesture, including release, before returning
    /// control to the canvas. No replay frame is ever installed in the editor.
    pub(super) fn show(&mut self, ui: &mut Ui) -> bool {
        let Some(movie) = &mut self.playing else { return false };
        let (now, pressed, down) = ui.input(|i| (i.time, i.pointer.any_pressed(), i.pointer.primary_down()));
        let next = self.still
            && super::screen::button(ui, Rect::from_center_size(ui.max_rect().right_top() + vec2(-56., 24.), vec2(98., 40.)), "つぎ", Color32::WHITE, false)
                .clicked();
        let pressed = pressed && (!self.still || ui.input(|i| i.pointer.interact_pos().is_some_and(|p| p.y > ui.max_rect().top() + 50.)));
        let advance = if movie.stopping {
            false
        } else if pressed {
            movie.stopping = true;
            movie.next = self.frames.len() - 1;
            true
        } else {
            if self.still { movie.texture.is_none() || next } else { now >= movie.due }
        };
        if advance {
            if movie.next == self.frames.len() {
                self.playing = None;
                return false;
            }
            let image = &self.frames[movie.next];
            let color = ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.pixels);
            if let Some(texture) = &mut movie.texture {
                texture.set(color, TextureOptions::LINEAR);
            } else {
                movie.texture = Some(ui.ctx().load_texture("tokapen-replay", color, TextureOptions::LINEAR));
            }
            movie.next += 1;
            movie.due = now + FRAME_SECONDS;
        }
        if let Some(texture) = &movie.texture {
            movie.paint(ui, texture, self.frames.len());
        }
        if movie.stopping && !down {
            self.playing = None;
            ui.ctx().request_repaint();
        } else if !movie.stopping && !self.still {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(movie.due - now));
        }
        true
    }
}

impl Movie {
    fn paint(&self, ui: &Ui, texture: &TextureHandle, count: usize) {
        let area = ui.max_rect();
        let scale = (area.width() / 480.).min(area.height() / 240.).min(1.);
        let top = area.top() + 52. * scale;
        let paper = Rect::from_min_max(pos2(area.left(), top), area.max).shrink(8. * scale);
        let size = texture.size_vec2();
        let ratio = (paper.width() / size.x).min(paper.height() / size.y);
        let rect = Rect::from_center_size(paper.center(), size * ratio);
        let painter = ui.painter();
        painter.rect_filled(rect, 0., Color32::WHITE);
        painter.image(texture.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
        let label = format!("おすと とまる    {} / {}", self.next, count);
        painter.text(area.center_top() + vec2(0., 24. * scale), Align2::CENTER_CENTER, label, FontId::proportional(22. * scale), INK);
        painter.hline(area.left()..=area.left() + area.width() * self.next as f32 / count as f32, top, (3. * scale, EDGE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocraft_doc::{Color, ColorMode, Document, Rect as Damage, SampleType, Size};
    use std::sync::Arc;

    fn paper() -> DocState {
        DocState::new(Document::with_background("test", Size::new(768, 496), ColorMode::Rgb, SampleType::U8, Color::WHITE), None)
    }

    fn mark(st: &mut DocState, x: i32) {
        let surface = Arc::make_mut(st.doc_mut()).layers[0].surface_mut().unwrap();
        for dx in 0..6 {
            surface.write_pixel(x + dx, 50, &[1., 0., 0., 1.]);
        }
        st.revision += 1;
        st.last_damage = Some(Damage::from_xywh(x, 50, 6, 1));
        st.record_damage();
    }

    #[test]
    fn records_visible_changes_only_and_evicts_the_oldest_frame() {
        let mut replay = Replay::default();
        let mut st = paper();
        replay.observe(&st);
        let first = replay.frames[0].clone();
        replay.observe(&st);
        assert!(replay.start(&Context::default()).is_err());
        for i in 0..MAX_FRAMES {
            mark(&mut st, 10 * i as i32);
            replay.observe(&st);
            replay.observe(&st);
        }
        assert_eq!(replay.frames.len(), MAX_FRAMES);
        let prior = replay.frames[0].clone();
        mark(&mut st, 0);
        replay.observe(&st);
        assert!(replay.frames[0] == prior, "an identical image should not evict a frame");
        assert!(replay.frames[0] != first);
        assert!(replay.frames.back().unwrap() == &photocraft_compose::thumbnail(&st.doc, SIDE));
        assert!(replay.frames.iter().map(|image| image.pixels.len()).sum::<usize>() <= 32 * 1024 * 1024);
    }

    #[test]
    fn switching_documents_discards_the_old_movie_even_at_the_same_revision() {
        let mut replay = Replay::default();
        let mut st = paper();
        replay.observe(&st);
        mark(&mut st, 20);
        replay.observe(&st);
        let ctx = Context::default();
        replay.start(&ctx).unwrap();
        let mut other = paper();
        other.revision = st.revision;
        replay.observe(&other);
        assert_eq!(replay.frames.len(), 1);
        assert!(replay.start(&ctx).is_err());
        assert!(replay.frames[0] == photocraft_compose::thumbnail(&other.doc, SIDE));
    }

    #[test]
    fn playback_finishes_and_stop_gesture_cannot_draw_on_the_paper() {
        use egui::{Event, PointerButton, RawInput};
        let mut replay = Replay::default();
        let mut st = paper();
        replay.observe(&st);
        mark(&mut st, 10);
        replay.observe(&st);
        let ctx = Context::default();
        let frame = |replay: &mut Replay, time, events| {
            let mut shown = false;
            ctx.run_ui(RawInput { time: Some(time), events, ..Default::default() }, |ui| shown = replay.show(ui)).textures_delta.clear();
            shown
        };
        let press = |pressed| Event::PointerButton { pos: pos2(100., 100.), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        replay.start(&ctx).unwrap();
        assert!(frame(&mut replay, 0., vec![]));
        assert!(frame(&mut replay, 0.1, vec![press(true)]));
        assert!(frame(&mut replay, 0.2, vec![press(false)]));
        assert!(!frame(&mut replay, 0.3, vec![]));
        replay.start(&ctx).unwrap();
        assert!(frame(&mut replay, 1., vec![]));
        assert!(frame(&mut replay, 1.4, vec![]));
        assert!(!frame(&mut replay, 1.8, vec![]));
    }
}

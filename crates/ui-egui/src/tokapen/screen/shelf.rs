//! The pen shelf scrolls in whole rows. Its draggable thumb, wheel input and
//! keyboard navigation all share the same range, including a partial last row.
use super::{EDGE, Layout};
use egui::{Pos2, Rect, Sense, Ui, vec2};

#[derive(Default)]
pub(in crate::tokapen) struct Shelf {
    pub(super) first: usize,
    drag: Option<Drag>,
    pub(super) dragging: bool,
}

enum Drag {
    Grid { origin: Pos2, first: usize },
    Thumb { grab: f32 },
}

struct Bar {
    track: Rect,
    thumb: Rect,
    last: usize,
}

impl Bar {
    fn new(layout: &Layout, first: usize, count: usize) -> Option<Self> {
        let last = layout.clamp_start(usize::MAX, count) / layout.columns();
        if last == 0 {
            return None;
        }
        let track = layout.track();
        let height = track.height() * layout.slots() as f32 / (layout.slots() + last * layout.columns()) as f32;
        let pos = (first / layout.columns()).min(last) as f32 / last as f32;
        let thumb = Rect::from_min_size(track.min + vec2(0., (track.height() - height) * pos), vec2(track.width(), height));
        Some(Self { track, thumb, last })
    }
    fn row(&self, y: f32, grab: f32) -> usize {
        let pos = ((y - grab - self.track.top()) / (self.track.height() - self.thumb.height())).clamp(0., 1.);
        (pos * self.last as f32).round() as usize
    }
}

impl Shelf {
    pub(super) fn show_bar(&self, ui: &Ui, layout: &Layout, count: usize) {
        let Some(bar) = Bar::new(layout, self.first, count) else { return };
        let response = ui.interact(bar.track, ui.make_persistent_id("tokapen.shelf.scroll"), Sense::drag());
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_author_id("shelf.scroll");
            node.set_role(egui::accesskit::Role::ScrollBar);
            node.set_label("筆のスクロール");
            node.set_min_numeric_value(0.);
            node.set_max_numeric_value(bar.last as f64);
            node.set_numeric_value((self.first / layout.columns()) as f64);
        });
        let s = layout.scale;
        let active = response.hovered() || matches!(self.drag, Some(Drag::Thumb { .. }));
        let inset = vec2(if active { 3. } else { 5. } * s, 0.);
        ui.painter().rect_filled(bar.track.shrink2(inset), 6, egui::Color32::from_rgb(208, 228, 239));
        ui.painter().rect_filled(bar.thumb.shrink2(inset), 6, if active { super::INK } else { EDGE });
    }

    // Each drag belongs to the control where contact began. Moving a pen from
    // a card to the track must not start a second gesture, or select a brush.
    pub(super) fn scroll(&mut self, ui: &Ui, layout: &Layout, count: usize, wheel: &mut f32) -> bool {
        let old = self.first;
        self.first = layout.clamp_start(self.first, count);
        let bar = Bar::new(layout, self.first, count);
        if bar.is_none() {
            *wheel = 0.;
        }
        let (press, down, release, pos, origin, focused) = ui.input(|i| {
            // A complete tap may arrive in one frame. egui clears press_origin
            // on release, so the final pointer position alone cannot tell us
            // which surface owned that gesture.
            let origin = i.pointer.press_origin().or_else(|| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => Some(*pos),
                    _ => None,
                })
            });
            (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), origin, i.focused)
        });
        if !focused || !(down || release) || press {
            self.cancel();
        }
        if focused
            && press
            && let Some(origin) = origin.or(pos).filter(|p| layout.grid().contains(*p))
        {
            self.drag = Some(if let Some(bar) = bar.as_ref().filter(|b| b.track.contains(origin)) {
                let grab = if bar.thumb.contains(origin) { origin.y - bar.thumb.top() } else { bar.thumb.height() * 0.5 };
                Drag::Thumb { grab }
            } else {
                Drag::Grid { origin, first: self.first }
            });
            *wheel = 0.;
        }
        let cols = layout.columns();
        if let (Some(drag), Some(pos)) = (&self.drag, pos) {
            match *drag {
                Drag::Thumb { grab } => {
                    self.dragging = true;
                    self.first = bar.map_or(0, |b| b.row(pos.y, grab) * cols);
                }
                Drag::Grid { origin, first } => {
                    self.dragging |= origin.distance(pos) > 5. || !layout.grid().contains(pos);
                    if self.dragging {
                        let rows = ((origin.y - pos.y) / layout.row_height()).round() as isize;
                        self.first = layout.clamp_start(first.saturating_add_signed(rows.saturating_mul(cols as isize)), count);
                    }
                }
            }
        } else if wheel.abs() >= 36. {
            let rows = (*wheel / 36.).trunc() as isize;
            *wheel %= 36.;
            self.first = layout.clamp_start(self.first.saturating_add_signed(rows.saturating_mul(cols as isize)), count);
        }
        if release {
            self.drag = None;
        }
        if self.dragging || old != self.first {
            ui.ctx().request_repaint();
        }
        self.dragging || old != self.first
    }
    pub(super) fn cancel(&mut self) {
        self.drag = None;
        self.dragging = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhotocraftApp;
    use crate::tokapen::{
        Scene,
        model::{Pen, PenGroup},
        screen::{Action, controls},
    };
    use egui::{Event, PointerButton, RawInput};
    fn pointer(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() }
    }
    #[test]
    fn scroll_range_and_thumb_match_even_at_a_partial_last_row() {
        for (w, h) in [(1366., 768.), (960., 540.), (500., 800.), (1920., 1080.)] {
            for left in [false, true] {
                let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h))).handed(left);
                for count in 0..=43 {
                    let Some(start) = Bar::new(&layout, 0, count) else {
                        assert!(count <= layout.slots());
                        continue;
                    };
                    assert_eq!(start.track.top(), start.thumb.top());
                    let last = layout.clamp_start(usize::MAX, count);
                    let end = Bar::new(&layout, last, count).unwrap();
                    assert!((end.thumb.bottom() - end.track.bottom()).abs() < 0.001);
                    assert!((last + layout.slots() - count) < layout.columns());
                    assert!(end.thumb.height() >= 20.);
                    assert!(!end.track.intersects(layout.paper));
                    for i in 0..layout.slots() {
                        assert!(!end.track.intersects(layout.tool(i)));
                    }
                }
            }
        }
    }

    #[test]
    fn drag_track_and_cards_in_both_directions_without_choosing_a_tool() {
        let app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        let ctx = app.ctx().clone();
        for (w, h) in [(1366., 768.), (960., 540.), (500., 800.)] {
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for left in [true, false] {
                let layout = Layout::new(bounds).handed(left);
                let mut kit = crate::tokapen::model::Kit::default();
                let mut studio = crate::tokapen::studio::Studio::default();
                studio.category = PenGroup::Effects;
                let count = studio.pens(&kit).len();
                let last = layout.clamp_start(usize::MAX, count);
                let top = Bar::new(&layout, 0, count).unwrap().thumb.center();
                let bottom = Bar::new(&layout, last, count).unwrap().thumb.center();
                let mut drag = |from, to| {
                    for event in [Event::PointerMoved(from), pointer(from, true), Event::PointerMoved(to), pointer(to, false)] {
                        let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
                        ctx.run_ui(input, |ui| {
                            kit.shelf.scroll(ui, &layout, count, &mut kit.scroll);
                            assert!(controls::show_recent(&app, ui, &kit, &layout, &studio).is_none());
                        })
                        .textures_delta
                        .clear();
                    }
                    kit.shelf.first
                };
                assert_eq!(drag(top, bottom), last);
                assert_eq!(drag(bottom, top), 0);
                let a = layout.tool(0).center();
                let b = layout.tool(layout.columns()).center();
                assert_eq!(drag(b, a), layout.columns());
                assert_eq!(drag(a, b), 0);
                assert_eq!(kit.pen, Pen::Ink);
            }
        }
    }

    #[test]
    fn a_batched_drag_ending_over_the_page_still_belongs_to_the_shelf() {
        let ctx = egui::Context::default();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
        let layout = Layout::new(bounds);
        for count in [3, 40] {
            let mut shelf = Shelf::default();
            let start = layout.tool(0).center();
            let end = layout.paper.center();
            let events = vec![Event::PointerMoved(start), pointer(start, true), Event::PointerMoved(end), pointer(end, false)];
            let mut wheel = 0.;
            ctx.run_ui(RawInput { screen_rect: Some(bounds), events, ..Default::default() }, |ui| {
                shelf.scroll(ui, &layout, count, &mut wheel);
                assert!(shelf.dragging);
            })
            .textures_delta
            .clear();
            ctx.run_ui(Default::default(), |ui| {
                shelf.scroll(ui, &layout, count, &mut wheel);
                assert!(!shelf.dragging);
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn the_active_category_drives_keyboard_navigation_even_when_empty() {
        use egui::Key::*;
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.scene = Scene::Drawing;
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(960., 540.)));
        app.ctx()
            .run_ui(Default::default(), |ui| {
                state.set_pen_group(PenGroup::Recent);
                state.studio.queued.extend([Tab, Tab, Enter].map(|k| (k, false)));
                assert!(matches!(state.keyboard(ui, &layout), Some(Action::Color(0))));
                state.set_pen_group(PenGroup::Recent);
                state.studio.queued.extend([Tab, ArrowLeft, Enter].map(|k| (k, false)));
                assert!(matches!(state.keyboard(ui, &layout), Some(Action::Group(PenGroup::Effects))));
                state.set_pen_group(PenGroup::Effects);
                state.studio.queued.extend([Tab, ArrowLeft, Enter].map(|k| (k, false)));
                assert!(matches!(state.keyboard(ui, &layout), Some(Action::Tool(Pen::Rainbow))));
                assert!(state.kit.shelf.first > 0);
                state.set_pen_group(PenGroup::Basic);
                state.studio.queued.extend([Tab, ArrowDown, ArrowRight, Enter].map(|k| (k, false)));
                assert!(matches!(state.keyboard(ui, &layout), Some(Action::Tool(Pen::Eraser))));
                assert_eq!(state.kit.shelf.first, 0);
                assert_eq!(state.kit.pen, Pen::Ink);
            })
            .textures_delta
            .clear();
    }

    #[test]
    fn wheel_and_trackpad_scroll_only_the_shelf() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
        let layout = Layout::new(bounds);
        let state = app.tokapen.as_mut().unwrap();
        state.scene = Scene::Drawing;
        state.kit.rail = Some(layout.tools());
        let ctx = app.ctx().clone();
        let mut send = |pos, unit, dy| {
            let wheel = Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit,
                delta: vec2(0., dy),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
            };
            let mut input = RawInput { screen_rect: Some(bounds), events: vec![Event::PointerMoved(pos), wheel], ..Default::default() };
            assert!(crate::tokapen::input::filter(&mut app, &mut input));
            assert!(!input.events.iter().any(|e| matches!(e, Event::MouseWheel { .. })));
            let kit = &mut app.tokapen.as_mut().unwrap().kit;
            ctx.run_ui(input, |ui| {
                kit.shelf.scroll(ui, &layout, 40, &mut kit.scroll);
            })
            .textures_delta
            .clear();
            kit.shelf.first
        };
        let spot = layout.grid().center();
        use egui::MouseWheelUnit::{Line, Point};
        assert_eq!(send(spot, Line, -1.), 2);
        assert_eq!(send(spot, Point, -18.), 2);
        assert_eq!(send(spot, Point, -18.), 4);
        assert_eq!(send(layout.paper.center(), Line, -3.), 4);
        assert_eq!(send(spot, Line, 2.), 0);
    }
}

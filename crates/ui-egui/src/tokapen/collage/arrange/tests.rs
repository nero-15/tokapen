use super::*;
use egui::{Event, PointerButton, RawInput};

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}

#[test]
fn interrupted_moves_and_taps_cannot_leak_across_focus_or_layout_changes() {
    for right in [true, false] {
        let ctx = Context::default();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(960., 640.));
        let size = vec2(96., 64.);
        let piece = pieces::raster(16, 16, &[0, 255, 0, 255].repeat(256)).unwrap();
        let mut placement = Placement::new(&ctx, piece, false);
        let mut frame = |right, events| {
            let mut pose = None;
            ctx.run_ui(RawInput { screen_rect: Some(bounds), events, ..Default::default() }, |ui| {
                let l = Layout::new(bounds, right);
                pose = Some(placement.update_pose(ui, &l, fit(l.pane, size), size));
            })
            .textures_delta
            .clear();
            pose.unwrap()
        };
        let r = fit(Layout::new(bounds, right).pane, size);
        let start = r.center();
        let dest = start + vec2(80., 20.);
        let original = frame(right, vec![Event::PointerMoved(start)]);
        frame(right, vec![button(start, true)]);
        assert_ne!(frame(right, vec![Event::PointerMoved(dest)]).center, original.center);
        // Losing and regaining focus can occur in the same native frame.
        let restored = frame(right, vec![Event::WindowFocused(false), Event::WindowFocused(true), button(dest, false)]);
        assert_eq!(restored.center, original.center);
        frame(right, vec![Event::PointerMoved(start)]);
        frame(right, vec![button(start, true)]);
        assert_ne!(frame(right, vec![Event::PointerMoved(dest)]).center, original.center);
        assert_eq!(frame(!right, vec![Event::PointerMoved(dest)]).center, original.center);
        assert_eq!(frame(!right, vec![button(dest, false)]).center, original.center);
        let edge = r.left_top() + vec2(2., 2.);
        frame(right, vec![Event::PointerMoved(edge)]);
        frame(right, vec![button(edge, true)]);
        frame(right, vec![Event::WindowFocused(false), Event::WindowFocused(true)]);
        assert_eq!(frame(right, vec![button(edge, false)]).center, original.center);
        frame(right, vec![button(edge, true)]);
        let placed = frame(right, vec![button(edge, false)]);
        assert!(placed.center.x < 1. && placed.center.y < 1.);
        assert_eq!(frame(!right, vec![]).center, placed.center);
    }
}

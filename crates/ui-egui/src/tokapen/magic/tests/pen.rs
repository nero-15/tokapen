//! Synthetic pointer readings at the UI's stylus boundary, without tablet hardware.
use super::*;
use crate::PhotocraftApp;
use craft::behavior::PointerSample;
use egui::pos2;

fn ink(app: &PhotocraftApp) -> Vec<u8> {
    let st = app.session.active().unwrap();
    let surface = st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap();
    let mut pixels = vec![[0; 4]; 400 * 400];
    surface.read_rgba8_into(Area::new(0, 0, 400, 400), &mut pixels);
    pixels.into_iter().map(|p| p[3]).collect()
}

fn stroke(app: &mut PhotocraftApp, state: &mut State, path: &[Pos2], pressure: Option<f32>, hold: bool) {
    let ctx = app.ctx().clone();
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.));
    let button = |pos, pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
    let mut time = ctx.input(|i| i.time);
    let revision = app.session.active().unwrap().revision;
    let mut frame = |event: Option<Event>, delta: f64| {
        time += delta;
        let input = RawInput { screen_rect: Some(bounds), time: Some(time), events: event.into_iter().collect(), ..Default::default() };
        app.stylus.record_pointer(time * 1000., pressure.map(PointerSample::new));
        ctx.run_ui(input, |ui| state.magic_canvas(app, ui, bounds).unwrap()).textures_delta.clear();
        app.session.active().unwrap().revision
    };
    frame(Some(Event::PointerMoved(path[0])), 0.01);
    frame(Some(button(path[0], true)), 0.01);
    for &p in &path[1..] {
        frame(Some(Event::PointerMoved(p)), 0.01);
    }
    if hold {
        assert_eq!(frame(None, 0.55), revision, "a preview must not edit the drawing");
    }
    frame(Some(button(*path.last().unwrap(), false)), 0.01);
}

fn configure(app: &mut PhotocraftApp, state: &mut State, pressure: bool, width: usize) {
    state.studio.settings.pressure = pressure;
    state.studio.settings.steady = false;
    state.prepare_studio(app);
    app.stylus.use_pressure = state.kit.pressure;
    state.kit.set_width(width);
    state.kit.apply(app).unwrap();
}

#[test]
fn held_shapes_undo_to_the_exact_freehand_then_to_blank_with_mouse_and_pen() {
    let oval = |ry: f32| {
        (0..=16)
            .map(|i| {
                let radius = if i == 3 { 0.78 } else { 1. };
                pos2(200., 200.) + Vec2::angled(i as f32 * std::f32::consts::TAU / 16.) * vec2(100., ry) * radius
            })
            .collect::<Vec<_>>()
    };
    let shapes = [
        vec![pos2(70., 150.), pos2(200., 190.), pos2(330., 150.)],
        vec![pos2(75., 90.), pos2(200., 125.), pos2(325., 90.), pos2(325., 310.), pos2(75., 310.), pos2(75., 90.)],
        oval(100.),
        oval(65.),
    ];
    for path in shapes {
        let coverage = [None, Some(0.2)].map(|pressure| {
            let (mut app, mut state, _dir) = fixture(Snap);
            configure(&mut app, &mut state, true, 1);
            let blank = ink(&app);
            stroke(&mut app, &mut state, &path, pressure, false);
            let hand = ink(&app);
            assert!(hand != blank);
            state.step_history(&mut app, false).unwrap();
            assert!(ink(&app) == blank);
            stroke(&mut app, &mut state, &path, pressure, true);
            let snapped = ink(&app);
            assert!(snapped != hand && snapped != blank);
            state.step_history(&mut app, false).unwrap();
            assert!(ink(&app) == hand);
            state.step_history(&mut app, false).unwrap();
            assert!(ink(&app) == blank);
            state.step_history(&mut app, true).unwrap();
            assert!(ink(&app) == hand);
            state.step_history(&mut app, true).unwrap();
            assert!(ink(&app) == snapped);
            snapped.iter().filter(|&&a| a > 127).count()
        });
        assert!(coverage[1] > 0 && coverage[1] < coverage[0], "snapping discarded the pen width: {coverage:?}");
    }
}

#[test]
fn synthetic_pressure_is_optional_and_reversible_at_every_width() {
    let (mut app, mut state, _dir) = fixture(Snap);
    let path = [pos2(60., 200.), pos2(340., 200.)];
    let rows = [0, 1, 2].map(|width| {
        let mut measure = |enabled, pressure| {
            configure(&mut app, &mut state, enabled, width);
            stroke(&mut app, &mut state, &path, pressure, false);
            let pixels = ink(&app);
            let diameter = (0..400).filter(|y| pixels[y * 400 + 200] > 127).count();
            state.step_history(&mut app, false).unwrap();
            diameter
        };
        let fixed = measure(false, Some(0.1));
        let mouse = measure(true, None);
        let pen = measure(true, Some(0.1));
        let firm = measure(true, Some(1.));
        let restored = measure(false, Some(0.1));
        assert!(pen > 0 && pen < firm, "width {width}, light {pen}, firm {firm}");
        assert_eq!([mouse, firm, restored], [fixed; 3]);
        [fixed, pen]
    });
    for pair in rows.windows(2) {
        assert!(pair[0][0] < pair[1][0] && pair[0][1] < pair[1][1], "{rows:?}");
    }
}

// Exercise the ordinary ink tool through the installed pointer feed as well as
// the magic gesture path above. At this pane size one paper pixel is one point.
#[test]
fn ink_widths_follow_the_synthetic_tablet_feed_and_return_to_mouse_width() {
    let (mut app, mut state, _dir) = fixture(Ink);
    let ctx = app.ctx().clone();
    let pane = Rect::from_min_size(Pos2::ZERO, Vec2::splat(416.));
    let a = pos2(68., 208.);
    let b = pos2(348., 208.);
    let button = |pos, pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
    let mut time = 0.;
    let widths = [0, 1, 2].map(|width| {
        let expected: usize = [10, 25, 56][width];
        let mut draw = |enabled, pressure: Option<f32>| {
            // At 1x, canvas::paint_tool::brush_doc_point adds half a physical
            // pixel to mouse coordinates. Pen coordinates already name the dab
            // center. Exercise both sources at identical document positions.
            let offset = if pressure.is_some() { Vec2::splat(0.5) } else { Vec2::ZERO };
            let (a, b) = (a + offset, b + offset);
            configure(&mut app, &mut state, enabled, width);
            for events in [vec![], vec![Event::PointerMoved(a)], vec![button(a, true)], vec![Event::PointerMoved(b)], vec![button(b, false)], vec![]] {
                time += 0.01;
                app.stylus.feed.set(pressure.map(|pressure| crate::stylus::PenSample { pressure, ..Default::default() }));
                let input = RawInput { screen_rect: Some(pane), time: Some(time), events, ..Default::default() };
                ctx.run_ui(input, |ui| state.paint_pane(&mut app, ui, pane, 1.)).textures_delta.clear();
            }
            assert_eq!(app.stylus.use_pressure, enabled);
            assert_eq!(app.session.tools.brush.size, expected as f32);
            let pixels = ink(&app);
            let diameter = (0..400).filter(|y| pixels[y * 400 + 200] > 127).count();
            state.step_history(&mut app, false).unwrap();
            assert!(ink(&app).iter().all(|&a| a == 0));
            diameter
        };
        // Compare the same device and brush mode before and after the toggle.
        // The fixed and pressure-controlled rasterizers can differ at the
        // antialiased edge, even with an identical requested diameter.
        let before_mouse = draw(false, None);
        let before_pen = draw(false, Some(0.2));
        let mouse = draw(true, None);
        let light = draw(true, Some(0.2));
        let after_pen = draw(false, Some(0.2));
        let after_mouse = draw(false, None);
        assert_eq!(before_mouse, after_mouse);
        assert_eq!(before_pen, after_pen);
        assert!(light > 0 && light < mouse && light < after_pen, "width {width}, light {light}, mouse {mouse}, fixed {after_pen}");
        for diameter in [mouse, before_mouse, before_pen, after_mouse, after_pen] {
            assert!(diameter.abs_diff(expected) <= 1, "nominal {expected}, measured {diameter}");
        }
        println!("ink diameter {expected}: mouse {before_mouse}/{mouse}/{after_mouse}, pen {before_pen}/{light}/{after_pen}");
        [mouse, light]
    });
    for pair in widths.windows(2) {
        assert!(pair[0][0] < pair[1][0] && pair[0][1] < pair[1][1], "{widths:?}");
    }
}

fn feed(app: &PhotocraftApp, pressure: Option<f32>) {
    app.stylus.feed.set(pressure.map(|pressure| crate::stylus::PenSample { pressure, ..Default::default() }));
}

#[test]
fn trial_pad_uses_current_feed_and_drops_stale_pen_pressure_for_mouse() {
    let (mut app, mut state, _dir) = fixture(Snap);
    configure(&mut app, &mut state, true, 1);
    state.kit.magic_open = true;
    let ctx = app.ctx().clone();
    let pane = Rect::from_min_size(Pos2::ZERO, vec2(960., 640.));
    let a = pane.center() + vec2(-90., 48.);
    let b = pane.center() + vec2(90., 48.);
    let button = |pos, pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
    let original = app.session.active().unwrap().doc.clone();
    let mut time = 0.;
    for (enabled, start, end) in [(true, Some(0.15), Some(0.85)), (true, None, None), (false, Some(0.2), Some(0.4))] {
        state.kit.pressure = enabled;
        for (events, pressure) in [
            (vec![], start),
            (vec![Event::PointerMoved(a)], start),
            (vec![button(a, true)], start),
            (vec![Event::PointerMoved(b)], end),
            (vec![button(b, false)], end),
        ] {
            time += 0.01;
            feed(&app, pressure);
            let input = RawInput { screen_rect: Some(pane), time: Some(time), events, ..Default::default() };
            ctx.run_ui(input, |ui| state.draw(&mut app, ui).unwrap()).textures_delta.clear();
        }
        let points = &state.kit.pad.points;
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].pressure, if enabled { start.unwrap_or(1.) } else { 1. });
        assert_eq!(points[1].pressure, if enabled { end.unwrap_or(1.) } else { 1. });
        assert!(std::sync::Arc::ptr_eq(&original, &app.session.active().unwrap().doc));
    }
}

#[test]
fn snap_tracks_the_feed_during_drag_and_previews_both_line_weights() {
    for (steady, start, end) in [(false, 0.15, 1.), (true, 1., 0.15)] {
        let (mut app, mut state, _dir) = fixture(Snap);
        configure(&mut app, &mut state, true, 2);
        state.studio.settings.steady = steady;
        state.prepare_studio(&app);
        state.kit.apply(&mut app).unwrap();
        let ctx = app.ctx().clone();
        let pane = Rect::from_min_size(Pos2::ZERO, Vec2::splat(416.));
        let a = pos2(68., 208.);
        let b = pos2(348., 208.);
        let button = |pos, pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
        let mut preview = [0.; 2];
        for (time, events, pressure) in [
            (0., vec![], start),
            (0.01, vec![Event::PointerMoved(a)], start),
            (0.02, vec![button(a, true)], start),
            (0.03, vec![Event::PointerMoved(pos2(208., 236.))], 0.5),
            (0.04, vec![Event::PointerMoved(b)], end),
            (0.60, vec![], end),
            (0.61, vec![button(b, false)], end),
        ] {
            feed(&app, Some(pressure));
            let input = RawInput { screen_rect: Some(pane), time: Some(time), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| state.paint_pane(&mut app, ui, pane, 1.));
            output.textures_delta.clear();
            if time == 0.60 {
                assert!(ink(&app).iter().all(|&a| a == 0));
                for clipped in output.shapes {
                    if let egui::Shape::Circle(cap) = clipped.shape {
                        for (i, point) in [a, b].into_iter().enumerate() {
                            if cap.center.distance(point) < 0.1 && cap.fill.a() > 0 {
                                preview[i] = cap.radius * 2.;
                            }
                        }
                    }
                }
            }
        }
        let pixels = ink(&app);
        let actual = [80, 320].map(|x| (0..400).filter(|y| pixels[y * 400 + x] > 127).count() as f32);
        assert!((actual[1] - actual[0]) * (end - start) > 10., "stroke {actual:?}, steady {steady}");
        for i in 0..2 {
            assert!((preview[i] - actual[i]).abs() < 6., "preview {preview:?}, stroke {actual:?}, steady {steady}");
        }
        state.step_history(&mut app, false).unwrap();
        assert!(ink(&app) != pixels);
        state.step_history(&mut app, false).unwrap();
        assert!(ink(&app).iter().all(|&a| a == 0));
    }
}

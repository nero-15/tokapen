use super::*;
#[test]
fn sampled_path_keeps_distance_across_speed_and_turns() {
    let points = |n| (0..=n).map(|i| StrokePoint::new(200. * i as f64 / n as f64, 70., 1.)).collect::<Vec<_>>();
    assert_eq!(engine::samples(&points(1), 16.), engine::samples(&points(25), 16.));
    assert_eq!(engine::samples(&points(1)[..1], 16.).len(), 1);
}
#[test]
fn stencil_clips_a_spray_stroke() {
    let mut surface = Surface::new(PixelFormat::RGBA8);
    let bounds = photocraft_doc::Rect::new(0, 0, 240, 240);
    let mut kit = Kit::default();
    kit.select(Pen::Spray);
    kit.studio.stencil = Some(Pen::Round);
    let mut brush = kit.adjusted(kit.pen);
    brush.color = [1.; 4];
    let path = [StrokePoint::new(0., 120., 1.), StrokePoint::new(239., 120., 1.)];
    engine::draw(&mut surface, &kit.studio, kit.pen, &brush, &path, bounds);
    let mut count = 0;
    for y in 0..240 {
        for x in 0..240 {
            if surface.rgba(x, y)[3] > 0. {
                assert!((x as f32 - 120.).hypot(y as f32 - 120.) < 65.);
                count += 1;
            }
        }
    }
    assert!(count > 0);
}
use egui::{Event, PointerButton, RawInput};

#[test]
fn trying_a_different_effect_and_cancelling_preserves_the_kit() {
    let ctx = egui::Context::default();
    let mut kit = Kit::default();
    kit.select(Pen::Pearl);
    kit.select(Pen::Ink);
    kit.magic_open = true;
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(960., 640.));
    for (delta, expected) in [(vec2(0., -137.), None), (vec2(0., 48.), None), (vec2(-130., 211.), Some(false))] {
        let pos = bounds.center() + delta;
        let button = |pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
        let mut result = None;
        for event in [Event::PointerMoved(pos), button(true), button(false)] {
            let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
            ctx.run_ui(input, |ui| result = show(ui, &mut kit, 1.).or(result)).textures_delta.clear();
        }
        assert_eq!(result, expected);
    }
    assert_eq!(kit.pen, Pen::Ink);
    assert_eq!(kit.magic_pen, Pen::Pearl);
    assert_eq!(kit.pad.choice, Some(Pen::Stardust));
    assert_eq!(kit.pad.points.len(), 1);
}

#[test]
fn scratch_colours_are_spatial_and_cover_is_reversible() {
    let area = Area::new(0, 0, 110, 100);
    for pen in [Sky, Spectrum] {
        let mut image = Surface::new(PixelFormat::RGBA8);
        image.fill_rect(area, &pixels::BLACK);
        let mut wet = Surface::new(PixelFormat::GRAY8);
        let brush = Kit::default().adjusted(pen);
        let path = [StrokePoint::new(20., 40., 1.), StrokePoint::new(99., 46., 1.)];
        pixels::paint(&mut image, &mut wet, pen, &brush, &path, area);
        let result = image.read_region(area);
        pixels::paint(&mut image, &mut wet, Cover, &brush, &path, area);
        assert_ne!(image.read_region(area), result);
        pixels::paint(&mut image, &mut wet, pen, &brush, &path, area);
        assert_eq!(image.read_region(area), result);
    }
}

#[test]
fn water_does_not_sample_black_from_transparency_and_dry_stops_bleeding() {
    let area = Area::new(0, 0, 80, 80);
    let path = [StrokePoint::new(40., 40., 1.)];
    let mut brush = Kit::default().adjusted(Wash);
    brush.color = [0., 0., 1., 1.];
    let mut wet = Surface::new(PixelFormat::GRAY8);
    let mut image = Surface::new(PixelFormat::RGBA8);
    image.write_pixel(35, 40, &[1., 0., 0., 1.]);
    pixels::paint(&mut image, &mut wet, Water, &brush, &path, area);
    let mut dry = image.clone();
    pixels::paint(&mut image, &mut wet, Wash, &brush, &path, area);
    let tint = image.rgba(40, 40);
    assert!(tint[0] > 0.2 && tint[2] > 0.2 && (tint[0] + tint[2] - 1.).abs() < 0.02);
    pixels::paint(&mut dry, &mut wet, Dry, &brush, &path, area);
    pixels::paint(&mut dry, &mut wet, Wash, &brush, &path, area);
    assert_eq!(dry.rgba(40, 40)[..3], [0., 0., 1.]);
}

#[test]
fn edge_warp_is_local_and_has_no_transparent_gaps() {
    let area = Area::new(0, 0, 128, 96);
    for pen in [Wave, Pull, Swirl] {
        let mut surface = Surface::new(PixelFormat::RGBA8);
        surface.fill_rect(area, &[1., 0., 0., 1.]);
        surface.fill_rect(Area::new(100, 0, 128, 96), &[0., 1., 0., 1.]);
        let copy = surface.read_region(area);
        let path = [StrokePoint::new(4., 30., 1.), StrokePoint::new(24., 3., 1.)];
        pixels::warp(&mut surface, pen, &path, 36., 1., area);
        assert_eq!(surface.read_region(area), copy);
    }
}

#[test]
fn kaleidoscope_has_the_requested_number_of_reflections_about_a_custom_center() {
    let center = vec2(41., 67.);
    let path = [StrokePoint::new(60., 51., 1.)];
    for (pen, count) in [(Four, 4), (Six, 6), (Eight, 8)] {
        let copies = engine::copies(pen, &path, center);
        assert_eq!(copies.len(), count);
        for arm in &copies {
            let radius = (engine::pos(&arm[0]) - center).length();
            assert!((radius - 19_f32.hypot(16.)).abs() < 0.001);
        }
        assert_eq!(engine::pos(&copies[1][0]), vec2(22., 51.));
    }
}

#[test]
fn long_rail_and_ribbon_strokes_have_no_holes_at_the_turn() {
    let bounds = Area::new(0, 0, 320, 180);
    for pen in [Road, Rails, Feet, Ribbon, Flutter, Band] {
        let mut image = Surface::new(PixelFormat::RGBA8);
        let mut brush = Kit::default().adjusted(pen);
        brush.color = [0.02, 0.5, 0.8, 1.];
        brush.size = 33.;
        let path = [StrokePoint::new(32., 66., 1.), StrokePoint::new(252., 66., 1.), StrokePoint::new(32., 120., 1.)];
        engine::draw(&mut image, &Studio::default(), pen, &brush, &path, bounds);
        for x in (34..244).step_by(10) {
            let found = ((x - 14)..=(x + 14)).any(|cx| (40..90).any(|y| image.rgba(cx, y)[3] > 0.5));
            assert!(found, "{pen:?} skipped a section");
        }
    }
}

#[test]
fn opening_every_category_and_cancelling_on_a_tall_display_leaves_the_kit_untouched() {
    let ctx = egui::Context::default();
    let mut kit = Kit::default();
    kit.select(Mirror);
    kit.set_width(2);
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(500., 800.));
    let mut click = |offset: Vec2| {
        let pos = bounds.center() + offset * (500. / 880.);
        let mut accepted = None;
        let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        for event in [Event::PointerMoved(pos), press(true), press(false)] {
            let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
            ctx.run_ui(input, |ui| accepted = show(ui, &mut kit, f32::NAN).or(accepted)).textures_delta.clear();
        }
        (kit.pad.tab.unwrap_or(0), accepted)
    };
    for tab in 0..TABS.len() {
        assert_eq!(click(vec2((tab % 6) as f32 * 144. - 360., (tab / 6) as f32 * 55. - 281.)), (tab, None));
    }
    assert_eq!(click(vec2(-285., 218.)).1, Some(false));
    assert_eq!(kit.pen, Mirror);
    assert_eq!(kit.width(), 2);
}

fn fixture(pen: Pen) -> (Box<crate::PhotocraftApp>, Box<State>, tempfile::TempDir) {
    let mut app = crate::PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    let dir = tempfile::tempdir().unwrap();
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(dir.path().join("art"));
    app.run("file.new", serde_json::json!({"width":400,"height":400,"background":"white"})).unwrap();
    app.run("layer.new.layer", serde_json::json!({"name":"おえかき"})).unwrap();
    app.session.active_mut().unwrap().history.clear();
    state.kit.select(pen);
    state.resume(&mut app).unwrap();
    (app, state, dir)
}
fn gesture(app: &mut crate::PhotocraftApp, state: &mut State, start: Pos2, end: Pos2) {
    let ctx = app.ctx().clone();
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.));
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [Event::PointerMoved(start), press(start, true), Event::PointerMoved(end), press(end, false)] {
        let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
        ctx.run_ui(input, |ui| state.magic_canvas(app, ui, bounds).unwrap()).textures_delta.clear();
    }
}
#[test]
fn wet_mark_survives_native_save_and_drying_is_one_history_step() {
    let (mut app, mut state, _dir) = fixture(Water);
    let mark = egui::pos2(160., 170.);
    gesture(&mut app, &mut state, mark, mark);
    let moisture = |doc: &photocraft_doc::Document| doc.channels.iter().find(|c| c.name == pixels::WET).unwrap().surface.rgba(160, 170)[0];
    let doc = &app.session.active().unwrap().doc;
    assert!(moisture(doc) > 0.9);
    let data = photocraft_io::export(doc, "paper.pcraft", &Default::default()).unwrap().bytes;
    let restored = photocraft_format::load_from_bytes(&data).unwrap();
    assert!(moisture(&restored) > 0.9);
    state.kit.select(Dry);
    gesture(&mut app, &mut state, mark, mark);
    assert_eq!(moisture(&app.session.active().unwrap().doc), 0.);
    crate::tokapen::history(&mut app, false);
    assert!(moisture(&app.session.active().unwrap().doc) > 0.9);
}
#[test]
fn warp_previews_are_disposable_and_confirmation_targets_a_new_copy() {
    let (mut app, mut state, _dir) = fixture(Pull);
    app.run("paint.stroke", serde_json::json!({"points":[[150,80,1],[150,230,1]],"size":26,"color":"#d34c51"})).unwrap();
    let pixels = |app: &crate::PhotocraftApp| photocraft_io::pcraft_full_composite(&app.session.active().unwrap().doc).unwrap().pixels;
    let original = pixels(&app);
    let source = app.session.active().unwrap().doc.id;
    let a = egui::pos2(150., 160.);
    let b = egui::pos2(220., 160.);
    gesture(&mut app, &mut state, a, b);
    assert_eq!(pixels(&app), original);
    let cancel = egui::pos2(122., 365.);
    gesture(&mut app, &mut state, cancel, cancel);
    assert_eq!(pixels(&app), original);
    assert_eq!(app.session.active().unwrap().doc.id, source);
    gesture(&mut app, &mut state, a, b);
    let accept = egui::pos2(278., 365.);
    gesture(&mut app, &mut state, accept, accept);
    assert_ne!(app.session.active().unwrap().doc.id, source);
    assert_ne!(pixels(&app), original);
    crate::tokapen::history(&mut app, false);
    assert_eq!(pixels(&app), original);
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 2);
}

#[test]
fn stencil_sample_and_paper_use_the_same_remembered_radius() {
    let (mut app, mut state, _dir) = fixture(Ink);
    for shape in [Round, CutStar, Leaf] {
        let painted = [0, 1, 2].map(|width| {
            state.kit.pad.choice = Some(shape);
            state.kit.pad.width = Some(width);
            state.finish_magic(&mut app, true).unwrap();
            assert_eq!(state.kit.pen, Ink);
            let mut trial = Studio::default();
            trial.set_stencil(shape, state.kit.magic_width(shape));
            assert_eq!(state.kit.studio.radius, trial.radius);
            assert_eq!(trial.radius, [0.12, 0.25, 0.42][width]);
            let mut surface = Surface::new(PixelFormat::RGBA8);
            let mut brush = state.kit.adjusted(Ink);
            brush.color = [1.; 4];
            brush.size = 165.;
            let area = Area::new(0, 0, 480, 160);
            engine::draw(&mut surface, &trial, Ink, &brush, &sample(0), area);
            surface.read_region(area).chunks_exact(4).filter(|p| p[3] > 0.5).count()
        });
        assert!(painted[0] > 0 && painted[0] < painted[1] && painted[1] < painted[2]);
    }
}

#[test]
fn roller_and_scratch_strokes_round_trip_as_one_edit_with_visible_pixels_only() {
    use crate::tokapen::export::{Kind, image};
    for pen in [Road, Rails, Feet, Spectrum, Sky] {
        let (mut app, mut state, _dir) = fixture(pen);
        if matches!(pen, Spectrum | Sky) {
            state.kit.studio.sheet = Some(pen);
            app.session
                .edit("scratch", |doc, layer| {
                    let area = Area::from_size(doc.size);
                    let (surface, _) = photocraft_engine::channel_cmds::target_surface(doc, *layer, &serde_json::json!({}))?;
                    surface.fill_rect(area, &pixels::BLACK);
                    doc.channels.push(photocraft_doc::AlphaChannel::new(marker(pen), Surface::new(PixelFormat::GRAY8)));
                    Ok(())
                })
                .unwrap();
        }
        let visible = |app: &crate::PhotocraftApp| photocraft_io::pcraft_full_composite(&app.session.active().unwrap().doc).unwrap().pixels;
        let before = visible(&app);
        gesture(&mut app, &mut state, egui::pos2(24., 200.), egui::pos2(376., 200.));
        let after = visible(&app);
        assert!(after != before, "{pen:?}");
        assert!(app.session.undo());
        assert!(visible(&app) == before);
        assert!(app.session.redo());
        assert!(visible(&app) == after);
        let doc = &app.session.active().unwrap().doc;
        let native = photocraft_format::save_to_bytes(doc, &Default::default()).unwrap();
        let reopened = photocraft_format::load_from_bytes(&native).unwrap();
        let frozen = image::render(&reopened).unwrap();
        assert!(frozen.data == image::render(doc).unwrap().data);
        for kind in [Kind::Png, Kind::Pdf] {
            let data = image::encode(frozen.clone(), kind).unwrap();
            assert!(!data.is_empty());
            assert!(!data.windows(marker(pen).len()).any(|w| w == marker(pen).as_bytes()));
        }
    }
}

#[path = "tests/pen.rs"]
mod pen;

#[test]
fn shelf_items_cover_the_effect_groups_and_do_not_edit_on_selection() {
    use crate::tokapen::model::{EFFECTS, TOOLS};
    assert_eq!(GROUPS.iter().flatten().count(), 30);
    for pen in EFFECTS {
        assert_eq!(GROUPS.iter().flatten().filter(|(p, _)| *p == pen).count(), if pen == Snap { 3 } else { 1 });
    }
    let (mut app, mut state, _dir) = fixture(Ink);
    let original = app.session.active().unwrap().doc.clone();
    let revision = app.session.active().unwrap().revision;
    for pen in TOOLS.into_iter().chain(EFFECTS) {
        let old = state.kit.pen;
        if pen == Cover {
            assert!(state.select_brush(&mut app, pen).is_err());
            assert_eq!(state.kit.pen, old);
        } else {
            state.select_brush(&mut app, pen).unwrap();
            if matches!(pen, Spectrum | Sky | Round | CutStar | Leaf | Pull | Swirl | Wave) {
                assert!(state.kit.magic_open);
                assert_eq!(state.kit.pad.choice, Some(pen));
                state.finish_magic(&mut app, false).unwrap();
                assert_eq!(state.kit.pen, old);
            } else {
                assert!(!state.kit.magic_open);
                assert_eq!(state.kit.pen, pen);
            }
        }
        let doc = app.session.active().unwrap();
        assert_eq!(doc.revision, revision);
        assert!(!doc.history.can_undo());
        assert!(std::sync::Arc::ptr_eq(&doc.doc, &original));
    }
}

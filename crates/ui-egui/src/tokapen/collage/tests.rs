use super::*;
use photocraft_doc::{Color, ColorMode, Layer, SampleType, Size};

fn paper() -> (Document, photocraft_doc::LayerId) {
    let mut d = Document::with_background("test", Size::new(96, 64), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let mut l = Layer::raster("おえかき", d.pixel_format());
    let id = l.id;
    let s = l.surface_mut().unwrap();
    s.write_pixel(9, 12, &[1., 0., 0., 1.]);
    s.write_pixel(50, 20, &[0., 0., 1., 1.]);
    d.layers.push(l);
    (d, id)
}

#[test]
fn crop_moves_only_ink_and_preserves_edges_and_source() {
    let (doc, id) = paper();
    let crop = pieces::cut(&doc, id, &[pos2(0., 0.), pos2(20., 0.), pos2(20., 20.), pos2(0., 20.)], false).unwrap();
    assert_eq!(crop.piece.layers[0].surface().unwrap().pixel(1, 1)[3], 0.);
    assert_eq!(crop.hole.layer(id).unwrap().surface().unwrap().pixel(9, 12)[3], 0.);
    assert_eq!(crop.hole.layer(id).unwrap().surface().unwrap().pixel(50, 20), [0., 0., 1., 1.]);
    assert_eq!(doc.layer(id).unwrap().surface().unwrap().pixel(9, 12), [1., 0., 0., 1.]);
    assert!(pieces::cut(&doc, id, &[pos2(30., 0.), pos2(40., 0.), pos2(40., 5.)], false).is_err());
}

#[test]
fn path_uses_travelled_distance_not_nearest_point_at_a_crossing() {
    let points = [pos2(0., 0.), pos2(10., 10.), pos2(0., 10.), pos2(10., 0.)];
    assert_eq!(play::along(&points, 0.), points[0]);
    assert_eq!(play::along(&points, 1.), points[3]);
    assert!(play::along(&points, 0.5).distance(pos2(5., 10.)) < 0.001);
    assert_eq!(play::along(&points[..1], 0.7), points[0]);
}

fn place(x: f32, y: f32) -> pieces::Pose {
    pieces::Pose { center: pos2(x, y), scale: 1., angle: 0., flip: false }
}

#[test]
fn two_photos_keep_their_order_on_reopen_and_each_placement_undoes_once() {
    let (doc, id) = paper();
    let photo = pieces::raster(16, 16, &[0, 255, 0, 255].repeat(256)).unwrap();
    let mut session = photocraft_engine::Session::new();
    session.add_document(doc, None);
    let render = |s: &photocraft_engine::Session| photocraft_compose::thumbnail(&s.active().unwrap().doc, 96);
    let before = render(&session);
    let mut revisions = vec![before];
    for stack in [pieces::Stack::Behind, pieces::Stack::Front] {
        let updated = pieces::apply((*session.active().unwrap().doc).clone(), id, &photo, place(10., 12.), stack).unwrap();
        session
            .edit("place", move |d, _| {
                *d = updated;
                Ok(())
            })
            .unwrap();
        let current = render(&session);
        let i = (12 * 96 + 9) * 4;
        assert_eq!(&current.pixels[i..i + 4], if stack == pieces::Stack::Behind { &[255, 0, 0, 255] } else { &[0, 255, 0, 255] });
        assert_eq!(session.active().unwrap().active_layer, Some(id));
        revisions.push(current);
    }
    let bytes = photocraft_format::save_to_bytes(&session.active().unwrap().doc, &Default::default()).unwrap();
    let reopened = photocraft_format::load_from_bytes(&bytes).unwrap();
    assert_eq!(photocraft_compose::thumbnail(&reopened, 96), revisions[2]);
    use crate::tokapen::export::{Kind, image};
    for (kind, name) in [(Kind::Png, "art.png"), (Kind::Pdf, "art.pdf")] {
        let bytes = image::encode(image::render(&reopened).unwrap(), kind).unwrap();
        let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
        let out = photocraft_io::import_with_options(name, &bytes, &options).unwrap().document;
        let w = out.size.width;
        let h = out.size.height;
        let y = ((h as f32 - 64. * w as f32 / 96.) / 2. + 12.5 * w as f32 / 96.).floor() as u32;
        let px = photocraft_compose::flatten(&out);
        let sample = px.px[(y * w + (w * 19 / 192)) as usize];
        assert!(sample[0] < 0.1 && sample[1] > 0.9 && sample[2] < 0.1, "{name} front layer {sample:?}");
    }
    for i in [1, 0] {
        assert!(session.undo());
        assert_eq!(render(&session), revisions[i]);
    }
    assert!(!session.undo());
    for i in [1, 2] {
        assert!(session.redo());
        assert_eq!(render(&session), revisions[i]);
    }
}

#[test]
fn move_copy_and_flip_preserve_alpha_and_refuse_an_empty_crop() {
    let (doc, id) = paper();
    let r = arrange::polygon(true, &[pos2(20., 20.), pos2(0., 0.)]);
    let crop = pieces::cut(&doc, id, &r, false).unwrap();
    let mut pose = place(30., 10.);
    pose.flip = true;
    for (base, old_alpha) in [(crop.hole, 0.), (doc, 1.)] {
        let moved = pieces::apply(base, id, &crop.piece, pose, pieces::Stack::Ink).unwrap();
        let ink = moved.layer(id).unwrap().surface().unwrap();
        assert_eq!(ink.pixel(30, 12), [1., 0., 0., 1.]);
        assert_eq!(ink.pixel(9, 12)[3], old_alpha);
        assert_eq!(ink.pixel(29, 12)[3], 0.);
    }
}

#[test]
fn a_sticker_keeps_transparency_when_saved_and_its_deletion_never_changes_the_source() {
    let (doc, id) = paper();
    let crop = pieces::cut(&doc, id, &arrange::polygon(true, &[pos2(20., 20.), pos2(0., 0.)]), false).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let key = files::register(tmp.path(), &crop.piece).unwrap();
    let sticker = files::open(tmp.path(), key).unwrap();
    assert_eq!(sticker.layers[0].surface().unwrap().pixel(0, 0)[3], 0.);
    files::remove(tmp.path(), key).unwrap();
    let pasted = pieces::apply(doc.clone(), id, &sticker, place(30., 10.), pieces::Stack::Ink).unwrap();
    assert_eq!(pasted.layer(id).unwrap().surface().unwrap().pixel(29, 12), [1., 0., 0., 1.]);
    assert_eq!(doc.layer(id).unwrap().surface().unwrap().pixel(29, 12)[3], 0.);
}

#[test]
fn fish_keeps_tail_and_eye_and_only_uses_the_ink_layer() {
    let mut d = Document::with_background("private", Size::new(640, 384), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let mut layer = Layer::raster("ink", d.pixel_format());
    let id = layer.id;
    layer.surface_mut().unwrap().write_pixel(340, 144, &[0., 0., 1., 1.]);
    d.layers.push(layer);
    let actor = play::decorated(&d, id).unwrap();
    let surface = actor.layers[0].surface().unwrap();
    assert_eq!(surface.pixel(340, 144), [0., 0., 1., 1.]);
    assert_eq!(surface.pixel(2, 2)[3], 0.);
    assert_eq!(surface.pixel(30, 190)[3], 1.);
    assert!(surface.pixel(496, 152)[0] < 0.2);
    assert!(surface.pixel(420, 180)[1] < 0.7);
    assert_eq!(d.layers[0].surface().unwrap().pixel(2, 2), [1.; 4]);
}

#[test]
fn revoked_reference_is_dropped_without_changing_pixels_replay_or_export() {
    use crate::tokapen::export::{Kind, image};
    let dir = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.album.root = dir.path().to_owned();
    let (doc, _) = paper();
    app.session.add_document(doc, None);
    let snapshot = |app: &PhotocraftApp| {
        let st = app.session.active().unwrap();
        (st.revision, photocraft_compose::thumbnail(&st.doc, 96), image::encode(image::render(&st.doc).unwrap(), Kind::Png).unwrap())
    };
    let before = snapshot(&app);
    let reference = pieces::raster(20, 20, &[0, 255, 0, 255].repeat(400)).unwrap();
    let key = files::register(dir.path(), &reference).unwrap();
    let ctx = Context::default();
    state.replay.record(&app);
    state.store = crate::tokapen::store::Store::at(dir.path().join("art"));
    state.collage.page = Page::Pick(Picker::new(&mut state, Purpose::Reference).unwrap());
    // Narrow layouts show the reference alone and keep the real canvas untouched.
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(500., 800.));
    let mut frame = |state: &mut State, events| {
        ctx.run_ui(egui::RawInput { screen_rect: Some(bounds), events, ..Default::default() }, |ui| {
            assert!(!state.show_collage(&mut app, ui).unwrap());
        })
        .textures_delta
        .clear();
    };
    let l = Layout::new(bounds, state.studio.settings.left);
    let pos = l.pane.min + l.pane.size() / vec2(6., 4.);
    frame(&mut state, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(&mut state, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
    }
    frame(&mut state, vec![]);
    assert!(matches!(state.collage.page, Page::Guide(_)));
    files::remove(dir.path(), key).unwrap();
    frame(&mut state, vec![]);
    assert!(matches!(state.collage.page, Page::Menu));
    state.replay.record(&app);
    assert!(state.replay.start(&ctx).is_err());
    assert!(before == snapshot(&app));
    assert!(!app.session.active().unwrap().history.can_undo());
}

#[test]
fn enlarged_edge_move_roundtrips_without_a_selection_or_extra_undo() {
    let (mut doc, id) = paper();
    doc.layer_mut(id).unwrap().surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 0.5]);
    let mut session = photocraft_engine::Session::new();
    session.add_document(doc, None);
    let doc = &session.active().unwrap().doc;
    let original = photocraft_compose::thumbnail(doc, 96);
    let cut = pieces::cut(doc, id, &[pos2(0., 0.), pos2(5., 0.), pos2(5., 5.), pos2(0., 5.)], false).unwrap();
    let new = pieces::apply(cut.hole, id, &cut.piece, pieces::Pose { scale: 4., ..place(10., 10.) }, pieces::Stack::Ink).unwrap();
    assert!(new.layer(id).unwrap().surface().unwrap().pixel(2, 2)[3] > 0.);
    assert_eq!(new.layer(id).unwrap().surface().unwrap().pixel(50, 20), [0., 0., 1., 1.]);
    session
        .edit("move", move |doc, _| {
            *doc = new;
            Ok(())
        })
        .unwrap();
    let bytes = photocraft_format::save_to_bytes(&session.active().unwrap().doc, &Default::default()).unwrap();
    assert!(session.undo());
    assert_eq!(photocraft_compose::thumbnail(&session.active().unwrap().doc, 96), original);
    assert!(!session.undo());
    let reopened = photocraft_format::load_from_bytes(&bytes).unwrap();
    assert!(reopened.selection.is_none());
}

#[test]
fn autosave_keeps_a_pending_placement_but_a_different_saved_copy_drops_it() {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    let (doc, _) = paper();
    app.session.add_document(doc, None);
    let ctx = Context::default();
    let piece = pieces::raster(12, 8, &[0, 255, 0, 255].repeat(96)).unwrap();
    state.collage.page = Page::Place(Box::new(arrange::Placement::new(&ctx, piece, false)));
    let mut frame = |path: Option<&str>| {
        app.session.active_mut().unwrap().path = path.map(str::to_owned);
        let mut closed = false;
        ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 600.))), ..Default::default() }, |ui| {
            closed |= state.show_collage(&mut app, ui).unwrap();
        })
        .textures_delta
        .clear();
        closed
    };
    assert!(!frame(None));
    assert!(!frame(Some("one/art.pcraft")));
    assert!(frame(Some("two/art.pcraft")));
    assert!(matches!(state.collage.page, Page::Menu));
    assert!(!app.session.active().unwrap().history.can_undo());
}

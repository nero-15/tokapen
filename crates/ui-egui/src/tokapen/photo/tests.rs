use super::*;

fn wait_preview(state: &mut State, app: &mut PhotocraftApp, ctx: &egui::Context) {
    let start = std::time::Instant::now();
    loop {
        state.update_photo(app, ctx);
        if state.photo_job.as_ref().unwrap().is_preview() {
            break;
        }
        assert!(start.elapsed().as_secs() < 15);
        thread::yield_now();
    }
}

#[test]
fn outlines_leave_white_margins_and_a_clear_ink_layer_without_touching_the_source() {
    let mut src = Document::with_background("source", Size::new(24, 24), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    for y in 3..21 {
        src.layers[0].surface_mut().unwrap().write_pixel(12, y, &[0.89, 0.89, 0.89, 1.]);
    }
    let doc = make_copy(&src, Size::new(36, 24), Mode::Coloring).unwrap();
    assert_eq!(doc.name, "ぬりえ");
    let bg = doc.layers[0].surface().unwrap();
    assert_eq!(bg.pixel(18, 12), [0., 0., 0., 1.]);
    assert_eq!(bg.pixel(4, 12), [1.; 4]);
    assert_eq!(doc.layers[1].surface().unwrap().pixel(18, 12)[3], 0.);
    assert!(src.layers[0].surface().unwrap().pixel(12, 12)[0] > 0.85);
}

#[test]
fn preview_escape_returns_to_adult_without_saving_or_switching_documents() {
    let root = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(root.path().join("art"));
    app.run("file.new", serde_json::json!({"width":16,"height":16,"background":"white"})).unwrap();
    app.child_canvas = false;
    state.scene = Scene::Adult { last_input: 0. };
    let st = app.session.active().unwrap();
    let id = st.doc.id;
    let running = state.photo_worker.clone();
    state.start_photo(&app, &app.ctx().clone());
    assert!(state.photo_job.is_none() && state.adult_menu.status.is_some());
    drop(running);
    state.photo_job = Job::spawn(state.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Photo, Size::new(64, 48)).ok();
    let ctx = app.ctx().clone();
    wait_preview(&mut state, &mut app, &ctx);
    state.switch_photo(Mode::Coloring, &ctx);
    wait_preview(&mut state, &mut app, &ctx);
    assert_eq!(state.photo_job.as_ref().unwrap().mode, Mode::Coloring);
    app.tokapen = Some(state);
    let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for events in [vec![], vec![], vec![escape]] {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 560.))), events, ..Default::default() };
        ctx.run_ui(input, |ui| crate::tokapen::adult_controls(&mut app, ui)).textures_delta.clear();
    }
    assert!(app.tokapen.as_ref().unwrap().photo_job.is_none());
    assert!(!app.child_canvas);
    assert_eq!(app.session.active().unwrap().doc.id, id);
    assert_eq!(app.session.documents().len(), 1);
    assert!(!root.path().join("art").exists());
}

#[test]
fn child_copy_fits_visible_pixels_and_keeps_ink_separate() {
    let mut src = Document::with_background("source", Size::new(2, 2), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    src.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
    let doc = copy(&src, Size::new(8, 4)).unwrap();
    assert_ne!(src.id, doc.id);
    let bg = doc.layers[0].surface().unwrap();
    assert_eq!(bg.pixel(1, 0), [1.; 4]);
    assert_eq!(bg.pixel(2, 0), [1., 0., 0., 1.]);
    assert_eq!(doc.layers[1].surface().unwrap().pixel(2, 0)[3], 0.);
    assert_eq!(src.layers.len(), 1);
}

#[test]
fn handoff_preserves_adult_edits_and_allows_reopening_the_previous_paper() {
    let root = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(root.path().to_owned());
    app.run("file.new", serde_json::json!({"width":32,"height":32,"background":"white"})).unwrap();
    app.run("layer.new.layer", serde_json::json!({"name":"おえかき"})).unwrap();
    state.resume(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let previous = state.store.entries[0].dir.clone();
    app.child_canvas = false;
    state.scene = Scene::Adult { last_input: 0. };
    app.run("file.new", serde_json::json!({"width":16,"height":16,"background":"white"})).unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let st = app.session.active().unwrap();
    let source = st.doc.clone();
    state.photo_job = Job::spawn(state.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Photo, Size::new(64, 48)).ok();
    let ctx = app.ctx().clone();
    wait_preview(&mut state, &mut app, &ctx);
    assert!(!app.child_canvas);
    state.confirm_photo(&mut app, &ctx);
    assert!(app.child_canvas);
    assert!(app.session.active().unwrap().path.is_some());
    state.store.open(&mut app, &previous).unwrap();
    assert!(app.session.documents().iter().any(|tab| tab.doc.id == source.id && tab.is_dirty()));
}

#[test]
fn copying_the_current_child_paper_releases_only_a_clean_gallery_source() {
    for (dirty, external) in [(false, false), (true, false), (false, true)] {
        let root = tempfile::tempdir().unwrap();
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.store = crate::tokapen::store::Store::at(root.path().join("art"));
        app.run("file.new", serde_json::json!({"width":32,"height":32,"background":"white"})).unwrap();
        app.run("layer.new.layer", serde_json::json!({"name":"おえかき"})).unwrap();
        state.resume(&mut app).unwrap();
        state.store.flush(&mut app).unwrap();
        state.store.refresh().unwrap();
        let previous = state.store.entries[0].dir.clone();
        app.child_canvas = false;
        state.scene = Scene::Adult { last_input: 0. };
        if dirty {
            app.run("layer.new.layer", serde_json::json!({})).unwrap();
        }
        if external {
            app.session.saved_to(root.path().join("adult.pcraft").to_str().unwrap().to_owned());
        }
        let st = app.session.active().unwrap();
        let source = st.doc.clone();
        state.photo_job = Job::spawn(state.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Photo, Size::new(64, 48)).ok();
        let ctx = app.ctx().clone();
        wait_preview(&mut state, &mut app, &ctx);
        assert!(!app.child_canvas);
        state.confirm_photo(&mut app, &ctx);
        assert!(app.child_canvas);
        assert_ne!(app.session.active().unwrap().doc.id, source.id);
        assert_eq!(app.session.documents().iter().any(|tab| tab.doc.id == source.id), dirty || external);
        if !dirty {
            state.store.open(&mut app, &previous).unwrap();
            assert_eq!(app.session.active().unwrap().doc.size.width, 32);
        }
    }
}

#[test]
fn local_png_edit_is_flattened_into_a_new_drawing_without_overwriting_the_original() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fixture.png");
    let mut source = Document::with_background("test", Size::new(8, 4), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    source.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
    let bytes = photocraft_io::export(&source, "p.png", &Default::default()).unwrap().bytes;
    std::fs::write(&path, &bytes).unwrap();
    let services = crate::Services {
        import: Some(Box::new(|name, bytes, opts| {
            photocraft_io::import_with_options(name, bytes, opts).map(|result| (result.document, result.warnings)).map_err(|error| error.to_string())
        })),
        ..Default::default()
    };
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), services);
    app.open_file(path.to_str().unwrap(), &bytes).unwrap();
    let ctx = app.ctx().clone();
    crate::menus::invoke(&mut app, &ctx, "image.imageRotation.90cw", serde_json::json!({})).unwrap();
    let doc = copy(&app.session.active().unwrap().doc, Size::new(16, 8)).unwrap();
    assert_eq!(doc.layers[0].surface().unwrap().pixel(9, 0), [1., 0., 0., 1.]);
    assert_eq!(doc.layers[0].surface().unwrap().pixel(10, 0), [1.; 4]);
    app.session.add_document(doc, None);
    app.run("paint.stroke", serde_json::json!({"points":[[8,1,1],[8,6,1]],"size":2,"color":"#0000ff"})).unwrap();
    let mut store = crate::tokapen::store::Store::at(root.path().join("art"));
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = store.entries[0].dir.clone();
    drop(app);
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    store.open(&mut app, &dir).unwrap();
    let reopened = &app.session.active().unwrap().doc;
    assert_eq!(reopened.layers[0].surface().unwrap().pixel(9, 0), [1., 0., 0., 1.]);
    assert!(reopened.layers[1].surface().unwrap().pixel(8, 3)[3] > 0.);
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}

#[test]
fn transparent_landscape_and_portrait_keep_the_same_frame_in_both_modes() {
    for (w, h, point, margin) in [(32, 8, (16, 12), (16, 4)), (8, 24, (16, 12), (4, 12))] {
        let mut src = Document::new("transparent", Size::new(w, h), ColorMode::Rgb, SampleType::U8);
        let mut layer = Layer::raster("ink", src.pixel_format());
        let surface = layer.surface_mut().unwrap();
        for y in 0..h as i32 {
            surface.write_pixel((w / 2) as i32, y, &[0., 0., 0., 0.5]);
        }
        src.layers.push(layer);
        for mode in [Mode::Photo, Mode::Coloring] {
            let doc = make_copy(&src, Size::new(32, 24), mode).unwrap();
            let bg = doc.layers[0].surface().unwrap();
            assert_eq!(bg.pixel(margin.0, margin.1), [1.; 4]);
            let center = bg.pixel(point.0, point.1);
            assert_eq!(center[3], 1.);
            if mode == Mode::Coloring {
                assert_eq!(center[0], 0.);
            } else {
                assert!((center[0] - 0.5).abs() < 0.01);
            }
            assert_eq!(doc.layers[1].surface().unwrap().pixel(point.0, point.1)[3], 0.);
        }
    }
}

#[test]
fn edits_after_preview_prevent_stale_handoff() {
    let root = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(root.path().join("art"));
    app.run("file.new", serde_json::json!({"width":16,"height":16,"background":"white"})).unwrap();
    app.child_canvas = false;
    state.scene = Scene::Adult { last_input: 0. };
    let st = app.session.active().unwrap();
    state.photo_job = Job::spawn(state.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Coloring, Size::new(64, 48)).ok();
    let ctx = app.ctx().clone();
    wait_preview(&mut state, &mut app, &ctx);
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    state.confirm_photo(&mut app, &ctx);
    assert!(!app.child_canvas);
    assert_eq!(app.session.documents().len(), 1);
    assert!(state.adult_menu.status.is_some());
    assert!(!root.path().join("art").exists());
}

#[test]
fn a_disabled_photo_action_tells_the_adult_what_to_do() {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    assert!(disabled_reason(&app).unwrap().contains("写真を開く"));
    app.run("file.new", serde_json::json!({"width":16,"height":16})).unwrap();
    assert!(disabled_reason(&app).is_none());
    let ctx = app.ctx().clone();
    crate::menus::invoke(&mut app, &ctx, "image.imageSize", serde_json::json!({})).unwrap();
    assert!(disabled_reason(&app).unwrap().contains("閉じて"));
}

#[test]
fn handoff_waits_for_the_current_documents_last_placement_and_transform() {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    let ctx = app.ctx().clone();
    for _ in 0..2 {
        app.run("file.new", serde_json::json!({"width":32,"height":32})).unwrap();
    }
    let id = app.session.active().unwrap().doc.id;
    let image = Document::with_background("test", Size::new(6, 4), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let bytes = photocraft_io::export(&image, "p.png", &Default::default()).unwrap().bytes;
    for _ in 0..2 {
        app.drop_places.push_back((id, crate::file_open::DropPlace::Bytes("p.png".into(), bytes.clone())));
    }
    assert!(!ready(&app));
    app.session.set_active(0);
    assert!(ready(&app));
    app.session.set_active(1);
    app.place_next_dropped(&ctx);
    assert!(app.ui.transform.is_some());
    crate::transform_tool::commit(&mut app);
    assert!(app.ui.transform.is_none());
    assert!(!ready(&app), "one more file queued");
    app.place_next_dropped(&ctx);
    assert!(app.drop_places.is_empty());
    assert!(app.ui.transform.is_some());
    assert!(disabled_reason(&app).unwrap().contains("確定"));
    app.session.set_active(0);
    assert!(ready(&app));
    app.session.set_active(1);
    crate::transform_tool::cancel(&mut app);
    assert!(ready(&app));
    app.drop_places.push_back((id, crate::file_open::DropPlace::Bytes("p.png".into(), bytes)));
    app.place_next_dropped(&ctx);
    assert!(!ready(&app));
    crate::transform_tool::commit(&mut app);
    assert!(ready(&app));
    assert!(crate::jobs_ui::track_place(&mut app, "p.png", &serde_json::json!({"pending":true,"job":42})));
    assert!(!ready(&app));
    app.session.set_active(0);
    assert!(ready(&app));
}

#[test]
fn queued_pdf_page_invalidates_preview_before_registration_or_handoff() {
    let root = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(root.path().join("art"));
    state.album.root = root.path().join("album");
    app.run("file.new", serde_json::json!({"width":16,"height":16})).unwrap();
    app.child_canvas = false;
    state.scene = Scene::Adult { last_input: 0. };
    let ctx = app.ctx().clone();
    for register in [true, false] {
        let st = app.session.active().unwrap();
        let id = st.doc.id;
        state.photo_job = Job::spawn(state.photo_worker.clone(), st.doc.clone(), st.revision, Mode::Photo, Size::new(64, 48)).ok();
        wait_preview(&mut state, &mut app, &ctx);
        let source = Box::new(crate::file_open::DropPlace::Bytes("test.pdf".into(), vec![]));
        app.drop_places.push_back((id, crate::file_open::DropPlace::Pages { source, pages: vec![2] }));
        if register {
            state.register_photo(&app, &ctx);
        } else {
            state.confirm_photo(&mut app, &ctx);
        }
        assert!(!app.child_canvas && state.photo_job.is_none());
        assert_eq!(app.session.active().unwrap().doc.id, id);
        assert!(!state.album.root.exists() && !root.path().join("art").exists());
        app.drop_places.clear();
    }
}

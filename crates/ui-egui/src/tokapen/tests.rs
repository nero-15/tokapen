use super::*;
use egui::{Event, Key, Modifiers, PointerButton, pos2};
use serde_json::json;

fn start() -> (Box<PhotocraftApp>, tempfile::TempDir) {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    let temp = tempfile::tempdir().unwrap();
    app.enable_tokapen();
    app.tokapen.as_mut().unwrap().store = store::Store::at(temp.path().join("art"));
    (app, temp)
}

#[test]
fn child_input_keeps_primary_strokes_but_blocks_desktop_events() {
    let (mut app, _dir) = start();
    app.tokapen.as_mut().unwrap().scene = Scene::Drawing;
    let mut input = egui::RawInput::default();
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        input.events.push(Event::PointerButton { pos: pos2(40., 40.), button, pressed: true, modifiers: Modifiers::ALT });
    }
    input.events.push(Event::Zoom(1.5));
    for key in [Key::Z, Key::O] {
        input.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL });
    }
    assert!(filter(&mut app, &mut input));
    assert!(matches!(input.events.as_slice(),[Event::PointerButton{button:PointerButton::Primary,modifiers,..}] if modifiers.is_none()));
    assert_eq!(app.tokapen.as_ref().unwrap().keys, [input::Edit::Undo]);
}

#[test]
fn adult_files_are_never_the_next_child_drawing() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    let id = app.session.active().unwrap().doc.id;
    app.run("file.new", json!({"width":12,"height":18})).unwrap();
    let ctx = app.ctx().clone();
    state.back_to_child(&mut app, &ctx);
    assert_eq!(app.session.active().unwrap().doc.id, id);
    assert!(!state.store.has_art());
}

#[test]
fn new_paper_protects_the_background_and_clear_is_undoable() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    let st = app.session.active().unwrap();
    assert_eq!((st.doc.size.width, st.doc.size.height), (3508, 2480));
    assert_eq!(st.doc.resolution_dpi, 300.);
    assert!(!st.is_dirty() && !st.history.can_undo());
    assert!(!st.doc.is_background(st.active_layer.unwrap()));
    app.run("paint.stroke", json!({"points":[[30,30,1],[100,100,1]],"size":20})).unwrap();
    let pixels = |app: &PhotocraftApp| photocraft_io::pcraft_full_composite(&app.session.active().unwrap().doc).unwrap().pixels;
    let marked = pixels(&app);
    app.run("edit.clear", json!({})).unwrap();
    let cleared = pixels(&app);
    assert_ne!(cleared, marked);
    history(&mut app, false);
    assert_eq!(pixels(&app), marked);
    history(&mut app, true);
    assert_eq!(pixels(&app), cleared);
}

#[test]
fn first_frame_shows_home_without_creating_a_document() {
    let (mut app, _dir) = start();
    let ctx = app.ctx().clone();
    ctx.run_ui(Default::default(), |ui| {
        assert!(render(&mut app, ui));
    })
    .textures_delta
    .clear();
    assert!(matches!(app.tokapen.as_ref().unwrap().scene, Scene::Home));
    assert!(app.session.active().is_none());
}

#[test]
fn primary_drag_paints_after_choosing_new_paper() {
    let (mut app, _dir) = start();
    let ctx = app.ctx().clone();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    app.tokapen = Some(state);
    let mut time = 0.;
    let mut frame = |events: Vec<egui::Event>| {
        time += 0.03;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), egui::vec2(1366., 768.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            assert!(render(&mut app, ui));
        })
        .textures_delta
        .clear();
    };
    let press = |x, pressed| Event::PointerButton { pos: pos2(x, 400.), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(vec![]);
    frame(vec![Event::PointerMoved(pos2(460., 400.))]);
    frame(vec![press(460., true)]);
    frame(vec![Event::PointerMoved(pos2(540., 400.))]);
    frame(vec![press(540., false)]);
    frame(vec![]);
    assert!(app.tokapen.as_ref().unwrap().error.is_none());
    assert!(app.session.active().unwrap().history.can_undo());
}

#[test]
fn fifty_separate_marks_can_be_undone_and_redone() {
    let (mut app, _dir) = start();
    app.run("file.new", json!({"width":320,"height":80,"background":"white"})).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    app.session.active_mut().unwrap().history.clear();
    let mut state = app.tokapen.take().unwrap();
    state.resume(&mut app).unwrap();
    let pixels = |app: &PhotocraftApp| photocraft_io::pcraft_full_composite(&app.session.active().unwrap().doc).unwrap().pixels;
    let before = pixels(&app);
    for i in 0..50 {
        let x = 5 + 6 * i;
        app.run("paint.stroke", json!({"points":[[x,12,1],[x,58,1]],"size":3,"color":"#173345"})).unwrap();
    }
    let marked = pixels(&app);
    assert_ne!(before, marked);
    for _ in 0..50 {
        history(&mut app, false);
    }
    assert_eq!(pixels(&app), before);
    for _ in 0..50 {
        history(&mut app, true);
    }
    assert_eq!(pixels(&app), marked);
}

#[test]
fn first_event_after_idle_deadline_returns_to_child() {
    let (mut app, _dir) = start();
    app.child_canvas = false;
    let state = app.tokapen.as_mut().unwrap();
    state.scene = Scene::Adult { last_input: 1. };
    let ctx = app.ctx().clone();
    let input = egui::RawInput { time: Some(301.), events: vec![Event::PointerMoved(pos2(40., 40.))], ..Default::default() };
    ctx.run_ui(input, |_| {
        logic(&mut app, &ctx);
    })
    .textures_delta
    .clear();
    assert!(app.child_canvas);
    assert!(matches!(app.tokapen.as_ref().unwrap().scene, Scene::Gallery));
}

#[test]
fn close_cannot_publish_a_late_adult_tab_as_child_art() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    app.run("file.new", json!({"width":12,"height":18})).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    assert_eq!(state.close_requested(&mut app), craft::ui::shell::embed::CloseDecision::Hold);
    state.store.refresh().unwrap();
    assert!(!state.store.has_art());
    assert!(app.session.documents()[1].is_dirty());
    assert_eq!(state.paper.unwrap().doc, app.session.active().unwrap().doc.id);
}

#[test]
fn history_shortcuts_in_one_frame_keep_order_and_repetitions() {
    let (mut app, _dir) = start();
    app.tokapen.as_mut().unwrap().scene = Scene::Drawing;
    let mut raw = egui::RawInput::default();
    for key in [Key::Z, Key::Z, Key::Y] {
        raw.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL });
    }
    assert!(filter(&mut app, &mut raw));
    assert_eq!(app.tokapen.as_ref().unwrap().keys, [input::Edit::Undo, input::Edit::Undo, input::Edit::Redo]);
}

#[test]
fn child_resume_restores_paint_layer_and_deselects_adult_selection() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    let st = app.session.active().unwrap();
    let layer = st.active_layer;
    let bg = st.doc.background().unwrap().id;
    app.run("layer.select", json!({"layer": bg.0})).unwrap();
    app.run("select.all", json!({})).unwrap();
    state.scene = Scene::Gallery;
    state.resume(&mut app).unwrap();
    let st = app.session.active().unwrap();
    assert_eq!(st.active_layer, layer);
    assert!(st.doc.selection.is_none());
}

#[test]
fn child_does_not_unlock_a_protected_paint_layer() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    let id = app.session.active().unwrap().active_layer.unwrap();
    app.run("layer.lockLayers", json!({"pixels": true})).unwrap();
    state.scene = Scene::Gallery;
    assert!(state.resume(&mut app).is_err());
    assert!(matches!(state.scene, Scene::Gallery));
    assert!(app.session.active().unwrap().doc.effective_locks(id).pixels);
}

#[test]
fn mirrored_and_radial_dabs_share_one_undo_and_do_not_change_the_adult_guide() {
    for (pen, copies) in
        [(model::Pen::Mirror, 2), (model::Pen::Firework, 6), (model::Pen::Ink, 1), (model::Pen::Neon, 1), (model::Pen::Pearl, 1), (model::Pen::Stardust, 1)]
    {
        let (mut app, _dir) = start();
        let mut state = app.tokapen.take().unwrap();
        app.run("file.new", json!({"width":400,"height":400,"background":"white"})).unwrap();
        app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
        app.session.active_mut().unwrap().history.clear();
        state.kit.select(pen);
        state.resume(&mut app).unwrap();
        app.tokapen = Some(state);
        let ctx = app.ctx().clone();
        // Paper centre is (661,410), scale 700/400 at one device pixel per point.
        let pos = pos2(836., 410.);
        let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for events in [vec![], vec![Event::PointerMoved(pos)], vec![press(true)], vec![press(false)], vec![]] {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), egui::vec2(1366., 768.))), events, ..Default::default() };
            ctx.run_ui(input, |ui| {
                assert!(render(&mut app, ui));
            })
            .textures_delta
            .clear();
        }
        let st = app.session.active().unwrap();
        assert!(st.symmetry.is_none());
        let ink = st.doc.layers.last().unwrap().surface().unwrap();
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::TAU / 6.;
            let alpha = ink.pixel((200. + 100. * a.cos()) as i32, (200. + 100. * a.sin()) as i32)[3];
            assert_eq!(alpha > 0., i % (6 / copies) == 0, "{pen:?} at {i}");
        }
        let expected = photocraft_io::pcraft_full_composite(&st.doc).unwrap().pixels;
        let bytes = photocraft_io::export(&st.doc, "test.pcraft", &Default::default()).unwrap().bytes;
        let restored = photocraft_format::load_from_bytes(&bytes).unwrap();
        assert_eq!(photocraft_io::pcraft_full_composite(&restored).unwrap().pixels, expected);
        history(&mut app, false);
        let st = app.session.active().unwrap();
        assert!(!st.history.can_undo());
        assert_eq!(st.doc.layers.last().unwrap().surface().unwrap().pixel(300, 200)[3], 0.);
    }
}

#[test]
fn dismissing_a_message_does_not_paint_or_fill_the_paper() {
    for pen in [model::Pen::Ink, model::Pen::Bucket, model::Pen::Confetti] {
        let (mut app, _dir) = start();
        let mut state = app.tokapen.take().unwrap();
        state.new_paper(&mut app).unwrap();
        state.kit.select(pen);
        state.kit.apply(&mut app).unwrap();
        state.error = Some("すこし かいてから おしてね".into());
        app.tokapen = Some(state);
        let before = app.session.active().unwrap().revision;
        let ctx = app.ctx().clone();
        let pos = pos2(683., 116.);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for event in [Event::PointerMoved(pos), button(true), button(false)] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), egui::vec2(1366., 768.))),
                events: vec![event],
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                assert!(render(&mut app, ui));
            })
            .textures_delta
            .clear();
            assert!(app.tokapen.as_ref().unwrap().fill.is_none());
        }
        assert!(app.tokapen.as_ref().unwrap().error.is_none());
        assert_eq!(app.session.active().unwrap().revision, before);
    }
}

#[test]
fn home_cannot_discard_unsaved_work_when_the_profile_is_unavailable() {
    let (mut app, _dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    app.run("paint.stroke", json!({"points":[[8,8,1],[24,24,1]],"size":6})).unwrap();
    let id = app.session.active().unwrap().doc.id;
    state.store = store::Store::at(Default::default());
    assert!(state.go_home(&mut app).is_err());
    assert!(matches!(state.scene, Scene::Drawing));
    let st = app.session.active().unwrap();
    assert!(st.history.can_undo() && st.is_dirty());
    assert_eq!(id, st.doc.id);
}

#[test]
fn close_with_multiple_adult_edits_keeps_them_private_even_after_failed_child_save() {
    use craft::ui::shell::embed::CloseDecision;
    let (mut app, dir) = start();
    let mut state = app.tokapen.take().unwrap();
    state.new_paper(&mut app).unwrap();
    app.run("paint.stroke", json!({"points":[[40,40,1],[60,40,1]],"size":16})).unwrap();
    let child = app.session.active().unwrap().doc.id;
    for name in ["synthetic-a", "synthetic-b"] {
        app.run("file.new", json!({"name":name,"width":32,"height":24})).unwrap();
        app.run("layer.new.layer", json!({})).unwrap();
    }
    let root = dir.path().join("art");
    std::fs::write(&root, b"blocked").unwrap();
    assert_eq!(state.close_requested(&mut app), CloseDecision::Hold);
    assert_eq!(app.session.active().unwrap().doc.id, child);
    assert!(app.session.documents().iter().all(|s| s.is_dirty()));
    assert!(state.studio.unsaved, "adult handoff was lost on child save failure");
    assert!(!state.error.as_ref().unwrap().contains("synthetic-"));
    assert_eq!(state.pending_adult(&app), Some(1));
    // Help remains reachable while the disk is still unavailable.
    assert!(state.go_gallery(&mut app).is_err());
    assert!(matches!(state.scene, Scene::Gallery));
    assert!(state.new_paper(&mut app).is_err());
    assert_eq!(app.session.active().unwrap().doc.id, child);
    assert!(app.session.documents().iter().all(|s| s.is_dirty()));
    std::fs::remove_file(&root).unwrap();
    assert_eq!(state.close_requested(&mut app), CloseDecision::Hold);
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 1);
    assert!(!app.session.documents()[0].is_dirty());
    assert!(app.session.documents()[1..].iter().all(|st| st.is_dirty() && st.path.is_none()));
    let ctx = app.ctx().clone();
    state.back_to_child(&mut app, &ctx);
    assert_eq!(app.session.active().unwrap().doc.id, child);
    assert_eq!(state.close_requested(&mut app), CloseDecision::Hold);
    let mut restored = store::Store::at(root);
    restored.refresh().unwrap();
    assert_eq!(restored.entries.len(), 1);
    let saved = restored.snapshot(&restored.entries[0].dir).unwrap();
    assert!(saved.layers[1].surface().unwrap().pixel(50, 40)[3] > 0.9);
}

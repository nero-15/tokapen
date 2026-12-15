use super::*;
use egui::{Event, pos2};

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
    assert!(app.tokapen.as_ref().unwrap().keys.undo);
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
fn first_frame_shows_the_paper_and_primary_drag_paints() {
    let (mut app, _dir) = start();
    let ctx = app.ctx().clone();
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

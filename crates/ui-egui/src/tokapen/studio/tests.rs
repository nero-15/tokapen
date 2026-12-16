use super::*;
use crate::tokapen::store::Store;
use serde_json::json;
fn sheet() -> (Box<PhotocraftApp>, Box<State>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(dir.path().join("art"));
    app.run("file.new", json!({"width":160,"height":100,"background":"white"})).unwrap();
    app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
    state.resume(&mut app).unwrap();
    (app, state, dir)
}
#[test]
fn layers_preserve_outline_background_and_recent_colors() {
    let (mut app, mut state, _dir) = sheet();
    app.run("paint.stroke", json!({"points":[[14,14,1],[28,28,1]],"size":8})).unwrap();
    let line = app.session.active().unwrap().active_layer.unwrap();
    state.switch_layer(&mut app, true).unwrap();
    app.run("paint.stroke", json!({"points":[[17,17,1],[29,28,1]],"size":14,"color":"#ff0000"})).unwrap();
    state.clear_paper(&mut app).unwrap();
    let st = app.session.active().unwrap();
    assert_eq!(st.doc.layers.len(), 3);
    assert_eq!(st.doc.layers[2].id, line);
    assert!(st.doc.layers[2].surface().unwrap().pixel(20, 20)[3] > 0.);
    assert_eq!(st.doc.layers[0].surface().unwrap().pixel(20, 20), [1.; 4]);
    state.store.flush(&mut app).unwrap();
    for x in 0..12 {
        state.kit.mixed = Some([x, 2, 3]);
        state.remember_color(&app);
    }
    state.remember_color(&app);
    state.studio.recent.clear();
    state.load_colors(&app);
    assert_eq!(state.studio.recent.len(), 8);
    assert_eq!(state.studio.recent[0], [11, 2, 3]);
    state.switch_layer(&mut app, false).unwrap();
    assert_eq!(app.session.active().unwrap().active_layer, Some(line));
}
#[test]
fn corners_stay_in_view_at_two_scales() {
    let (_app, mut state, _dir) = sheet();
    for factor in [2., 4.] {
        for dims in [vec2(800., 480.), vec2(500., 400.)] {
            let pane = Rect::from_min_size(egui::pos2(5., 50.), dims);
            for uv in [vec2(0., 0.), vec2(1., 1.), vec2(1., 0.), vec2(0., 1.)] {
                state.studio.zoom = Some((factor, uv));
                let (r, c, z) = state.paper_transform(pane, 1., 160., 100.);
                assert!(pane.expand(0.1).contains(r.min + uv * r.size()));
                assert!((pane.center() - (r.min + vec2(c[0], c[1]) * z)).length() < 0.01);
            }
        }
    }
}

#[test]
fn stock_is_undoable_and_white_print_uses_a_private_copy() {
    let (mut app, _, _dir) = sheet();
    super::sheets::replace(&mut app, 1).unwrap();
    let mut copy = app.session.active().unwrap().doc.clone();
    crate::tokapen::print::white_stock(&mut copy);
    assert_eq!(copy.layers[1].surface().unwrap().pixel(50, 50), [1.; 4]);
    assert!(app.session.active().unwrap().doc.layers[1].surface().unwrap().pixel(50, 50)[0] < 0.2);
    assert!(app.session.undo());
    assert_eq!(app.session.active().unwrap().doc.layers.len(), 2);
}

#[test]
fn undo_color_layer_then_resume_keeps_a_writable_ink_layer() {
    let (mut app, mut state, _dir) = sheet();
    let old = app.session.active().unwrap().active_layer;
    state.switch_layer(&mut app, true).unwrap();
    state.step_history(&mut app, false).unwrap();
    state.go_home(&mut app).unwrap();
    state.resume(&mut app).unwrap();
    assert_eq!(app.session.active().unwrap().active_layer, old);
    state.step_history(&mut app, true).unwrap();
    assert!(state.color_layer(&app));
}
#[test]
fn opening_a_different_folder_with_repeated_ids_resets_recent_colors() {
    let (mut app, mut state, dir) = sheet();
    app.run("paint.stroke", json!({"points":[[14,14,1],[28,28,1]],"size":8})).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let original = state.store.entries[0].dir.clone();
    let other = dir.path().join("art/777-123");
    std::fs::create_dir(&other).unwrap();
    std::fs::copy(original.join("art.pcraft"), other.join("art.pcraft")).unwrap();
    state.studio.zoom = Some((2., vec2(0.3, 0.4)));
    state.remember_color(&app);
    state.open_sheet(&mut app, &other).unwrap();
    assert!(state.studio.recent.is_empty());
    assert!(state.studio.zoom.is_none());
    assert!(!other.join("colors.json").exists());
}

#[test]
fn printed_stocks_retain_the_same_pixels_in_saved_sheets_and_exports() {
    use crate::tokapen::export::{Kind, image};
    let (mut app, _, _dir) = sheet();
    for i in 1..=4 {
        super::sheets::replace(&mut app, i).unwrap();
        let doc = &app.session.active().unwrap().doc;
        let before = image::render(doc).unwrap();
        let bytes = photocraft_format::save_to_bytes(doc, &Default::default()).unwrap();
        let opened = photocraft_format::load_from_bytes(&bytes).unwrap();
        let after = image::render(&opened).unwrap();
        assert!(before.data == after.data);
        for kind in [Kind::Png, Kind::Pdf] {
            let encoded = image::encode(after.clone(), kind).unwrap();
            let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
            let name = if kind == Kind::Pdf { "paper.pdf" } else { "paper.png" };
            let page = photocraft_io::import_with_options(name, &encoded, &options).unwrap().document;
            let w = page.size.width;
            let x = (80.5 * w as f32 / 160.) as usize;
            let y = (page.size.height as f32 / 2. + 0.5 * w as f32 / 160.) as usize;
            let px = photocraft_compose::flatten(&page).px[y * w as usize + x];
            for c in 0..3 {
                assert!((px[c] * 255. - before.data[(50 * 160 + 80) * 3 + c] as f32).abs() < 8., "{i} {kind:?} {px:?}");
            }
        }
    }
}

mod zoom_and_layers;

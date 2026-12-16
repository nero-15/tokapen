//! Synthetic input only. No native windows or print jobs.
use super::*;
use crate::tokapen::{
    export::{Kind, image},
    model::Pen,
};
use egui::{Event, PointerButton, RawInput};
// Match PrintState's A4 fit using a synthetic printable rectangle. The
// command receives no device handle and is explicitly forbidden to send.
fn dry_print(doc: &photocraft_doc::Document) -> serde_json::Value {
    let args = json!({"printer":"test","paper":"a4","orientation":"landscape","copies":1,"printable":[20,10,780,540],"scaleToFit":true,"center":true,"dryRun":true,"send":false});
    let layout = photocraft_engine::print_cmds::layout(doc, &args, "file.print").unwrap();
    let (x, y, w, h) = layout.rect;
    assert!((w / h - doc.size.width as f64 / doc.size.height as f64).abs() < 0.0001);
    let mut session = photocraft_engine::Session::new();
    session.add_document(doc.clone(), None);
    let result = session.execute("file.print", args).unwrap();
    assert_eq!(result["sent"], false);
    assert_eq!(result["imageRect"], json!([x, y, w, h]));
    result["imageRect"].clone()
}
fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}
fn frame(state: &mut State, app: &mut PhotocraftApp, pane: Rect, ppp: f32, events: Vec<Event>) {
    let ctx = app.ctx().clone();
    let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, pane.size() + vec2(100., 100.))), events, ..Default::default() };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
    ctx.run_ui(raw, |ui| {
        assert!((ui.ctx().pixels_per_point() - ppp).abs() < 0.01);
        state.paint_pane(app, ui, pane, 1.);
    })
    .textures_delta
    .clear();
    assert!(state.error.is_none(), "{:?}", state.error);
}
fn at(app: &PhotocraftApp, x: i32, y: i32) -> [f32; 4] {
    let st = app.session.active().unwrap();
    st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap().rgba(x, y)
}
#[test]
fn zoomed_pen_eraser_and_fill_preview_share_the_same_corner_pixels() {
    check_zoomed_corners(false, 4);
}

#[test]
fn adult_rulers_do_not_shift_child_strokes_or_lose_their_settings() {
    // The very first pixel can fall inside an adult ruler strip.
    check_zoomed_corners(false, 0);
    check_zoomed_corners(true, 0);
}

fn check_zoomed_corners(adult_overlays: bool, inset: i32) {
    for (factor, ppp, dims) in [(2., 1., vec2(720., 440.)), (4., 2., vec2(430., 620.))] {
        let pane = Rect::from_min_size(egui::pos2(32., 44.), dims);
        for corner in [vec2(0., 0.), vec2(1., 0.), vec2(0., 1.), vec2(1., 1.)] {
            let (mut app, mut state, _dir) = sheet();
            if adult_overlays {
                app.ui.extras.rulers = true;
                app.ui.extras.grid = true;
                app.ui.extras.guides = true;
            }
            let adult_settings = app.ui.extras;
            state.studio.zoom = Some((factor, corner));
            let (r, _, _) = state.paper_transform(pane, 1., 160., 100.);
            let x = if corner.x == 0. { inset } else { 159 - inset };
            let y = if corner.y == 0. { inset } else { 99 - inset };
            let pos = r.min + vec2((x as f32 + 0.5) / 160., (y as f32 + 0.5) / 100.) * r.size();
            assert!(pane.contains(pos));
            for pen in [Pen::Ink, Pen::Eraser, Pen::Bucket] {
                if pen == Pen::Bucket {
                    app.run("paint.stroke", json!({"points":[[80,0,1],[80,100,1]],"size":10,"color":"#000000"})).unwrap();
                    state.switch_layer(&mut app, true).unwrap();
                }
                state.kit.select(pen);
                state.kit.set_width(0);
                state.kit.mixed = Some([255, 0, 0]);
                state.kit.apply(&mut app).unwrap();
                frame(&mut state, &mut app, pane, ppp, vec![]);
                frame(&mut state, &mut app, pane, ppp, vec![Event::PointerMoved(pos)]);
                frame(&mut state, &mut app, pane, ppp, vec![press(pos, true)]);
                if pen == Pen::Bucket {
                    assert!(state.fill.as_ref().unwrap().covers(x, y, pos));
                    assert_eq!(at(&app, x, y)[3], 0.);
                } else {
                    let q = pos + vec2(if corner.x == 0. { 6. } else { -6. }, 0.);
                    frame(&mut state, &mut app, pane, ppp, vec![Event::PointerMoved(q)]);
                    let displayed = crate::canvas::display_doc(&mut app, 0).0;
                    let paint = displayed.layers.last().unwrap().surface().unwrap().rgba(x, y);
                    assert_eq!(paint[3] > 0.5, pen == Pen::Ink, "preview {pen:?} {corner:?} rulers={adult_overlays}");
                }
                frame(&mut state, &mut app, pane, ppp, vec![press(pos, false)]);
                assert_eq!(at(&app, x, y)[3] > 0.5, pen != Pen::Eraser, "commit {pen:?} {corner:?}");
                assert_eq!(at(&app, 159 - x, y)[3], 0.);
                assert!(state.fill.is_none());
                assert_eq!(app.ui.extras, adult_settings);
            }
            state.step_history(&mut app, false).unwrap();
            assert_eq!(at(&app, x, y)[3], 0.);
        }
    }
}

#[test]
fn selected_color_survives_a_real_reopen_and_adult_layer_change() {
    let (mut app, mut state, _dir) = sheet();
    app.run("paint.stroke", json!({"points":[[25,10,1],[25,70,1]],"size":7,"color":"#000000"})).unwrap();
    state.switch_layer(&mut app, true).unwrap();
    app.run("paint.stroke", json!({"points":[[12,30,1],[146,30,1]],"size":12,"color":"#ff0000"})).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let dir = state.store.entries[0].dir.clone();
    app.session.close_and_release(0);
    state.open_sheet(&mut app, &dir).unwrap();
    assert!(state.color_layer(&app));
    let line = app.session.active().unwrap().doc.layers[2].id;
    app.run("layer.select", json!({"layer":line.0})).unwrap();
    // The adult can switch to a different layer and save unrelated pixels.
    app.run("paint.stroke", json!({"points":[[32,80,1],[36,80,1]],"size":3,"color":"#300014"})).unwrap();
    let ctx = app.ctx().clone();
    state.back_to_child(&mut app, &ctx);
    state.resume(&mut app).unwrap();
    assert!(state.color_layer(&app));
    state.studio.zoom = Some((4., vec2(0., 0.)));
    let doc = &app.session.active().unwrap().doc;
    dry_print(doc);
    let whole = image::render(doc).unwrap();
    assert_eq!((whole.width, whole.height), (160, 100));
    let encoded = image::encode(whole.clone(), Kind::Png).unwrap();
    let page = photocraft_io::import_with_options("sample.png", &encoded, &Default::default()).unwrap().document;
    assert_eq!(image::render(&page).unwrap().data, whole.data);
    let thumb = photocraft_compose::thumbnail(doc, 900);
    let px = |x: usize, y: usize| &thumb.pixels[(y * thumb.width as usize + x) * 4..][..3];
    assert_eq!(px(25, 30), [0, 0, 0]);
    assert_eq!(px(145, 30), [255, 0, 0]);
    let confirm = |app: &mut PhotocraftApp, state: &mut State, yes: bool| {
        state.scene = Scene::Erase;
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
        let pos = area.center() + vec2(if yes { 120. } else { -120. }, 44.);
        for event in [Event::PointerMoved(pos), press(pos, true), press(pos, false)] {
            let raw = RawInput { screen_rect: Some(area), events: vec![event], ..Default::default() };
            ctx.run_ui(raw, |ui| state.ui(app, ui).unwrap()).textures_delta.clear();
        }
        assert!(matches!(state.scene, Scene::Drawing));
    };
    confirm(&mut app, &mut state, false);
    assert_eq!(image::render(&app.session.active().unwrap().doc).unwrap().data, whole.data);
    confirm(&mut app, &mut state, true);
    assert_eq!(at(&app, 145, 30)[3], 0.);
    let doc = &app.session.active().unwrap().doc;
    assert_eq!(doc.layers[2].surface().unwrap().rgba(25, 30), [0., 0., 0., 1.]);
    assert_eq!(doc.layers[0].surface().unwrap().rgba(145, 30), [1.; 4]);
    state.step_history(&mut app, false).unwrap();
    assert_eq!(image::render(&app.session.active().unwrap().doc).unwrap().data, whole.data);
}

#[test]
fn ambiguous_or_protected_child_layers_are_never_retargeted() {
    let (mut app, mut state, _dir) = sheet();
    app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
    let original = app.session.active().unwrap().active_layer;
    state.paper = None;
    assert!(state.resume(&mut app).is_err());
    assert_eq!(app.session.active().unwrap().active_layer, original);
    let (mut app, mut state, _dir) = sheet();
    app.run("layer.lockLayers", json!({"pixels":true})).unwrap();
    assert!(state.switch_layer(&mut app, true).is_err());
    assert_eq!(app.session.active().unwrap().doc.layers.len(), 2);
}

#[test]
fn changing_only_the_child_role_round_trips_through_cached_native_exports() {
    let (mut app, mut state, _dir) = sheet();
    state.switch_layer(&mut app, true).unwrap();
    app.run("paint.stroke", json!({"points":[[12,30,1],[146,30,1]],"size":12,"color":"#ff0000"})).unwrap();
    state.store.flush(&mut app).unwrap();
    // layer.select advances revision for a selection change. The paint history and
    // rendered pixels must be unchanged, even while the metadata is dirty.
    let initial = app.session.active().unwrap();
    let history = initial.history.row_ids().collect::<Vec<_>>();
    let pixels = image::render(&initial.doc).unwrap().data;
    let options = photocraft_io::ExportOptions { pcraft_cache: Some(Default::default()), ..Default::default() };
    for color in [false, true, false] {
        state.switch_layer(&mut app, color).unwrap();
        let st = app.session.active().unwrap();
        assert_eq!(st.history.row_ids().collect::<Vec<_>>(), history);
        assert_eq!(image::render(&st.doc).unwrap().data, pixels);
        assert!(st.is_dirty());
        let cached = photocraft_io::export(&st.doc, "art.pcraft", &options).unwrap();
        let decoded = photocraft_format::load_from_bytes(&cached.bytes).unwrap();
        assert_eq!(decoded.metadata.text, st.doc.metadata.text);
        assert_eq!(decoded.metadata.text.iter().any(|(k, v)| k == "tokapen.drawing.target" && v == "color"), color);
        state.store.flush(&mut app).unwrap();
        let st = app.session.active().unwrap();
        assert!(!st.is_dirty());
        let saved = photocraft_format::load_from_bytes(&std::fs::read(st.path.as_ref().unwrap()).unwrap()).unwrap();
        assert_eq!(saved.metadata.text, decoded.metadata.text);
    }
}

#[test]
fn opening_a_legacy_sheet_never_inserts_or_relabels_layers() {
    let (mut app, mut state, _dir) = sheet();
    app.run("paint.stroke", json!({"points":[[25,10,1],[25,70,1]],"size":7})).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let dir = state.store.entries[0].dir.clone();
    app.session.close_and_release(0);
    state.open_sheet(&mut app, &dir).unwrap();
    let st = app.session.active().unwrap();
    assert_eq!(st.doc.layers.len(), 2);
    assert_eq!(st.doc.layers[1].name, "おえかき");
    assert!(!st.is_dirty());
}

#[test]
fn grass_fur_and_foam_keep_their_positions_in_preview_native_reopen_and_print() {
    use photocraft_color::PixelFormat;
    use photocraft_paint::{StrokePoint, render_stroke};
    use photocraft_raster::Surface;
    let pane = Rect::from_min_size(egui::pos2(32., 44.), vec2(656., 416.));
    for pen in [Pen::Grass, Pen::Fur, Pen::Foam] {
        let (mut app, mut state, _dir) = sheet();
        state.kit.select(pen);
        state.kit.set_width(0);
        state.kit.mixed = Some([16, 120, 178]);
        state.kit.pressure = false;
        state.kit.steady = false;
        state.kit.apply(&mut app).unwrap();
        app.session.active_mut().unwrap().history.clear();

        // The comparison pad uses the same adjusted brush at 34 percent.
        let sample = || {
            let mut brush = state.kit.adjusted(pen);
            brush.size *= 0.34;
            brush.color = [16. / 255., 120. / 255., 178. / 255., 1.];
            let mut surface = Surface::new(PixelFormat::RGBA8);
            let points = [StrokePoint::new(24., 50., 1.), StrokePoint::new(80., 40., 1.), StrokePoint::new(130., 61., 1.)];
            render_stroke(&mut surface, &brush, &points, None, false, 1.);
            surface.read_region(photocraft_doc::Rect::new(0, 0, 160, 100))
        };
        let first = sample();
        assert!(first.iter().any(|v| *v > 0.));
        assert!(first == sample(), "{pen:?} trial placement drifted");

        let (r, _, zoom) = state.paper_transform(pane, 1., 160., 100.);
        let [start, mid, end] = [vec2(32., 54.), vec2(80., 38.), vec2(124., 61.)].map(|v| r.min + v * zoom);
        for events in [vec![], vec![Event::PointerMoved(start)], vec![press(start, true)], vec![Event::PointerMoved(mid)], vec![Event::PointerMoved(end)]] {
            frame(&mut state, &mut app, pane, 1., events);
        }
        let preview = crate::canvas::display_doc(&mut app, 0).0;
        let print_preview = photocraft_compose::thumbnail(&preview, 900);
        assert!(print_preview.pixels.chunks_exact(4).any(|p| p[0] < 220));
        frame(&mut state, &mut app, pane, 1., vec![press(end, false)]);
        let marked = app.session.active().unwrap().doc.clone();
        let printed = photocraft_compose::thumbnail(&marked, 900);
        assert!(print_preview.pixels == printed.pixels, "{pen:?} changed on release");
        let placement = dry_print(&marked);
        let raster = image::render(&marked).unwrap();
        state.step_history(&mut app, false).unwrap();
        let st = app.session.active().unwrap();
        assert!(!st.history.can_undo());
        assert!(photocraft_compose::thumbnail(&st.doc, 900).pixels.iter().all(|v| *v == 255));
        state.step_history(&mut app, true).unwrap();
        state.store.flush(&mut app).unwrap();
        state.store.refresh().unwrap();
        let dir = state.store.entries[0].dir.clone();
        app.session.close_and_release(0);
        state.open_sheet(&mut app, &dir).unwrap();
        let reopened = &app.session.active().unwrap().doc;
        assert_eq!(dry_print(reopened), placement);
        assert!(photocraft_compose::thumbnail(reopened, 900).pixels == printed.pixels, "{pen:?} print preview drifted");
        assert!(image::render(reopened).unwrap().data == raster.data, "{pen:?} reopened pixels drifted");
    }
}

#[test]
fn reopened_adult_copy_with_the_same_document_id_is_not_child_art() {
    use craft::ui::shell::embed::CloseDecision;
    let (mut app, mut state, _dir) = sheet();
    state.store.flush(&mut app).unwrap();
    let original = app.session.active().unwrap();
    let path = original.path.clone().unwrap();
    let saved = std::fs::read(&path).unwrap();
    let copy = photocraft_format::load_from_bytes(&saved).unwrap();
    assert_eq!(copy.id, original.doc.id);
    app.session.close_and_release(0);
    app.session.add_document(copy, None);
    app.run("paint.stroke", json!({"points":[[22,14,1],[24,64,1]],"size":8})).unwrap();
    assert_eq!(state.pending_adult(&app), Some(0));
    assert!(state.switch_layer(&mut app, true).is_err());
    assert!(state.clear_paper(&mut app).is_err());
    assert!(state.step_history(&mut app, false).is_err());
    assert_eq!(state.close_requested(&mut app), CloseDecision::Hold);
    let ctx = app.ctx().clone();
    state.back_to_child(&mut app, &ctx);
    assert_eq!(state.pending_adult(&app), Some(0));
    let adult = &app.session.documents()[0];
    assert!(adult.is_dirty() && adult.path.is_none());
    assert_ne!(app.session.active_index(), Some(0));
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 1);
}

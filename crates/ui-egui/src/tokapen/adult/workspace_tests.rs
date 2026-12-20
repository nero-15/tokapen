use crate::{PhotocraftApp, Services, state::Tool};
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use serde_json::json;

type App = Harness<'static, Box<PhotocraftApp>>;

fn studio(width: f32, height: f32, count: usize) -> (App, tempfile::TempDir) {
    studio_with_files(width, height, count, Services::default())
}

fn studio_with_files(width: f32, height: f32, count: usize, services: Services) -> (App, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("art");
    let mut h = Harness::builder().allow_missing_glyphs().with_size(vec2(width, height)).build_eframe(move |cc| {
        PhotocraftApp::setup_context(&cc.egui_ctx, Default::default());
        let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), photocraft_engine::Session::new(), services);
        for _ in 0..count {
            app.run("file.new", json!({"width":128, "height":96})).unwrap();
            app.run("layer.new.layer", json!({})).unwrap();
        }
        app.enable_tokapen();
        app.child_canvas = false;
        app.tokapen.as_mut().unwrap().scene = crate::tokapen::Scene::Adult;
        app.tokapen.as_mut().unwrap().store = crate::tokapen::store::Store::at(path);
        app
    });
    h.run_steps(6);
    (h, root)
}

fn activate(h: &mut App, name: &str) {
    h.query_all_by_label(name).next().unwrap_or_else(|| panic!("missing {name}")).click_accesskit();
    h.run_steps(5);
}

#[test]
fn empty_studio_opens_directly_and_can_return_after_closing_the_catalog() {
    for (width, height) in [(960., 540.), (1366., 768.)] {
        let (mut h, _root) = studio(width, height, 0);
        assert!(h.query_all_by_label("右に90度回転").next().is_none());
        for name in ["子ども画面へ", "機能一覧", "新しく描く", "画像を開く", "フォルダから追加", "写真を選ぶ"] {
            let rect = h.query_all_by_label(name).next().unwrap_or_else(|| panic!("missing {name}")).rect();
            assert!(rect.right() <= width && rect.bottom() <= height, "{name}: {rect:?}");
        }
        activate(&mut h, "機能一覧");
        assert!(h.query_all_by_label("右に90度回転").next().is_some());
        activate(&mut h, "閉じる");
        activate(&mut h, "子ども画面へ");
        assert!(h.state().child_canvas);
        assert!(h.state().session.active().is_none());
    }
}

#[test]
fn edited_tabs_have_independent_panels_and_a_permanent_return() {
    for (width, height) in [(960., 540.), (1366., 768.)] {
        let (mut h, _root) = studio(width, height, 2);
        let id = h.state().session.active().unwrap().doc.id;
        let mut previous = 0.;
        for name in ["子ども画面へ", "機能一覧", "写真を選ぶ", "フォルダから追加", "道具", "パネル", "書き出し"] {
            let rect = h.query_all_by_label(name).next().unwrap_or_else(|| panic!("missing {name}")).rect();
            assert!(previous < rect.left() && rect.right() <= width && rect.bottom() <= height, "{name}: {rect:?}");
            previous = rect.right();
        }
        assert!(h.query_all_by_label("保存").any(|n| n.rect().right() <= width));
        activate(&mut h, "道具");
        assert!(!crate::panel_docking::is_shown(h.state(), "toolbar"));
        assert!(crate::panel_docking::is_front(h.state(), "layers"));
        activate(&mut h, "パネル");
        assert!(!crate::panel_docking::is_front(h.state(), "layers"));
        activate(&mut h, "道具");
        activate(&mut h, "パネル");
        for id in ["toolbar", "properties", "layers"] {
            assert!(crate::panel_docking::is_front(h.state(), id), "{id}");
        }
        activate(&mut h, "機能一覧");
        for pressed in [true, false] {
            h.event(Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
            h.run_steps(3);
        }
        assert!(h.query_all_by_label("右に90度回転").next().is_none());
        activate(&mut h, "子ども画面へ");
        assert!(h.state().child_canvas);
        assert!(h.state().session.documents().iter().any(|st| st.doc.id == id && st.is_dirty()));
    }
}

#[test]
fn returning_to_a_child_removes_the_studio_document_name_from_the_window() {
    let (mut h, _root) = studio(960., 540., 1);
    let title = crate::os_window::name_for(crate::os_window::identity());
    h.query_all_by_label("子ども画面へ").next().unwrap().click_accesskit();
    let mut last = None;
    for _ in 0..5 {
        h.step();
        for cmd in &h.output().viewport_output[&egui::ViewportId::ROOT].commands {
            if let egui::ViewportCommand::Title(text) = cmd {
                last = Some(text.clone());
            }
        }
    }
    assert!(h.state().child_canvas);
    assert_eq!(last.as_deref(), Some(title));
}

// Feed physical events through the shell so a panel covering the canvas fails this test.
fn drag(h: &mut App, start: [f64; 2], end: [f64; 2]) {
    use crate::canvas::testing::to_screen;
    let p = to_screen(h.state(), start);
    let q = to_screen(h.state(), end);
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.event(Event::PointerMoved(p));
    h.run_steps(1);
    h.event(button(p, true));
    h.run_steps(1);
    for step in 1..=6 {
        h.event(Event::PointerMoved(p.lerp(q, step as f32 / 6.)));
        h.run_steps(1);
    }
    h.event(button(q, false));
    h.run_steps(4);
}

#[test]
fn studio_layers_remain_editable_after_reorder_undo_and_native_save() {
    use photocraft_doc::LayerContent;
    let (mut h, _root) = studio(1366., 768., 1);
    let order = |app: &PhotocraftApp| app.session.active().unwrap().doc.layers.iter().map(|l| l.id).collect::<Vec<_>>();
    crate::tool_memory::select(h.state_mut(), Tool::Rectangle);
    h.run_steps(4);
    drag(&mut h, [16., 16.], [56., 42.]);
    let id = h.state().session.active().unwrap().active_layer.unwrap();
    assert!(matches!(h.state().session.active().unwrap().doc.layer(id).unwrap().content, LayerContent::Shape(_)));
    h.state_mut().run("shape.edit", json!({"fill":"#D8FFA2","stroke":{"width":2,"color":"#111111"}})).unwrap();
    h.run_steps(3);
    h.state_mut().run("type.create", json!({"x":20,"y":36,"text":"Aa","size":16})).unwrap();
    crate::tool_memory::select(h.state_mut(), Tool::Move);
    h.state_mut().ui.tool_options.move_auto_select = false;
    h.run_steps(4);
    let revision = h.state().session.active().unwrap().revision;
    drag(&mut h, [26., 30.], [38., 44.]);
    assert_ne!(h.state().session.active().unwrap().revision, revision);
    let original = order(h.state());
    h.state_mut().run("layer.arrange.sendBackward", json!({})).unwrap();
    h.run_steps(4);
    assert_ne!(order(h.state()), original);
    activate(&mut h, "戻す");
    assert_eq!(order(h.state()), original);

    let doc = &h.state().session.active().unwrap().doc;
    let save = photocraft_io::export(doc, "poster.pcraft", &Default::default()).unwrap();
    let reopened = photocraft_io::import("poster.pcraft", &save.bytes).unwrap().document;
    assert!(reopened.layers.iter().any(|l| matches!(&l.content, LayerContent::Shape(s) if s.stroke.as_ref().is_some_and(|v| v.width == 2.))));
    assert!(reopened.layers.iter().any(|l| matches!(l.content, LayerContent::Text(_))));
    let png = photocraft_io::export(&reopened, "poster.png", &Default::default()).unwrap();
    assert!(png.bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn studio_crop_and_light_adjustment_leave_the_opened_picture_intact() {
    use craft::host::{Picked, ScriptedFiles};
    use std::sync::Arc;
    let files = Arc::new(ScriptedFiles::held());
    let (mut h, _root) = studio_with_files(
        960.,
        540.,
        0,
        Services {
            files: Some(files.clone()),
            import: Some(Box::new(|name, bytes, opts| {
                photocraft_io::import_with_options(name, bytes, opts).map(|r| (r.document, r.warnings)).map_err(|e| e.to_string())
            })),
            export: Some(Box::new(|doc, name, opts| {
                photocraft_io::export(doc, name, &opts.io_options()).map(|r| (r.bytes, r.warnings)).map_err(|e| e.to_string())
            })),
            ..Default::default()
        },
    );
    let picture = crate::tokapen::album::sample();
    let bytes = photocraft_io::export(&picture, "scene.png", &Default::default()).unwrap().bytes;
    activate(&mut h, "画像を開く");
    assert_eq!(files.open(), 1);
    files.answer(Picked::Contents(vec![("scene.png".into(), bytes.clone())])).unwrap();
    h.run_steps(8);
    let id = h.state().session.active().unwrap().doc.id;
    let crop = h.query_all_by_label("切り抜き").find(|node| node.rect().center().x > 480.).expect("photo action in the right inspector");
    let rect = crop.rect();
    assert!(!crop.accesskit_node().is_disabled() && rect.bottom() <= 540., "crop button unavailable at {rect:?}");
    crop.click();
    h.run_steps(5);
    assert_eq!(h.state().ui.tool, Tool::Crop, "clicking {rect:?} selects the crop tool");
    h.state_mut().run("image.crop", json!({"x":10,"y":10,"width":108,"height":74})).unwrap();
    let sky = |doc: &photocraft_doc::Document| doc.layers[0].surface().unwrap().pixel(0, 0);
    let before = sky(&h.state().session.active().unwrap().doc);
    h.state_mut().run("image.adjustments.brightnessContrast", json!({"brightness":40})).unwrap();
    let current = h.state().session.active().unwrap();
    assert_eq!(current.doc.id, id);
    assert_ne!(sky(&current.doc), before);
    let copy = photocraft_io::export(&current.doc, "copy.pcraft", &Default::default()).unwrap();
    let reopened = photocraft_io::import("copy.pcraft", &copy.bytes).unwrap().document;
    assert_eq!(reopened.size.width, 108);
    assert_eq!(reopened.size.height, 74);
    assert_eq!(sky(&reopened), sky(&current.doc));
    let original = photocraft_io::import("scene.png", &bytes).unwrap().document;
    assert_eq!(original.size, picture.size);
    activate(&mut h, "保存");
    assert_eq!(files.open(), 1);
    files.answer(Picked::Cancelled).unwrap();
    h.run_steps(6);
    let current = h.state().session.active().unwrap();
    assert_eq!(current.doc.id, id);
    assert!(current.is_dirty());
    assert_eq!(current.doc.size, reopened.size);
}

#[test]
fn studio_search_shortcut_and_closing_last_tab_preserve_the_same_way_back() {
    let (mut h, _root) = studio(960., 540., 1);
    let back = |h: &App| h.query_all_by_label("子ども画面へ").next().unwrap().rect();
    let position = back(&h);
    let id = h.state().session.active().unwrap().doc.id;
    let modifiers = Modifiers::COMMAND | Modifiers::SHIFT;
    h.event(Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        h.event(Event::Key { key: Key::P, physical_key: Some(Key::P), pressed, repeat: false, modifiers });
        h.run_steps(3);
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
    assert!(h.query_all_by_label("右に90度回転").next().is_some());
    h.event(Event::Text("PNG".into()));
    h.run_steps(3);
    assert!(h.query_all_by_label("画像を書き出し").next().is_some());
    assert!(h.query_all_by_label("右に90度回転").next().is_none());
    activate(&mut h, "閉じる");
    assert_eq!(h.state().session.active().unwrap().doc.id, id);
    h.state_mut().session.close_and_release(0);
    h.run_steps(6);
    assert_eq!(back(&h), position);
    assert!(h.query_all_by_label("新しく描く").next().is_some());
    activate(&mut h, "新しく描く");
    let dialog = h.state().top_dialog().expect("new document dialog");
    let ctx = h.ctx.clone();
    crate::dialogs::cancel(h.state_mut(), &ctx, dialog).unwrap();
    h.run_steps(6);
    assert_eq!(back(&h), position);
    assert!(h.query_all_by_label("新しく描く").next().is_some());
}

#[test]
fn child_import_does_not_display_the_studio_while_the_system_picker_is_open() {
    use craft::host::{Picked, ScriptedFiles};
    use std::sync::Arc;
    let files = Arc::new(ScriptedFiles::held());
    let (mut h, _root) = studio_with_files(960., 540., 0, Services { files: Some(files.clone()), ..Default::default() });
    h.state_mut().child_canvas = true;
    h.state_mut().tokapen.as_mut().unwrap().scene = crate::tokapen::Scene::Home;
    h.run_steps(6);
    activate(&mut h, "写真を選ぶ");
    assert_eq!(files.open(), 1);
    for name in ["子ども画面へ", "機能一覧", "画像を開く"] {
        assert!(h.query_all_by_label(name).next().is_none(), "{name}");
    }
    files.answer(Picked::Cancelled).unwrap();
    h.run_steps(6);
    assert!(h.state().child_canvas);
    assert!(matches!(h.state().tokapen.as_ref().unwrap().scene, crate::tokapen::Scene::Home));
    assert!(h.state().session.active().is_none());
}

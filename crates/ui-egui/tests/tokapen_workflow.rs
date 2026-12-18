//! Exercise the desktop shell with synthetic pointer events and an in-memory file picker.
#![cfg(not(target_arch = "wasm32"))]
use craft::host::{Picked, ScriptedFiles};
use egui::{Event, PointerButton, Pos2, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp, Services};
use std::sync::Arc;

type App = Harness<'static, Box<PhotocraftApp>>;

fn pointer(h: &mut App, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() });
    h.run_steps(1);
}

fn click(h: &mut App, label: &str) {
    let pos = h.query_all_by_label(label).next().unwrap_or_else(|| panic!("Missing {label}")).rect().center();
    click_at(h, pos);
}

fn click_at(h: &mut App, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(1);
    pointer(h, pos, true);
    pointer(h, pos, false);
    h.run_steps(3);
}

fn wait_for(h: &mut App, label: &str) {
    let start = std::time::Instant::now();
    while h.query_all_by_label(label).next().is_none() {
        assert!(start.elapsed().as_secs() < 60, "waiting for {label}");
        std::thread::sleep(std::time::Duration::from_millis(15));
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn check_export_cancel_and_print_fallback(h: &mut App) {
    let dir = std::path::PathBuf::from(std::env::var_os("TOKAPEN_CONFIG_DIR").unwrap()).join("exports");
    let original = h.state().session.active().unwrap().revision;
    let unchanged = |h: &App| {
        assert!(!dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none());
        assert_eq!(h.state().session.active().unwrap().revision, original);
    };
    click(h, "書き出し");
    wait_for(h, "正方形");
    for label in ["正方形", "保存先を選ぶ", "もどる", "もどる"] {
        click(h, label);
    }
    unchanged(h);
    // Never initiate a print job. Only exercise the explicitly disabled path.
    if std::env::var_os("PHOTOCRAFT_NO_PRINT").is_some() {
        click(h, "プリント");
        wait_for(h, "PDF を確認");
        assert!(h.query_all_by_label("まだ送っていません。").next().is_some());
        click(h, "PDF を確認");
        wait_for(h, "PDF");
        click(h, "もどる");
        unchanged(h);
    }
}

fn check_exports(h: &mut App) {
    let revision = h.state().session.active().unwrap().revision;
    let dir = std::path::PathBuf::from(std::env::var_os("TOKAPEN_CONFIG_DIR").unwrap()).join("exports");
    for (kind, ext, prefix) in [("PNG", "png", b"\x89PNG".as_slice()), ("JPEG", "jpg", b"\xff\xd8"), ("PDF", "pdf", b"%PDF-")] {
        click(h, "書き出し");
        wait_for(h, "PDF");
        click(h, kind);
        click(h, "保存先を選ぶ");
        click(h, "書き出す");
        wait_for(h, "できたよ");
        let file = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == ext)).unwrap();
        assert!(std::fs::read(file).unwrap().starts_with(prefix));
        click(h, "もどる");
        assert_eq!(h.state().session.active().unwrap().revision, revision);
    }
}

fn wait_for_preview(h: &mut App) {
    let start = std::time::Instant::now();
    while !h.query_all_by_label("こどもに渡す").any(|node| !node.accesskit_node().is_disabled()) {
        assert!(start.elapsed().as_secs() < 45, "preview did not become ready");
        std::thread::sleep(std::time::Duration::from_millis(15));
        h.run_steps(1);
    }
    h.run_steps(3);
    assert!(h.query_all_by_label("ぬりえ").next().is_some());
    assert!(h.query_all_by_label("鏡").next().is_none());
}

fn mix_and_fill(h: &mut App) {
    let before = h.state().session.tools.foreground;
    let rev = h.state().session.active().unwrap().revision;
    for button in ["やめる", "つかう"] {
        for label in ["混ぜる", "あか", "あお"] {
            click(h, label);
        }
        assert_eq!(h.state().session.tools.foreground, before);
        click(h, button);
        assert_eq!(h.state().session.active().unwrap().revision, rev);
        if button == "やめる" {
            assert_eq!(h.state().session.tools.foreground, before);
        }
    }
    assert_ne!(h.state().session.tools.foreground, before);
    let point = egui::pos2(310., 410.);
    click(h, "ペン");
    click_at(h, point);
    let st = h.state().session.active().unwrap();
    assert_ne!(st.revision, rev);
    let stroke = st.doc.layers[1].surface().unwrap();
    assert!(
        (450..500).any(|x| (1234..1247).any(|y| {
            let pixel = stroke.pixel(x, y);
            pixel[3] > 0. && pixel[0] > pixel[1] && pixel[2] > pixel[1]
        })),
        "expected mixed purple ink"
    );
    click(h, "戻す");
    let rev = h.state().session.active().unwrap().revision;
    click(h, "バケツ");
    h.event(Event::PointerMoved(point));
    h.run_steps(1);
    pointer(h, point, true);
    assert_eq!(h.state().session.active().unwrap().revision, rev);
    let outside = egui::pos2(140., 410.);
    h.event(Event::PointerMoved(outside));
    h.run_steps(1);
    pointer(h, outside, false);
    assert_eq!(h.state().session.active().unwrap().revision, rev);
    click_at(h, point);
    let st = h.state().session.active().unwrap();
    assert_ne!(st.revision, rev);
    let ink = st.doc.layers[1].surface().unwrap().pixel(500, 1240);
    assert!(ink[3] > 0.9 && ink[0] > ink[1] && ink[2] > ink[1], "expected a purple fill: {ink:?}");
    assert_eq!(st.doc.layers[0].surface().unwrap().pixel(500, 1240), [1.; 4]);
    // The red photo separates the two white margins. Only the tapped side receives ink.
    for x in [1700, 3000] {
        assert_eq!(st.doc.layers[1].surface().unwrap().pixel(x, 1240)[3], 0.);
    }
    click(h, "戻す");
    assert_eq!(h.state().session.active().unwrap().doc.layers[1].surface().unwrap().pixel(500, 1240)[3], 0.);
}

fn replay_and_stop(h: &mut App) {
    let revision = h.state().session.active().unwrap().revision;
    click(h, "再生");
    assert!(h.output().shapes.iter().any(|shape| matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text().starts_with("おすと とまる"))));
    click_at(h, egui::pos2(750., 380.));
    assert!(h.query_all_by_label("作品").next().is_some());
    assert_eq!(h.state().session.active().unwrap().revision, revision);
}

// This harness checks actions and document state. Native font coverage is checked separately.
fn desktop(services: Services) -> App {
    desktop_with_session(services, Session::new())
}

fn desktop_with_session(services: Services, session: Session) -> App {
    let mut h = Harness::builder().allow_missing_glyphs().with_size(vec2(1366., 768.)).with_step_dt(0.05).build_eframe(move |cc| {
        PhotocraftApp::setup_context(&cc.egui_ctx, Default::default());
        let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), session, services);
        app.enable_tokapen();
        app
    });
    h.run_steps(5);
    h
}

fn enter_adult(h: &mut App) {
    pass_gate(h, "大人用　2秒長押し");
}

fn pass_gate(h: &mut App, label: &str) {
    let gate = h.query_all_by_label_contains(label).next().unwrap().rect().center();
    h.event(Event::PointerMoved(gate));
    h.run_steps(1);
    pointer(h, gate, true);
    for _ in 0..50 {
        if h.query_all_by_label("OK").next().is_some() {
            break;
        }
        h.run_steps(1);
    }
    assert!(h.query_all_by_label("OK").next().is_some(), "long press should reach the keypad");
    let answer = h
        .output()
        .shapes
        .iter()
        .find_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else { return None };
            let (left, right) = text.galley.text().strip_suffix(" = ？")?.split_once(" × ")?;
            Some(left.parse::<u8>().ok()? * right.parse::<u8>().ok()?)
        })
        .expect("visible multiplication prompt");
    pointer(h, gate, false);
    for digit in answer.to_string().chars() {
        click(h, &digit.to_string());
    }
    click(h, "OK");
    // Allow the newly opened desktop and modal to settle before measuring a button.
    h.run_steps(8);
}

fn search_rotation(h: &mut App) {
    let search = h
        .output()
        .shapes
        .iter()
        .find_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else { return None };
            text.galley.text().starts_with("機能を検索").then_some(text.pos + vec2(20., 8.))
        })
        .expect("search prompt");
    click_at(h, search);
    h.event(Event::Text("90".into()));
    h.run_steps(4);
}

fn no_image_explains_how_to_start() {
    let mut h = desktop(Default::default());
    // The adult entrance must remain available if the gallery becomes unreadable after startup.
    let blocked = std::path::PathBuf::from(std::env::var_os("TOKAPEN_CONFIG_DIR").unwrap()).join("art");
    std::fs::File::create_new(&blocked).unwrap();
    h.get_by_label("作品").click_accesskit();
    h.run_steps(4);
    h.query_all_by_label_contains("大人用　2秒長押し").next().unwrap().click_accesskit();
    h.run_steps(45);
    assert!(h.query_all_by_label("OK").next().is_none(), "a click is not a hold");
    enter_adult(&mut h);
    std::fs::remove_file(blocked).unwrap();
    for filtered in [false, true] {
        if filtered {
            search_rotation(&mut h);
        }
        let rotation = h.query_all_by_label("右に90度回転").next().expect("rotation");
        let node = rotation.accesskit_node();
        assert!(node.is_disabled());
        assert!(node.description().is_some_and(|text| text.contains("写真を開く")));
        assert!(h.query_all_by_label("写真を開く").any(|n| !n.accesskit_node().is_disabled()));
        assert!(h.state().session.active().is_none());
    }
}

#[test]
fn gallery_to_photo_and_back() {
    // Isolate both the host's preferences and the child's autosaves without
    // changing the environment of other tests in this process.
    if std::env::var_os("TOKAPEN_WORKFLOW_CHILD").is_none() {
        let profile = tempfile::tempdir().unwrap();
        assert!(
            std::process::Command::new(std::env::current_exe().unwrap())
                .env("TOKAPEN_CONFIG_DIR", profile.path())
                .env("TOKAPEN_WORKFLOW_CHILD", "1")
                .args(["--exact", "gallery_to_photo_and_back", "--nocapture"])
                .status()
                .unwrap()
                .success()
        );
        return;
    }
    no_image_explains_how_to_start();
    let files = Arc::new(ScriptedFiles::held());
    let attempted = std::rc::Rc::new(std::cell::Cell::new(false));
    let write_attempted = attempted.clone();
    let services = Services {
        files: Some(files.clone()),
        export: Some(Box::new(|doc, name, opts| {
            photocraft_io::export(doc, name, &opts.io_options()).map(|r| (r.bytes, r.warnings)).map_err(|e| e.to_string())
        })),
        write: Some(Box::new(move |_, _| {
            write_attempted.set(true);
            Err("synthetic write failure".into())
        })),
        import: Some(Box::new(|name, bytes, opts| {
            photocraft_io::import_with_options(name, bytes, opts).map(|r| (r.document, r.warnings)).map_err(|e| e.to_string())
        })),
        ..Default::default()
    };
    let mut h = desktop(services);
    assert!(h.state().session.active().is_none());
    click(&mut h, "新しく描く");
    assert!(h.state().session.active().is_some());
    click(&mut h, "ホーム");
    click(&mut h, "作品");
    enter_adult(&mut h);
    click(&mut h, "写真を開く");
    assert_eq!(files.open(), 1);
    let mut src = Session::new();
    src.execute("file.new", serde_json::json!({"width":80,"height":40,"background":"#ff0000"})).unwrap();
    let png = photocraft_io::export(&src.active().unwrap().doc, "p.png", &Default::default()).unwrap().bytes;
    files.answer(Picked::Contents(vec![("sample.png".into(), png)])).unwrap();
    h.run_steps(6);
    assert_eq!(h.state().session.active().unwrap().doc.size.width, 80);
    click(&mut h, "機能一覧");
    search_rotation(&mut h);
    assert!(h.query_all_by_label("写真を開く").next().is_none());
    click(&mut h, "右に90度回転");
    assert_eq!(h.state().session.active().unwrap().doc.size.width, 40);
    click(&mut h, "機能一覧");
    assert!(h.query_all_by_label("別名で保存する").any(|n| !n.accesskit_node().is_disabled()));
    assert!(h.query_all_by_label("編集を続ける").next().is_some());
    assert!(h.query_all_by_label("閉じる前に確認").next().is_some());
    let source = h.state().session.active().unwrap().doc.id;
    let count = h.state().session.documents().len();
    click(&mut h, "この画像におえかき");
    wait_for_preview(&mut h);
    click(&mut h, "キャンセル");
    assert_eq!(h.state().session.active().unwrap().doc.id, source);
    assert_eq!(h.state().session.documents().len(), count);
    click(&mut h, "この画像におえかき");
    wait_for_preview(&mut h);
    for label in ["ぬりえ", "写真"] {
        click(&mut h, label);
        wait_for_preview(&mut h);
        assert_eq!(h.state().session.active().unwrap().doc.id, source);
    }
    click(&mut h, "アルバムに登録");
    click(&mut h, "この画像におえかき");
    wait_for_preview(&mut h);
    click(&mut h, "こどもに渡す");
    h.run_steps(5);
    let st = h.state().session.active().unwrap();
    assert_eq!(st.doc.size.width, 3508);
    assert!(st.path.is_some());
    assert_eq!(st.doc.layers[0].surface().unwrap().pixel(1700, 1200), [1., 0., 0., 1.]);
    mix_and_fill(&mut h);
    click(&mut h, "鏡");
    click(&mut h, "あお");
    // The drawing area is x=160..1182. Keep both dabs 61 points from its centre.
    let point = egui::pos2((160. + 1182.) / 2. - 61., 410.);
    h.event(Event::PointerMoved(point));
    h.run_steps(1);
    pointer(&mut h, point, true);
    pointer(&mut h, point, false);
    h.run_steps(4);
    replay_and_stop(&mut h);
    let rev = h.state().session.active().unwrap().revision;
    for label in ["調整", "ネオン", "やめる", "ホーム", "つづきから"] {
        click(&mut h, label);
    }
    assert_eq!(h.state().session.active().unwrap().revision, rev);
    check_export_cancel_and_print_fallback(&mut h);
    check_exports(&mut h);
    click(&mut h, "作品");
    assert!(h.query_all_by_label_contains("sample.png").next().is_none());
    assert!(h.state().session.documents().iter().any(|st| st.doc.id == source && st.is_dirty()));
    enter_adult(&mut h);
    click(&mut h, "このタブを選ぶ");
    assert_eq!(h.state().session.active().unwrap().doc.id, source);
    // A failed Save As leaves the same tab and identity available for another attempt.
    let original_path = h.state().session.active().unwrap().path.clone();
    click(&mut h, "別名で保存する");
    assert_eq!(files.open(), 1);
    files.answer(Picked::Paths(vec!["synthetic-copy.pcraft".into()])).unwrap();
    h.run_steps(8);
    assert!(attempted.get());
    let active = h.state().session.active().unwrap();
    assert!(active.is_dirty());
    assert_eq!(active.doc.id, source);
    assert_eq!(active.path, original_path);
    click(&mut h, "機能一覧");
    click(&mut h, "閉じる前に確認");
    assert!(h.state().dialog_open());
    for pressed in [true, false] {
        h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
        h.run_steps(2);
    }
    assert!(!h.state().dialog_open());
    assert!(h.state().session.active().is_some_and(|s| s.doc.id == source && s.is_dirty()));
    click(&mut h, "機能一覧");
    click(&mut h, "こどもがめんへ");
    assert!(h.query_all_by_label_contains("sample.png").next().is_none());
    assert_ne!(h.state().session.active().unwrap().doc.id, source);
    drop(h);
    let mut reopened = desktop(Default::default());
    click(&mut reopened, "作品");
    let thumbnail = reopened.query_all_by_label_contains("さくひん 1").next().unwrap().rect().center();
    click_at(&mut reopened, thumbnail);
    let st = reopened.state().session.active().unwrap();
    assert_eq!(st.doc.layers[0].surface().unwrap().pixel(1700, 1200), [1., 0., 0., 1.]);
    // The two marks straddle the centre of the A4 paper.
    let ink = st.doc.layers[1].surface().unwrap();
    for x in [1538, 1970] {
        let dot = ink.pixel(x, 1240);
        assert!(dot[3] > 0. && dot[2] > dot[0], "missing blue dab at {x}");
    }

    let original = st.path.clone();
    let id = st.doc.id;
    for label in ["作品", "書き出す"] {
        click(&mut reopened, label);
    }
    let thumbnail = reopened.query_all_by_label_contains("さくひん 1").next().unwrap().rect().center();
    click_at(&mut reopened, thumbnail);
    wait_for(&mut reopened, "PDF");
    click(&mut reopened, "もどる");
    click(&mut reopened, "コピー");
    click_at(&mut reopened, thumbnail);
    click(&mut reopened, "コピーして かく");
    let copy = reopened.state().session.active().unwrap();
    assert_ne!(copy.doc.id, id);
    assert_ne!(copy.path, original);
    assert_eq!(copy.doc.layers[0].surface().unwrap().pixel(1700, 1200), [1., 0., 0., 1.]);
    for label in ["ホーム", "写真に描く", "写真 1", "新しい紙に描く"] {
        click(&mut reopened, label);
    }
    let sheet = reopened.state().session.active().unwrap();
    assert_eq!(sheet.doc.layers[0].surface().unwrap().pixel(1700, 1200), [1., 0., 0., 1.]);
    assert_eq!(sheet.doc.layers[1].surface().unwrap().pixel(1538, 1240)[3], 0.);
    let rev = sheet.revision;
    click_at(&mut reopened, point);
    assert_ne!(reopened.state().session.active().unwrap().revision, rev);

    let after = reopened.state().session.active().unwrap().revision;
    for label in ["操作一覧", "拡大する", "4倍", "全体", "操作一覧", "写真・シールを開く", "なぞってみよう", "← かく", "色を拾う", "もどる"]
    {
        click(&mut reopened, label);
    }
    assert_eq!(reopened.state().session.active().unwrap().revision, after);
    for label in ["操作一覧", "色を塗る", "線画に戻る", "操作一覧", "絵本・飾りを開く"] {
        click(&mut reopened, label);
    }
    if reopened.query_all_by_label("いまの え").next().is_none() {
        click(&mut reopened, "さくひんを えらぶ");
    }
    for label in ["いまの え", "おはな", "もどる"] {
        click(&mut reopened, label);
    }
    assert_eq!(reopened.state().session.active().unwrap().doc.layers[0].surface().unwrap().pixel(1700, 1200), [1., 0., 0., 1.]);
}

// This path uses the real import dialog and editor, with just the OS response scripted.
#[test]
fn folder_to_ink_to_pdf() {
    if std::env::var_os("TOKAPEN_IMPORT_CHILD").is_none() {
        let profile = tempfile::tempdir().unwrap();
        assert!(
            std::process::Command::new(std::env::current_exe().unwrap())
                .env("TOKAPEN_CONFIG_DIR", profile.path())
                .env("TOKAPEN_IMPORT_CHILD", "1")
                .args(["--exact", "folder_to_ink_to_pdf", "--nocapture"])
                .status()
                .unwrap()
                .success()
        );
        return;
    }
    let files = Arc::new(ScriptedFiles::held());
    // Hidden folders must be rejected. Make this a visible synthetic photo folder.
    let originals = tempfile::Builder::new().prefix("pictures-").tempdir().unwrap();
    let mut expected = Vec::new();
    for (i, color) in ["#228844", "#2255ee"].into_iter().enumerate() {
        let mut src = Session::new();
        src.execute("file.new", serde_json::json!({"width":80,"height":50,"background":color})).unwrap();
        let bytes = photocraft_io::export(&src.active().unwrap().doc, "p.png", &Default::default()).unwrap().bytes;
        let path = originals.path().join(format!("example-{i}.png"));
        std::fs::write(&path, &bytes).unwrap();
        expected.push((path, bytes));
    }
    let mut h = desktop(Services { files: Some(files.clone()), ..Default::default() });
    pass_gate(&mut h, "写真を追加");
    click(&mut h, "フォルダごと選ぶ");
    assert_eq!(files.open(), 1);
    files.answer(Picked::Paths(vec![originals.path().to_owned()])).unwrap();
    wait_for(&mut h, "候補 2 枚　選択中 0 枚");
    click(&mut h, "すべて選択");
    click(&mut h, "2 枚をアルバムに追加");
    wait_for(&mut h, "追加 2 枚　重複 0 枚　対象外 0 件　読み込み失敗 0 件");
    click(&mut h, "写真と背景へ戻る");
    wait_for(&mut h, "写真 1");
    assert!(h.query_all_by_label("写真 2").next().is_some());
    click(&mut h, "写真 1");
    click(&mut h, "新しい紙に描く");
    let active = h.state().session.active().unwrap();
    let original = active.doc.layers[0].surface().unwrap().pixel(1754, 1240);
    assert_eq!(active.doc.layers[1].surface().unwrap().pixel(1754, 1240)[3], 0.);
    click_at(&mut h, egui::pos2(671., 410.));
    let active = h.state().session.active().unwrap();
    assert!(active.doc.layers[1].surface().unwrap().pixel(1754, 1240)[3] > 0.);
    assert_eq!(active.doc.layers[0].surface().unwrap().pixel(1754, 1240), original);
    click(&mut h, "ホーム");
    click(&mut h, "つづきから");
    click(&mut h, "足あと");
    let before = artwork_preview(&h);
    click_at(&mut h, egui::pos2(480., 370.));
    assert_ne!(artwork_preview(&h), before);
    click(&mut h, "戻す");
    assert_eq!(artwork_preview(&h), before);
    check_export_cancel_and_print_fallback(&mut h);
    click(&mut h, "書き出し");
    wait_for(&mut h, "PDF");
    for label in ["PDF", "保存先を選ぶ", "書き出す"] {
        click(&mut h, label);
    }
    wait_for(&mut h, "できたよ");
    click(&mut h, "もどる");
    assert_eq!(artwork_preview(&h), before);
    let dir = std::path::PathBuf::from(std::env::var_os("TOKAPEN_CONFIG_DIR").unwrap()).join("exports");
    let saved: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|ext| ext == "pdf")).collect();
    assert_eq!(saved.len(), 1);
    assert!(std::fs::read(&saved[0]).unwrap().starts_with(b"%PDF-"));
    for (path, bytes) in expected {
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    drop(h);
    vehicle_coloring_after_restart();
}
fn vehicle_coloring_after_restart() {
    let mut session = Session::new();
    session.edit_prefs(|p| {
        let path = "private-adult-photo.png".to_string();
        p.file_handling.recent_files = vec![path.clone()];
        p.file_handling.recent_opened.insert(path, 123);
    });
    let mut h = desktop_with_session(Default::default(), session);
    assert!(h.query_all_by_label_contains("private-adult").next().is_none());
    assert!(h.query_all_by_label("つづきから").next().is_some());
    click(&mut h, "京急 2100形と海");
    click(&mut h, "背景 20");
    assert!(h.query_all_by_label("恐竜の島").next().is_some());
    for name in ["乗り物 10", "トヨタ プリウスと未来の街", "ぬりえ", "新しいぬりえを作る"] {
        click(&mut h, name);
    }
    click_at(&mut h, egui::pos2(525., 421.));
    let before = artwork_preview(&h);
    click(&mut h, "ホーム");
    drop(h);
    let mut h = desktop(Default::default());
    click(&mut h, "つづきから");
    assert_eq!(artwork_preview(&h), before);
    assert!(h.state().session.active().unwrap().doc.layers.len() >= 2);
}

fn artwork_preview(h: &App) -> Vec<u8> {
    photocraft_compose::thumbnail(&h.state().session.active().unwrap().doc, 512).pixels
}

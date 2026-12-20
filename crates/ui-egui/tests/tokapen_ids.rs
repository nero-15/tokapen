//! Exercise the shipped UI without relying on translated text or guessed coordinates.
#![cfg(not(target_arch = "wasm32"))]
use egui::{Event, PointerButton, Rect, accesskit::Toggled, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp, Services};

type App = Harness<'static, Box<PhotocraftApp>>;

fn desktop(width: f32) -> App {
    let mut h = Harness::builder().allow_missing_glyphs().with_size(vec2(width, 768.)).with_step_dt(0.05).build_eframe(move |cc| {
        PhotocraftApp::setup_context(&cc.egui_ctx, Default::default());
        let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), Session::new(), Services::default());
        app.enable_tokapen();
        app
    });
    h.run_steps(5);
    h
}

struct Target {
    rect: Rect,
    label: Option<String>,
    selected: Option<Toggled>,
    disabled: bool,
}

fn target(h: &App, id: &str) -> Target {
    let mut nodes = h.query_all_by(|node| node.author_id() == Some(id));
    let node = nodes.next().unwrap_or_else(|| panic!("Missing control {id}"));
    assert!(nodes.next().is_none(), "Duplicate control {id}");
    let a = node.accesskit_node();
    Target { rect: node.rect(), label: a.label(), selected: a.toggled(), disabled: a.is_disabled() }
}

fn click(h: &mut App, id: &str) {
    let t = target(h, id);
    assert!(!t.disabled && t.rect.is_finite() && t.rect.is_positive(), "Unavailable control {id}");
    let pos = t.rect.center();
    let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [Event::PointerMoved(pos), press(true), press(false)] {
        h.event(event);
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn key(h: &mut App, key: egui::Key) {
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
        h.run_steps(2);
    }
}

fn pixel(h: &App) -> Vec<f32> {
    let doc = &h.state().session.active().unwrap().doc;
    doc.layers[1].surface().unwrap().pixel((doc.size.width / 2) as i32, (doc.size.height / 2) as i32)
}

fn history(h: &App, undo: bool, redo: bool) {
    let history = &h.state().session.active().unwrap().history;
    assert_eq!((history.can_undo(), history.can_redo()), (undo, redo));
    assert_eq!(target(h, "draw.undo").disabled, !undo);
    assert_eq!(target(h, "draw.redo").disabled, !redo);
}

fn assistive_click(h: &mut App, id: &str) {
    h.query_all_by(|n| n.author_id() == Some(id)).next().expect("accessible control").click_accesskit();
    h.run_steps(4);
}

fn workflow(width: f32) {
    let mut h = desktop(width);
    assert_eq!(target(&h, "home.new").label.as_deref(), Some("新しく描く"));
    assert!(h.query_all_by(|n| n.author_id() == Some("home.resume")).next().is_none());
    assert_eq!(target(&h, "home.reference").label.as_deref(), Some("お手本を見て描く"));
    assert!(h.state().session.active().is_none());
    assistive_click(&mut h, "home.new");
    assert!(h.state().session.active().is_some(), "assistive click did not open a new sheet");
    history(&h, false, false);
    assistive_click(&mut h, "tool.eraser");
    assert_eq!(target(&h, "tool.eraser").selected, Some(Toggled::True));
    assistive_click(&mut h, "color.e73343");
    assert_eq!(target(&h, "tool.ink").selected, Some(Toggled::True));
    assert_eq!(target(&h, "color.e73343").selected, Some(Toggled::True));
    assert_eq!(pixel(&h)[3], 0.);
    click(&mut h, "tool.eraser");
    assert_eq!(target(&h, "tool.eraser").selected, Some(Toggled::True));
    click(&mut h, "color.e73343");
    for (id, label, selected) in [("tool.ink", "ペン", Toggled::True), ("tool.eraser", "消しゴム", Toggled::False), ("color.e73343", "あか", Toggled::True)]
    {
        let t = target(&h, id);
        assert_eq!(t.label.as_deref(), Some(label));
        assert_eq!(t.selected, Some(selected));
    }
    click(&mut h, "draw.focus");
    assert_eq!(target(&h, "draw.focus").selected, Some(Toggled::True));
    click(&mut h, "draw.focus");
    assert_eq!(target(&h, "draw.focus").selected, Some(Toggled::False));
    assert!(h.query_all_by(|node| node.author_id() == Some("draw.clear")).next().is_none());
    // Trial, pinning and direct selection are three separate controls.
    click(&mut h, "draw.library");
    click(&mut h, "library.trial.Chalk");
    click(&mut h, "library.star.Chalk");
    assert_eq!(target(&h, "library.star.Chalk").selected, Some(Toggled::True));
    click(&mut h, "library.back");
    assert_eq!(target(&h, "tool.ink").selected, Some(Toggled::True));
    click(&mut h, "shelf.favorites");
    assert_eq!(target(&h, "tool.chalk").selected, Some(Toggled::False));
    assert!(h.query_all_by(|n| n.author_id() == Some("shelf.scroll")).next().is_none());
    click(&mut h, "shelf.all");
    let bar = target(&h, "shelf.scroll").rect;
    assert!(bar.right() < target(&h, "tokapen.paper").rect.left());
    let pos = bar.center_bottom() - vec2(0., 1.);
    for pressed in [true, false] {
        h.event(Event::PointerMoved(pos));
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    click(&mut h, "tool.swirl");
    assert_eq!(target(&h, "tool.swirl").selected, Some(Toggled::True));
    assert!(target(&h, "tokapen.paper").rect.is_positive());
    assert!(h.query_all_by(|n| n.author_id() == Some("magic.tab.11")).next().is_none());
    history(&h, false, false);
    assert_eq!(pixel(&h)[3], 0.);
    click(&mut h, "shelf.basic");
    click(&mut h, "tool.ink");
    click(&mut h, "shelf.all");
    click(&mut h, "draw.library");
    click(&mut h, "library.star.Chalk");
    assert_eq!(target(&h, "library.star.Chalk").selected, Some(Toggled::False));
    click(&mut h, "library.pen.Chalk");
    assert_eq!(target(&h, "tool.chalk").selected, Some(Toggled::True));
    click(&mut h, "tool.ink");
    history(&h, false, false);
    click(&mut h, "draw.magic");
    click(&mut h, "magic.tab.11");
    key(&mut h, egui::Key::Escape);
    history(&h, false, false);
    assert_eq!(target(&h, "tool.ink").selected, Some(Toggled::True));
    assert_eq!(target(&h, "color.e73343").selected, Some(Toggled::True));
    click(&mut h, "tokapen.paper");
    let red = pixel(&h);
    assert!(red[0] > red[1] && red[0] > red[2] && red[3] > 0.5, "expected red ink, got {red:?}");
    history(&h, true, false);
    click(&mut h, "draw.undo");
    history(&h, false, true);
    assert_eq!(pixel(&h)[3], 0.);
    click(&mut h, "draw.redo");
    history(&h, true, false);
    assert_eq!(pixel(&h), red);
    click(&mut h, "draw.more");
    click(&mut h, "commands.group.0");
    assert!(target(&h, "command.trace").rect.is_positive());
    key(&mut h, egui::Key::Escape);
    click(&mut h, "draw.clear");
    assert_eq!(target(&h, "erase.accept").label.as_deref(), Some("けす"));
    assert!(h.query_all_by(|n| n.author_id() == Some("erase.accept")).any(|n| n.accesskit_node().description().as_deref() == Some("ぜんぶ けす？")));
    assistive_click(&mut h, "erase.cancel");
    assert_eq!(pixel(&h), red);
    // Clear is only available inside the command list. Closing the
    // confirmation restores keyboard focus to the command list trigger.
    use egui::Key::{ArrowRight, Enter, Escape, Tab};
    for k in [Tab, Tab, Tab, Tab, ArrowRight, ArrowRight, ArrowRight, ArrowRight, ArrowRight, ArrowRight, Enter] {
        key(&mut h, k);
    }
    for _ in 0..2 {
        click(&mut h, "draw.clear");
        assert!(target(&h, "erase.cancel").rect.is_positive());
        key(&mut h, Escape);
        assert_eq!(pixel(&h), red);
        history(&h, true, false);
        key(&mut h, Enter);
    }
    key(&mut h, Escape);
    click(&mut h, "draw.home");
    assert!(!h.state().session.active().unwrap().is_dirty());
    drop(h);
    let mut reopened = desktop(width);
    assert!(reopened.state().session.active().is_none());
    click(&mut reopened, "home.resume");
    assert!(reopened.query_all_by(|n| n.author_id() == Some("draw.home")).any(|n| n.accesskit_node().description().as_deref() == Some("保存済み")));
    for (a, b) in pixel(&reopened).iter().zip(red) {
        assert!((a - b).abs() < 0.005);
    }
}

#[test]
fn stable_controls() {
    const CHILD: &str = "TOKAPEN_IDS_CHILD";
    if let Some(width) = std::env::var_os(CHILD) {
        // A child may only populate a fresh subdirectory of an isolated test root.
        let root = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(root.parent().unwrap(), std::env::temp_dir().canonicalize().unwrap());
        assert!(root.file_name().unwrap().to_string_lossy().starts_with("tokapen-ids-"));
        let profile = root.join("profile");
        assert_eq!(std::env::var_os("TOKAPEN_CONFIG_DIR").as_deref(), Some(profile.as_os_str()));
        std::fs::create_dir(profile).unwrap();
        workflow(width.to_str().unwrap().parse().unwrap());
        return;
    }
    for width in [960, 1366] {
        let dir = tempfile::Builder::new().prefix("tokapen-ids-").tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .current_dir(&root)
            .env("TOKAPEN_CONFIG_DIR", root.join("profile"))
            .env(CHILD, width.to_string())
            .args(["--exact", "stable_controls", "--nocapture"])
            .status()
            .unwrap();
        assert!(status.success(), "stable controls failed at {width}");
    }
}

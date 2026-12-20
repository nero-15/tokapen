use super::{Store, paper};
use crate::PhotocraftApp;
use crate::canvas::{ToolEvent, tool_event};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn path(app: &PhotocraftApp) -> PathBuf {
    PathBuf::from(app.session.active().unwrap().path.as_ref().unwrap())
}

fn second_reader(store: &mut Store, app: &PhotocraftApp) -> Box<PhotocraftApp> {
    let mut other = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    store.open(&mut other, path(app).parent().unwrap()).unwrap();
    other
}

#[test]
fn studio_save_as_outside_gallery_starts_a_fresh_child_drawing() {
    for name in ["studio.pcraft", "art.pcraft"] {
        let root = tempfile::tempdir().unwrap();
        let external = root.path().join("123-000");
        fs::create_dir(&external).unwrap();
        let mut store = Store::at(root.path().join("art"));
        let mut app = paper();
        store.flush(&mut app).unwrap();
        let original = path(&app);
        let before = fs::read(&original).unwrap();
        let studio = external.join(name);
        fs::write(&studio, &before).unwrap();
        app.session.saved_to(studio.to_str().unwrap().to_owned());
        app.run("edit.clear", json!({})).unwrap();
        store.flush(&mut app).unwrap();
        let copy = path(&app);
        assert_ne!(copy, original);
        assert!(store.contains_art(copy.to_str().unwrap()));
        assert_eq!(photocraft_format::load_path(&copy).unwrap().layers[1].surface().unwrap().pixel(12, 12)[3], 0.);
        assert!(fs::read(original).unwrap() == before);
        assert!(fs::read(studio).unwrap() == before);
        assert_eq!(fs::read_dir(external).unwrap().count(), 1);
    }
}

#[test]
fn a_missing_gallery_file_does_not_redirect_the_save() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    let main = path(&app);
    fs::rename(&main, main.with_extension("backup")).unwrap();
    app.run("edit.clear", json!({})).unwrap();
    assert!(store.flush(&mut app).is_err());
    assert!(app.session.active().unwrap().is_dirty());
    assert!(!main.exists());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn late_publication_failure_retries_the_same_folder_and_keeps_ink_dirty() {
    for existing in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let mut store = Store::at(root.path().to_owned());
        let mut app = paper();
        if existing {
            store.flush(&mut app).unwrap();
            app.run("edit.clear", json!({})).unwrap();
        }
        let mut installed = PathBuf::new();
        let failed = store.flush_with(&mut app, |dir, bytes| {
            installed = dir.join("art.pcraft");
            photocraft_format::atomic_write_no_follow(&installed, bytes)?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert!(failed.is_err());
        assert!(app.session.active().unwrap().is_dirty());
        assert!(installed.is_file());
        store.flush(&mut app).unwrap();
        assert_eq!(path(&app), installed);
        assert!(!app.session.active().unwrap().is_dirty());
        assert!(installed.parent().unwrap().join("thumb.png").is_file());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

#[test]
fn stale_gallery_edits_keep_the_other_windows_title_and_star() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Store::at(root.path().to_owned());
    let mut second = Store::at(root.path().to_owned());
    first.flush(&mut paper()).unwrap();
    first.refresh().unwrap();
    second.refresh().unwrap();
    first.annotate(0, "海".into(), false).unwrap();
    second.annotate(0, String::new(), true).unwrap();
    assert_eq!(second.entries[0].title, "海");
    first.annotate(0, "青い海".into(), false).unwrap();
    assert!(first.entries[0].star);
    second.refresh().unwrap();
    assert!(second.entries[0].star);
    assert_eq!(second.entries[0].title, "青い海");
}

#[test]
fn stale_writer_keeps_both_drawings_even_without_a_platform_stamp() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Store::at(root.path().to_owned());
    let mut second = Store::at(root.path().to_owned());
    let mut app = paper();
    first.flush(&mut app).unwrap();
    let main = path(&app);
    let mut other = second_reader(&mut second, &app);
    app.run("layer.new.layer", json!({})).unwrap();
    first.flush(&mut app).unwrap();
    let newer = fs::read(&main).unwrap();
    other.run("edit.clear", json!({})).unwrap();
    second.flush(&mut other).unwrap();
    let copy = path(&other);
    assert_ne!(main, copy);
    assert!(fs::read(&main).unwrap() == newer);
    assert!(!other.session.active().unwrap().is_dirty());
    assert_eq!(photocraft_format::load_path(&copy).unwrap().layers[1].surface().unwrap().pixel(12, 12)[3], 0.);
    other.run("edit.undo", json!({})).unwrap();
    second.flush(&mut other).unwrap();
    assert_eq!(path(&other), copy);
    assert!(photocraft_format::load_path(&copy).unwrap().layers[1].surface().unwrap().pixel(12, 12)[3] > 0.);
    assert!(fs::read(&main).unwrap() == newer);
    second.refresh().unwrap();
    assert_eq!(second.entries.len(), 2);
}

#[test]
fn busy_publication_fails_without_marking_ink_saved_and_can_retry() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Store::at(root.path().to_owned());
    let mut second = Store::at(root.path().to_owned());
    let mut app = paper();
    first.flush(&mut app).unwrap();
    let main = path(&app);
    let mut other = second_reader(&mut second, &app);
    app.run("layer.new.layer", json!({})).unwrap();
    other.run("edit.clear", json!({})).unwrap();
    first
        .flush_with(&mut app, |dir, bytes| {
            assert!(second.flush(&mut other).is_err());
            assert!(other.session.active().unwrap().is_dirty());
            super::super::files::publish(dir, bytes)
        })
        .unwrap();
    let newer = fs::read(&main).unwrap();
    second.flush(&mut other).unwrap();
    assert_ne!(path(&other), main);
    assert!(fs::read(main).unwrap() == newer);
}

#[test]
fn live_checkpoint_conflict_follows_the_copy_through_pen_up() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Store::at(root.path().to_owned());
    let mut second = Store::at(root.path().to_owned());
    let mut app = paper();
    first.flush(&mut app).unwrap();
    let main = path(&app);
    app.ui.tool = crate::Tool::Brush;
    tool_event(&mut app, ToolEvent::Down { x: 35., y: 12., pressure: 1. }, egui::Modifiers::NONE);
    tool_event(&mut app, ToolEvent::Move { x: 40., y: 14., pressure: 1. }, egui::Modifiers::NONE);
    first.flush(&mut app).unwrap();
    assert!(first.checkpoint);
    let mut other = second_reader(&mut second, &app);
    other.run("edit.clear", json!({})).unwrap();
    second.flush(&mut other).unwrap();
    let newer = fs::read(&main).unwrap();
    tool_event(&mut app, ToolEvent::Move { x: 50., y: 15., pressure: 1. }, egui::Modifiers::NONE);
    first.flush(&mut app).unwrap();
    assert!(fs::read(&main).unwrap() == newer);
    first.refresh().unwrap();
    let copy = first.entries.iter().map(|e| e.dir.join("art.pcraft")).find(|p| p != &main).unwrap();
    tool_event(&mut app, ToolEvent::Up { x: 53., y: 15. }, egui::Modifiers::NONE);
    first.flush(&mut app).unwrap();
    assert_eq!(path(&app), copy);
    assert!(!first.checkpoint);
    assert!(!app.session.active().unwrap().is_dirty());
    assert!(fs::read(main).unwrap() == newer);
    assert!(photocraft_format::load_path(&copy).unwrap().layers[1].surface().unwrap().pixel(45, 15)[3] > 0.);
    first.refresh().unwrap();
    assert_eq!(first.entries.len(), 2);
}

#[test]
fn stale_clear_preserves_backups_and_reopening_loads_the_new_revision() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Store::at(root.path().to_owned());
    let mut second = Store::at(root.path().to_owned());
    let mut app = paper();
    first.flush(&mut app).unwrap();
    let main = path(&app);
    let dir = main.parent().unwrap();
    let mut other = second_reader(&mut second, &app);
    let backup = fs::read(dir.join("art.prev-1.pcraft")).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    first.flush(&mut app).unwrap();
    assert!(second.before_clear(&mut other).is_err());
    assert!(fs::read(dir.join("art.prev-1.pcraft")).unwrap() == backup);
    assert!(second.open(&mut other, dir).unwrap());
    assert_eq!(other.session.active().unwrap().doc.layers.len(), 3);
    assert!(!second.open(&mut other, dir).unwrap());
}

#[cfg(unix)]
#[test]
fn linked_lock_never_grants_write_access_or_publishes_a_copy() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    let main = path(&app);
    let before = fs::read(&main).unwrap();
    let outside = tempfile::NamedTempFile::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), main.parent().unwrap().join(".tokapen-write.lock")).unwrap();
    app.run("edit.clear", json!({})).unwrap();
    assert!(store.flush(&mut app).is_err());
    assert!(app.session.active().unwrap().is_dirty());
    assert!(fs::read(&main).unwrap() == before);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

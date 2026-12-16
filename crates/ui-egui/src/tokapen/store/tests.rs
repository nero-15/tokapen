use super::Store;
use crate::PhotocraftApp;
use serde_json::json;
use std::fs;

fn paper() -> Box<PhotocraftApp> {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 64, "height": 40, "background": "white"})).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    app.run("paint.stroke", json!({"points":[[8,8,1],[24,24,1]], "size":6, "color":"#ff0000"})).unwrap();
    app
}

#[test]
fn saved_pixels_reopen_and_a_damaged_main_file_does_not_destroy_the_previous_drawing() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    let pixels = |a: &PhotocraftApp| photocraft_io::pcraft_full_composite(&a.session.active().unwrap().doc).unwrap().pixels;
    let expected = pixels(&app);
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let folder = store.entries[0].dir.clone();
    assert!(folder.join("thumb.png").is_file());
    assert!(folder.join("meta.json").is_file());
    app.session.close(0);
    store.open(&mut app, &folder).unwrap();
    assert_eq!(pixels(&app), expected);
    app.session.close(0);
    fs::write(folder.join("art.pcraft"), b"broken").unwrap();
    store.open(&mut app, &folder).unwrap();
    assert_eq!(pixels(&app), expected);
    assert!(fs::read_dir(&folder).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().contains("broken")));
    assert!(photocraft_format::load_path(&folder.join("art.pcraft")).is_ok());
}

#[test]
fn failed_save_blocks_navigation_and_keeps_the_active_drawing_dirty() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = store.entries[0].dir.clone();
    let mut other = paper();
    store.flush(&mut other).unwrap();
    other.run("layer.new.layer", json!({})).unwrap();
    let before = other.session.active().unwrap();
    let (id, path) = (before.doc.id, before.path.clone().unwrap());
    fs::rename(&path, format!("{path}.old")).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(store.open(&mut other, &dir).is_err());
    let after = other.session.active().unwrap();
    assert_eq!(id, after.doc.id);
    assert!(after.is_dirty());
}

#[test]
fn gallery_rejects_paths_outside_the_art_folder() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    let other = tempfile::tempdir().unwrap();
    assert!(store.open(&mut app, other.path()).is_err());
    assert!(store.open(&mut app, &root.path().join("..")).is_err());
    assert!(app.session.active().unwrap().is_dirty());
}

#[test]
fn clean_new_paper_and_repeated_flushes_do_not_fill_the_gallery() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 32, "height": 24, "background": "white"})).unwrap();
    store.flush(&mut app).unwrap();
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    app.run("paint.stroke", json!({"points":[[4,4,1],[18,18,1]], "size":4, "color":"#000000"})).unwrap();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    assert_eq!(store.entries.len(), 1);
    let dir = store.entries[0].dir.clone();
    let first = fs::read(dir.join("meta.json")).unwrap();
    store.flush(&mut app).unwrap();
    assert_eq!(fs::read(dir.join("meta.json")).unwrap(), first);
}

#[test]
fn reopening_the_same_revision_preserves_distinct_backups() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let folder = store.entries[0].dir.clone();
    let first = fs::read(folder.join("art.pcraft")).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    store.flush(&mut app).unwrap();
    for _ in 0..4 {
        app.session.close(0);
        store.open(&mut app, &folder).unwrap();
        let active = app.session.active().unwrap();
        assert_eq!(active.active_layer, active.doc.top_layer());
    }
    assert_eq!(fs::read(folder.join("art.prev-2.pcraft")).unwrap(), first);
}

#[cfg(unix)]
#[test]
fn linked_folders_are_not_gallery_targets() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let link = root.path().join("123");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    fs::write(outside.path().join("art.pcraft"), b"fake").unwrap();
    let mut store = Store::at(root.path().to_owned());
    store.refresh().unwrap();
    assert!(!store.has_art());
    assert!(store.open(&mut paper(), &link).is_err());
}

#[test]
fn before_clear_keeps_the_exact_editable_revision() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    store.before_clear(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = &store.entries[0].dir;
    assert_eq!(fs::read(dir.join("art.pcraft")).unwrap(), fs::read(dir.join("art.prev-1.pcraft")).unwrap());
}

#[test]
fn gallery_renders_real_thumbnail_and_unreadable_entries_do_not_replace_the_current_drawing() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366., 768.))), ..Default::default() }, |ui| {
        super::super::gallery::show(ui, &mut store, &mut Default::default(), false);
    })
    .textures_delta
    .clear();
    assert!(store.entries[0].preview.is_some());
    let id = app.session.active().unwrap().doc.id;
    let broken = root.path().join("111-000");
    fs::create_dir(&broken).unwrap();
    fs::write(broken.join("art.pcraft"), b"invalid").unwrap();
    assert!(store.open(&mut app, &broken).is_err());
    assert_eq!(app.session.active().unwrap().doc.id, id);
}

#[test]
fn valid_backup_without_optional_thumbnail_recovers_on_the_first_open() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    let backup = photocraft_format::save_to_bytes(&app.session.active().unwrap().doc, &Default::default()).unwrap();
    assert!(photocraft_format::read_thumbnail(&backup).unwrap().is_none());
    app.session.close(0);
    let folder = root.path().join("123-000");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("art.pcraft"), b"broken").unwrap();
    fs::write(folder.join("art.prev-1.pcraft"), &backup).unwrap();
    fs::write(folder.join("thumb.png"), b"obsolete").unwrap();
    store.open(&mut app, &folder).unwrap();
    assert_eq!(fs::read(folder.join("art.pcraft")).unwrap(), backup);
    assert!(fs::read(folder.join("thumb.png")).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn gallery_cannot_open_a_second_writer_for_an_adult_tab() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = store.entries[0].dir.clone();
    app.run("layer.new.layer", json!({})).unwrap();
    app.run("file.new", json!({"width": 32, "height": 24, "background": "white"})).unwrap();
    let id = app.session.active().unwrap().doc.id;
    assert!(store.open(&mut app, &dir).is_err());
    assert_eq!(app.session.active().unwrap().doc.id, id);
    assert!(app.session.documents()[0].is_dirty());
    assert_eq!(app.session.documents().len(), 2);
}

#[test]
fn gallery_copy_keeps_the_source_pixels_id_and_path_untouched() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = store.entries[0].dir.clone();
    let original = fs::read(dir.join("art.pcraft")).unwrap();
    let id = app.session.active().unwrap().doc.id;
    let doc = store.snapshot(&dir).unwrap();
    assert_eq!(doc.layers.len(), 2);
    store.duplicate(&mut app, &dir).unwrap();
    assert_ne!(id, app.session.active().unwrap().doc.id);
    assert_eq!(app.session.documents().len(), 1);
    app.run("edit.clear", json!({})).unwrap();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    assert_eq!(store.entries.len(), 2);
    assert_eq!(fs::read(dir.join("art.pcraft")).unwrap(), original);
    assert!(store.snapshot(root.path()).is_err());
    assert!(store.open(&mut app, &dir).unwrap());
    assert!(app.session.active().unwrap().doc.layers[1].surface().unwrap().pixel(12, 12)[3] > 0.);
}

#[test]
fn a_failed_initial_thumbnail_does_not_publish_a_ghost_copy() {
    let root = tempfile::tempdir().unwrap();
    let dir = super::files::allocate(root.path()).unwrap();
    fs::create_dir(dir.join("thumb.png")).unwrap();
    let app = paper();
    let bytes = photocraft_io::export(&app.session.active().unwrap().doc, "art.pcraft", &Default::default()).unwrap().bytes;
    assert!(super::files::publish(&dir, &bytes).is_err());
    assert!(!dir.join("art.pcraft").exists());
    assert!(super::files::list(root.path()).unwrap().is_empty());
}

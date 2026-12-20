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

#[test]
fn rescue_skips_read_denials_and_corruption_without_touching_any_generation() {
    use std::io::ErrorKind;
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::at(tmp.path().to_owned());
    let dir = super::files::allocate(tmp.path()).unwrap();
    let mut app = paper();
    let source = app.session.active().unwrap().doc.clone();
    let good = photocraft_format::save_to_bytes(&source, &Default::default()).unwrap();
    let main = dir.join("art.pcraft");
    let prev = dir.join("art.prev-1.pcraft");
    let backup = dir.join("art.prev-2.pcraft");
    fs::write(&main, b"unreadable").unwrap();
    fs::write(&prev, b"broken").unwrap();
    fs::write(&backup, &good).unwrap();
    let read = |p: &std::path::Path| if p == main { Err(ErrorKind::PermissionDenied.into()) } else { fs::read(p) };
    let unchanged = || {
        assert_eq!(fs::read(&main).unwrap(), b"unreadable");
        assert_eq!(fs::read(&prev).unwrap(), b"broken");
        assert_eq!(fs::read(&backup).unwrap(), good);
    };
    let denied = store.rescue_with(&dir, |_| Err(ErrorKind::PermissionDenied.into()), super::files::publish).unwrap_err();
    assert!(denied.contains("読み取"));
    let broken = store.rescue_with(&dir, |_| Ok(b"broken".to_vec()), super::files::publish).unwrap_err();
    assert!(broken.contains("破損"));
    let full = store
        .rescue_with(&dir, read, |dest, _| {
            fs::write(dest.join("thumb.png"), b"partial")?;
            Err(ErrorKind::StorageFull.into())
        })
        .unwrap_err();
    assert!(full.contains("空き容量"));
    unchanged();
    assert_eq!(super::files::list(tmp.path()).unwrap().len(), 1);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    store.rescue_with(&dir, read, super::files::publish).unwrap();
    unchanged();
    let new = store.entries.iter().find(|e| e.dir != dir).unwrap().dir.clone();
    assert!(new.join("thumb.png").is_file());
    store.open(&mut app, &new).unwrap();
    let recovered = &app.session.active().unwrap().doc;
    assert_ne!(recovered.id, source.id);
    assert_eq!(photocraft_compose::thumbnail(recovered, 64), photocraft_compose::thumbnail(&source, 64));
    unchanged();
}

#[cfg(unix)]
#[test]
fn rescue_ignores_linked_and_out_of_range_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::at(tmp.path().to_owned());
    let dir = super::files::allocate(tmp.path()).unwrap();
    let mut app = paper();
    store.flush(&mut app).unwrap();
    let real = app.session.active().unwrap().path.clone().unwrap();
    let bytes = fs::read(&real).unwrap();
    std::os::unix::fs::symlink(&real, dir.join("art.pcraft")).unwrap();
    fs::write(dir.join("art.prev-4.pcraft"), &bytes).unwrap();
    assert!(store.rescue(&dir).is_err());
    fs::write(dir.join("art.prev-3.pcraft"), &bytes).unwrap();
    store.rescue(&dir).unwrap();
    assert_eq!(fs::read(&real).unwrap(), bytes);
    assert!(dir.join("art.pcraft").is_symlink());
}

#[test]
fn denied_main_requires_a_separate_copy_and_unrelated_drawings_still_open() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    let path = app.session.active().unwrap().path.clone().unwrap();
    let good = fs::read(&path).unwrap();
    let dir = super::files::allocate(root.path()).unwrap();
    let main = dir.join("art.pcraft");
    fs::write(&main, b"unreadable").unwrap();
    fs::write(dir.join("art.prev-1.pcraft"), &good).unwrap();
    let read = |p: &std::path::Path| if p == main { Err(std::io::ErrorKind::PermissionDenied.into()) } else { fs::read(p) };
    assert!(matches!(super::files::latest(&dir, read, false), Err(super::files::Failure::Unreadable)));
    store.rescue_with(&dir, read, super::files::publish).unwrap();
    assert_eq!(fs::read(&main).unwrap(), b"unreadable");
    let mut other = paper();
    assert!(store.open(&mut other, std::path::Path::new(&path).parent().unwrap()).unwrap());
    assert!(other.session.active().unwrap().doc.layers[1].surface().unwrap().pixel(12, 12)[3] > 0.);
}

#[test]
fn duplicating_saved_sheet_does_not_close_the_unsaved_adult_tab() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let source = store.entries[0].dir.clone();
    let original = fs::read(source.join("art.pcraft")).unwrap();
    app.run("edit.clear", json!({})).unwrap();
    let old = app.session.active().unwrap().doc.id;
    app.run("file.new", json!({"width":24,"height":32,"background":"white"})).unwrap();
    store.duplicate(&mut app, &source).unwrap();
    assert_eq!(app.session.documents()[0].doc.id, old);
    assert!(app.session.documents()[0].is_dirty());
    assert_eq!(fs::read(source.join("art.pcraft")).unwrap(), original);
    let new = app.session.active().unwrap().path.clone().unwrap();
    let copy = std::path::Path::new(&new).parent().unwrap();
    assert_ne!(copy, source);
    assert!(store.snapshot(copy).unwrap().layers[1].surface().unwrap().pixel(12, 12)[3] > 0.);
}

mod concurrent;
mod copy;

#[test]
fn names_and_stars_survive_real_saves_without_touching_the_picture() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::at(tmp.path().to_owned());
    let mut app = paper();
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let dir = store.entries[0].dir.clone();
    let original = fs::read(dir.join(super::MAIN)).unwrap();
    let created = store.entries[0].created_ms;
    store.annotate(0, "  海と空  ".into(), true).unwrap();
    assert_eq!(fs::read(dir.join(super::MAIN)).unwrap(), original);
    assert!(store.annotate(0, "a\nb".into(), false).is_err());
    assert!(store.annotate(0, "空".repeat(33), false).is_err());
    super::files::publish(&dir, &original).unwrap();
    store.refresh().unwrap();
    assert_eq!(store.entries[0].title, "海と空");
    assert_eq!(store.entries[0].created_ms, created);
    assert!(store.entries[0].star);
    store.annotate(0, String::new(), false).unwrap();
    store.refresh().unwrap();
    assert!(!store.entries[0].star && store.entries[0].title.is_empty());
}

#[cfg(unix)]
#[test]
fn linked_gallery_or_metadata_do_not_redirect_writes() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = tmp.path().join("art");
    symlink(outside.path(), &root).unwrap();
    assert!(super::files::allocate(&root).is_err());
    assert!(super::files::list(&root).is_err());
    let dir = outside.path().join("123-000");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join(super::MAIN), b"original").unwrap();
    assert!(!super::files::inside(&root, &root.join("123-000")));
    let mut store = Store::at(outside.path().to_owned());
    store.refresh().unwrap();
    symlink(dir.join(super::MAIN), dir.join("meta.json")).unwrap();
    assert!(store.annotate(0, "test".into(), true).is_err());
    assert!(!store.entries[0].star);
    assert_eq!(fs::read(dir.join(super::MAIN)).unwrap(), b"original");
}

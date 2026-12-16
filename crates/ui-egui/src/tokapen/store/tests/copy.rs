use super::{Store, paper};
use crate::PhotocraftApp;
use crate::tokapen::studio::Page;
use serde_json::json;
use std::{fs, io::ErrorKind, path::Path, sync::Arc};

#[test]
fn repeated_copy_confirmation_publishes_once_and_restarts_as_an_independent_sheet() {
    let root = tempfile::tempdir().unwrap();
    let mut app = paper();
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(root.path().to_owned());
    state.resume(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let source = state.store.entries[0].dir.clone();
    let original = fs::read(source.join("art.pcraft")).unwrap();
    let original_id = app.session.active().unwrap().doc.id;
    state.open_copy(source.clone(), app.ctx()).unwrap();
    state.confirm_copy(&mut app).unwrap();
    let copy_id = app.session.active().unwrap().doc.id;
    assert_ne!(original_id, copy_id);
    state.confirm_copy(&mut app).unwrap();
    assert_eq!(app.session.active().unwrap().doc.id, copy_id);
    state.clear_paper(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    drop(state);
    drop(app);
    let mut store = Store::at(root.path().to_owned());
    store.refresh().unwrap();
    assert_eq!(store.entries.len(), 2);
    let copy = store.entries.iter().find(|entry| entry.dir != source).unwrap().dir.clone();
    let mut restarted = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    assert!(store.open(&mut restarted, &copy).unwrap());
    let doc = &restarted.session.active().unwrap().doc;
    assert_eq!(doc.id, copy_id);
    assert_eq!(doc.layers[1].surface().unwrap().pixel(12, 12)[3], 0.);
    assert_eq!(fs::read(source.join("art.pcraft")).unwrap(), original);
    assert!(store.open(&mut restarted, &source).unwrap());
    let doc = &restarted.session.active().unwrap().doc;
    assert_eq!(doc.id, original_id);
    assert!(doc.layers[1].surface().unwrap().pixel(12, 12)[3] > 0.);
}

#[test]
fn delayed_adult_tab_switch_does_not_publish_or_close_private_edits() {
    let root = tempfile::tempdir().unwrap();
    let mut app = paper();
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(root.path().to_owned());
    state.resume(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let source = state.store.entries[0].dir.clone();
    let original = fs::read(source.join("art.pcraft")).unwrap();
    state.open_copy(source.clone(), app.ctx()).unwrap();
    app.run("file.new", json!({"width":24,"height":32,"background":"white"})).unwrap();
    app.run("layer.new.layer", json!({})).unwrap();
    let private = app.session.active().unwrap().doc.clone();
    assert!(state.confirm_copy(&mut app).is_err());
    assert!(state.studio.page == Page::Copy);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    let active = app.session.active().unwrap();
    assert!(active.is_dirty() && active.path.is_none() && Arc::ptr_eq(&active.doc, &private));
    app.session.set_active(0);
    state.confirm_copy(&mut app).unwrap();
    assert_eq!(app.session.documents().len(), 2);
    assert!(app.session.documents().iter().any(|tab| tab.is_dirty() && tab.path.is_none() && Arc::ptr_eq(&tab.doc, &private)));
    assert_eq!(fs::read(source.join("art.pcraft")).unwrap(), original);
}

#[test]
fn failed_copy_removes_only_its_partial_files_and_preserves_the_source_tab_and_history() {
    let root = tempfile::tempdir().unwrap();
    let mut app = paper();
    let mut store = Store::at(root.path().to_owned());
    store.flush(&mut app).unwrap();
    let tab = app.session.active().unwrap();
    let (doc, undo, path) = (tab.doc.clone(), tab.history.past_len(), tab.path.clone().unwrap());
    let source = Path::new(&path).parent().unwrap();
    let original = fs::read(&path).unwrap();
    let result = store.duplicate_with(&mut app, source, |dest, bytes| {
        assert_ne!(dest, source);
        assert!(!bytes.is_empty());
        fs::write(dest.join("thumb.png"), b"synthetic")?;
        fs::write(dest.join("meta.json"), b"synthetic")?;
        Err(ErrorKind::StorageFull.into())
    });
    assert!(result.is_err());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert_eq!(app.session.documents().len(), 1);
    let active = app.session.active().unwrap();
    assert!(Arc::ptr_eq(&active.doc, &doc));
    assert_eq!(active.history.past_len(), undo);
    assert_eq!(active.path.as_deref(), Some(path.as_str()));
    assert_eq!(fs::read(&path).unwrap(), original);
    store.duplicate(&mut app, source).unwrap();
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn failed_copy_confirmation_can_be_cancelled_without_losing_unsaved_ink() {
    let root = tempfile::tempdir().unwrap();
    let mut app = paper();
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(root.path().to_owned());
    state.resume(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let source = state.store.entries[0].dir.clone();
    let main = source.join("art.pcraft");
    let original = fs::read(&main).unwrap();
    let ctx = app.ctx().clone();
    state.open_copy(source.clone(), &ctx).unwrap();
    app.run("paint.stroke", json!({"points":[[33,8,1],[50,24,1]],"size":4,"color":"#000000"})).unwrap();
    let ink = app.session.active().unwrap().doc.clone();
    // Block publication with a directory at the target, even when tests run as a privileged user.
    let saved = source.join("saved-original");
    fs::rename(&main, &saved).unwrap();
    fs::create_dir(&main).unwrap();
    assert!(state.confirm_copy(&mut app).is_err());
    assert!(state.studio.page == Page::Copy);
    state.cancel_child(&mut app, &ctx).unwrap();
    state.confirm_copy(&mut app).unwrap();
    assert!(state.studio.page == Page::Draw);
    let active = app.session.active().unwrap();
    assert!(active.is_dirty() && Arc::ptr_eq(&active.doc, &ink));
    assert_eq!(fs::read(&saved).unwrap(), original);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

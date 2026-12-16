use super::*;
use photocraft_doc::{Color, ColorMode, SampleType};

fn test_photo() -> Document {
    let mut source = Document::with_background("private-source.jpg", Size::new(2, 2), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    source.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
    photo::make_copy(&source, Size::new(8, 4), photo::Mode::Photo).unwrap()
}

#[test]
fn registering_multiple_copies_and_removing_one_preserves_the_other_and_the_original() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("album");
    let source = test_photo();
    let id = files::register(&root, &source).unwrap();
    let next = files::register(&root, &source).unwrap();
    assert_ne!(id, next);
    assert_eq!(files::list(&root).unwrap().len(), 2);
    let paper = files::open(&root, id).unwrap();
    assert_ne!(paper.id, source.id);
    assert_eq!(paper.layers.len(), 2);
    assert_eq!(paper.layers[1].name, "おえかき");
    assert_eq!(paper.layers[1].surface().unwrap().pixel(2, 0)[3], 0.);
    assert_eq!(paper.layers[0].surface().unwrap().pixel(2, 0), [1., 0., 0., 1.]);
    files::remove(&root, id).unwrap();
    assert_eq!(files::list(&root).unwrap(), [next]);
    assert!(files::open(&root, id).is_err());
    assert_ne!(files::open(&root, next).unwrap().id, paper.id);
    assert_eq!(source.layers[0].surface().unwrap().pixel(2, 0), [1., 0., 0., 1.]);
}

#[test]
fn a_broken_copy_does_not_block_others_or_remove_unrelated_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("album");
    let id = files::register(&root, &test_photo()).unwrap();
    let other = files::register(&root, &test_photo()).unwrap();
    let dir = root.join(id.to_string());
    std::fs::write(dir.join("photo.png"), b"bad").unwrap();
    std::fs::write(dir.join("other.txt"), b"keep").unwrap();
    assert!(files::open(&root, id).is_err());
    assert!(files::open(&root, other).is_ok());
    files::remove(&root, id).unwrap();
    assert!(dir.join("other.txt").exists());
    assert!(files::register(std::path::Path::new(""), &test_photo()).is_err());
}

#[cfg(unix)]
#[test]
fn links_cannot_expose_or_remove_files_outside_the_album() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("album");
    let other = tmp.path().join("other");
    let id = files::register(&other, &test_photo()).unwrap();
    std::fs::create_dir(&root).unwrap();
    symlink(other.join(id.to_string()), root.join(id.to_string())).unwrap();
    assert!(files::list(&root).unwrap().is_empty());
    assert!(files::open(&root, id).is_err());
    assert!(files::remove(&root, id).is_err());
    assert!(files::open(&other, id).is_ok());
}

#[test]
fn the_sample_is_local_and_only_the_current_page_uses_textures() {
    let tmp = tempfile::tempdir().unwrap();
    let mut album = Album { root: tmp.path().join("album"), ..Default::default() };
    let ctx = egui::Context::default();
    album.load(&ctx).unwrap();
    assert_eq!(album.previews.len(), 1);
    assert!(album.previews[0].is_some());
    assert!(!album.root.exists());
    let source = test_photo();
    for _ in 0..PAGE + 1 {
        album.register(&source).unwrap();
    }
    album.load(&ctx).unwrap();
    assert_eq!(album.pages(), 2);
    assert_eq!(album.previews.len(), PAGE);
    assert!(album.previews.iter().all(Option::is_some));
    album.change_page(1, &ctx);
    album.load(&ctx).unwrap();
    assert_eq!(album.previews.len(), 1);
    assert!(album.previews[0].is_some());
}

#[test]
fn child_selection_keeps_the_existing_paper_and_paints_on_a_new_layer() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(tmp.path().join("art"));
    state.album.root = tmp.path().join("album");
    state.album.register(&test_photo()).unwrap();
    let id = files::list(&state.album.root).unwrap()[0];
    state.scene = Scene::Album;
    state.choose_photo(&mut app, Some(id)).unwrap();
    let original = app.session.active().unwrap().doc.id;
    state.scene = Scene::Album;
    state.choose_photo(&mut app, Some(id)).unwrap();
    let st = app.session.active().unwrap();
    assert_ne!(st.doc.id, original);
    assert_eq!(st.active_layer, Some(st.doc.layers[1].id));
    assert!(st.path.is_some());
    assert!(matches!(state.scene, Scene::Drawing));
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 2);
    let saved = std::path::Path::new(st.path.as_deref().unwrap()).parent().unwrap().to_owned();
    let photo = photocraft_compose::thumbnail(&st.doc, 256);
    app.run("paint.stroke", serde_json::json!({"points":[[2,1,1],[5,2,1]],"size":3,"color":"#0000ff"})).unwrap();
    assert_ne!(photocraft_compose::thumbnail(&app.session.active().unwrap().doc, 256), photo);
    state.clear_paper(&mut app).unwrap();
    state.store.flush(&mut app).unwrap();
    files::remove(&state.album.root, id).unwrap();
    assert_eq!(photocraft_compose::thumbnail(&state.store.snapshot(&saved).unwrap(), 256), photo);
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 2);
    assert!(saved.join("art.pcraft").is_file());
}

#[test]
fn invalid_and_oversized_album_images_never_create_a_blank_paper() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(tmp.path().join("art"));
    state.album.root = tmp.path().join("album");
    let id = files::register(&state.album.root, &test_photo()).unwrap();
    let path = state.album.root.join(id.to_string()).join("photo.png");
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(b"private-source".len()).any(|s| s == b"private-source"));
    std::fs::write(&path, b"invalid").unwrap();
    assert!(state.choose_photo(&mut app, Some(id)).is_err());
    let wide = Document::with_background("synthetic", Size::new(3509, 8), ColorMode::Rgb, SampleType::U8, Color::BLACK);
    let too_big = files::register(&state.album.root, &wide).unwrap();
    assert!(state.choose_photo(&mut app, Some(too_big)).is_err());
    assert!(app.session.active().is_none());
    state.store.refresh().unwrap();
    assert!(state.store.entries.is_empty());
}

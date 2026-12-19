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
fn the_photo_tab_excludes_samples_and_only_the_current_page_uses_textures() {
    let tmp = tempfile::tempdir().unwrap();
    let mut album = Album { root: tmp.path().join("album"), ..Default::default() };
    let ctx = egui::Context::default();
    album.load(&ctx).unwrap();
    assert!(album.previews.is_empty());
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
    let ctx = egui::Context::default();
    state.album.choice = Some(Choice::new(&ctx, &state.album, Subject::Photo(id), "写真 1".into()).unwrap());
    state.confirm_choice(&mut app, &ctx).unwrap();
    let original = app.session.active().unwrap().doc.id;
    state.scene = Scene::Album;
    let ctx = egui::Context::default();
    state.album.choice = Some(Choice::new(&ctx, &state.album, Subject::Photo(id), "写真 1".into()).unwrap());
    state.confirm_choice(&mut app, &ctx).unwrap();
    let st = app.session.active().unwrap();
    assert_ne!(st.doc.id, original);
    assert_eq!(st.active_layer, Some(st.doc.layers[1].id));
    assert!(st.path.is_some());
    assert!(matches!(state.scene, Scene::Drawing));
    state.store.refresh().unwrap();
    assert_eq!(state.store.entries.len(), 2);
    let saved = std::path::Path::new(st.path.as_deref().unwrap()).parent().unwrap().to_owned();
    let photo = photocraft_compose::thumbnail(&st.doc, 256);
    app.run("paint.stroke", serde_json::json!({"points":[[200,100,1],[500,200,1]],"size":50,"color":"#0000ff"})).unwrap();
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
    assert!(Choice::new(&egui::Context::default(), &state.album, Subject::Photo(id), "写真 1".into()).is_err());
    let wide = Document::with_background("synthetic", Size::new(3509, 8), ColorMode::Rgb, SampleType::U8, Color::BLACK);
    let too_big = files::register(&state.album.root, &wide).unwrap();
    assert!(Choice::new(&egui::Context::default(), &state.album, Subject::Photo(too_big), "写真 2".into()).is_err());
    assert!(app.session.active().is_none());
    state.store.refresh().unwrap();
    assert!(state.store.entries.is_empty());
}

#[test]
fn use_as_paper_rotation_crop_and_tracing_share_a_single_non_destructive_plan() {
    let size = Size::new(160, 110);
    let mut photo = Document::with_background("synthetic", Size::new(40, 80), ColorMode::Rgb, SampleType::U8, Color::BLACK);
    photo.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
    let mut plan = choice::Plan { use_as: Use::Paper, crop: false, turns: 0 };
    let with_margins = plan.render(photo.clone(), size).unwrap();
    assert_eq!(with_margins.layers[0].surface().unwrap().pixel(0, 0), [1.; 4]);
    assert_eq!(with_margins.layers[0].surface().unwrap().pixel(80, 55), [0., 0., 0., 1.]);
    plan.crop = true;
    let cropped = plan.render(photo.clone(), size).unwrap();
    assert_eq!(cropped.layers[0].surface().unwrap().pixel(0, 0), [0., 0., 0., 1.]);
    assert!(cropped.is_background(cropped.layers[0].id));
    assert_eq!(cropped.layers[1].surface().unwrap().pixel(80, 55)[3], 0.);
    plan.crop = false;
    plan.turns = 1;
    for mode in [Use::Sticker, Use::Reference] {
        plan.use_as = mode;
        let rotated = plan.render(photo.clone(), size).unwrap();
        assert_eq!(rotated.size, Size::new(80, 40));
        assert_eq!(rotated.layers[0].surface().unwrap().pixel(79, 0), [1., 0., 0., 1.]);
    }
    plan.use_as = Use::Coloring;
    let line_art = plan.render(photo.clone(), size).unwrap();
    assert!(line_art.is_background(line_art.layers[0].id));
    assert_eq!(line_art.size, size);
    assert_eq!(line_art.layers.len(), 2);
    assert_eq!(photo.layers[0].surface().unwrap().pixel(0, 0), [1., 0., 0., 1.]);
}

#[test]
fn switching_tabs_and_cancelling_from_drawing_restores_the_current_paper() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    let ctx = egui::Context::default();
    state.store = crate::tokapen::store::Store::at(tmp.path().join("art"));
    state.album.root = tmp.path().join("album");
    let id = files::register(&state.album.root, &test_photo()).unwrap();
    let photo = |album: &Album| Choice::new(&ctx, album, Subject::Photo(id), "写真 1".into()).unwrap();
    assert!(photo(&state.album).plan.use_as == Use::Paper);
    state.new_paper(&mut app).unwrap();
    let original = app.session.active().unwrap().doc.id;
    state.browse_photos(&mut app).unwrap();
    assert!(photo(&state.album).plan.use_as == Use::Sticker);
    state.album.choose_background(&ctx, 29).unwrap();
    assert!(state.album.tab == Tab::Backgrounds);
    assert!(state.album.choice.as_ref().unwrap().plan.use_as == Use::Paper);
    state.leave_album();
    assert!(matches!(state.scene, Scene::Drawing));
    assert_eq!(app.session.active().unwrap().doc.id, original);
    state.album.browse(true);
    assert_eq!(state.album.last_background, 29);
    assert!(state.album.choose_background(&ctx, 30).is_err());
    state.browse_photos(&mut app).unwrap();
    let mut guide = photo(&state.album);
    guide.plan.use_as = Use::Reference;
    state.album.choice = Some(guide);
    let before = photocraft_compose::thumbnail(&app.session.active().unwrap().doc, 100);
    state.confirm_choice(&mut app, &ctx).unwrap();
    assert!(matches!(state.studio.page, studio::Page::Collage));
    assert_eq!(app.session.active().unwrap().doc.id, original);
    assert_eq!(photocraft_compose::thumbnail(&app.session.active().unwrap().doc, 100), before);
    state.browse_photos(&mut app).unwrap();
    state.album.choice = Some(photo(&state.album));
    files::remove(&state.album.root, id).unwrap();
    assert!(state.confirm_choice(&mut app, &ctx).is_err());
    assert_eq!(app.session.active().unwrap().doc.id, original);
}

#[test]
fn each_import_button_immediately_opens_one_picker_and_cancels_to_origin() {
    let tmp = tempfile::tempdir().unwrap();
    let service = std::sync::Arc::new(craft::host::ScriptedFiles::held());
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), crate::Services { files: Some(service.clone()), ..Default::default() });
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = crate::tokapen::store::Store::at(tmp.path().join("art"));
    state.album.root = tmp.path().join("album");
    for (n, source) in [Scene::Home, Scene::Album].into_iter().enumerate() {
        let home = matches!(source, Scene::Home);
        state.scene = source;
        let ctx = egui::Context::default();
        let kind = if home { super::Source::Files } else { super::Source::Folder };
        state.request_import(&mut app, &ctx, kind).unwrap();
        assert_eq!(service.requests().len(), n + 1);
        assert_eq!(service.requests()[n].kind, if home { craft::host::PickKind::OpenMany } else { craft::host::PickKind::Folder });
        state.back_to_child(&mut app, &ctx);
        assert_eq!(matches!(state.scene, Scene::Home), home);
        assert!(service.answer(craft::host::Picked::Cancelled).is_none());
        assert!(!state.album.root.exists());
    }
}

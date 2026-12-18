use super::*;
use crate::{Services, tokapen::Scene};
use craft::host::{PickKind, ScriptedFiles};
use photocraft_codecs as codecs;
use std::{fs, sync::atomic::AtomicBool};

fn image_bytes(red: u8, format: codecs::Format) -> Vec<u8> {
    let image = codecs::Image::from_u8(3, 2, codecs::ChannelLayout::Rgb, [red, 60, 20].repeat(6)).unwrap();
    codecs::encode(&image, format, &Default::default()).unwrap()
}

#[test]
fn folder_only_reads_supported_direct_files_and_starts_unchecked() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("input");
    fs::create_dir(&input).unwrap();
    let root = input.as_path();
    let a = image_bytes(36, codecs::Format::Png);
    let b = image_bytes(177, codecs::Format::Jpeg);
    fs::write(root.join("a.png"), &a).unwrap();
    fs::write(root.join("a-copy.PNG"), &a).unwrap();
    fs::write(root.join("b.JPEG"), &b).unwrap();
    fs::write(root.join("wrong.jpg"), &a).unwrap();
    fs::write(root.join("bad.png"), b"bad").unwrap();
    fs::write(root.join("unrelated.txt"), &b).unwrap();
    fs::write(root.join(".hidden.jpg"), &b).unwrap();
    fs::create_dir(root.join("nested")).unwrap();
    fs::write(root.join("nested/inside.jpg"), &b).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("b.JPEG"), root.join("link.jpg")).unwrap();

    let result = load::scan(Source::Folder, vec![root.to_owned()], &AtomicBool::new(false)).unwrap();
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.counts.duplicates, 1);
    assert_eq!(result.counts.unreadable, 2);
    assert!(result.counts.excluded >= 3);
    let mut import = Import::default();
    import.review(result, &egui::Context::default());
    assert_eq!(import.selected(), 0);
    assert!(!root.join("album").exists());
    assert_eq!(fs::read(root.join("a.png")).unwrap(), a);
}

#[test]
fn over_limit_hidden_and_empty_inputs_never_enter_review() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("input");
    fs::create_dir(&input).unwrap();
    let src = input.join("large.jpg");
    fs::File::create(&src).unwrap().set_len((40 << 20) + 1).unwrap();
    let stop = AtomicBool::new(false);
    let result = load::scan(Source::Files, vec![src, tmp.path().join(".hidden.png")], &stop).unwrap();
    assert!(result.items.is_empty());
    assert_eq!(result.counts.excluded, 2);
    let bytes = image_bytes(99, codecs::Format::Png);
    let paths = (0..52)
        .map(|i| {
            let path = tmp.path().join(format!("{i}.png"));
            fs::write(&path, &bytes).unwrap();
            path
        })
        .collect();
    let result = load::scan(Source::Files, paths, &stop).unwrap();
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.counts.duplicates, 49);
    assert_eq!(result.counts.excluded, 2);
    assert!(load::scan(Source::Folder, vec![input], &AtomicBool::new(true)).is_err());
}

#[test]
fn only_checked_previews_survive_and_retry_cannot_duplicate_photos() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("album");
    let paths: Vec<_> = (0..4)
        .map(|i| {
            let path = tmp.path().join(format!("private-{i}.png"));
            fs::write(&path, image_bytes(40 * i, codecs::Format::Png)).unwrap();
            path
        })
        .collect();
    let ctx = egui::Context::default();
    let result = load::scan(Source::Files, paths.clone(), &AtomicBool::new(false)).unwrap();
    let mut import = Import::default();
    import.review(result, &ctx);
    for i in [0, 1, 3] {
        import.rows[i].selected = true;
    }
    // Do not follow a replacement after the adult saw a preview.
    fs::write(&paths[1], image_bytes(220, codecs::Format::Png)).unwrap();
    import.confirm();
    assert_eq!(import.queue.len(), 3);
    assert!(import.rows.is_empty());
    let mut ids = Vec::new();
    for row in &import.queue {
        let packet = load::prepare(&row.source, 32, 22).unwrap();
        assert!(!packet.exists_in(&root).unwrap());
        let id = packet.publish(&root).unwrap();
        assert!(packet.exists_in(&root).unwrap());
        let entry = root.join(id.to_string());
        assert_eq!(fs::read_dir(&entry).unwrap().count(), 2);
        let bytes = fs::read(entry.join("photo.png")).unwrap();
        assert!(!bytes.windows(b"private-".len()).any(|b| b == b"private-"));
        let paper = files::open(&root, id).unwrap();
        assert_eq!(paper.layers.len(), 2);
        let pixel = paper.layers[0].surface().unwrap().pixel(1, 1);
        ids.push((pixel[0] * 255.).round() as u8);
    }
    assert_eq!(ids, [0, 40, 120]);
    assert_eq!(files::list(&root).unwrap().len(), 3);
}

#[test]
fn desktop_picker_cancel_and_late_answers_never_cross_adult_sessions() {
    let service = Arc::new(ScriptedFiles::held());
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Services { files: Some(service.clone()), ..Default::default() });
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.scene = Scene::Adult { last_input: 0. };
    app.child_canvas = false;
    state.adult_menu.open_import();
    let import = state.adult_menu.import.as_mut().unwrap();
    import.pick(&mut app, Source::Files);
    assert_eq!(service.requests()[0].kind, PickKind::OpenMany);
    service.answer(Picked::Cancelled).unwrap();
    app.poll_file_dialog();
    assert!(import.picker.take().unwrap().1.recv().is_err());
    import.pick(&mut app, Source::Folder);
    assert_eq!(service.requests()[1].kind, PickKind::Folder);
    assert!(state.adult_menu.cancel_import(&mut app));
    state.adult_menu.open_import();
    assert!(service.answer(Picked::Paths(vec![PathBuf::from("/not-an-album")])).is_none());
    app.poll_file_dialog();
    let fresh = state.adult_menu.import.as_ref().unwrap();
    assert!(fresh.picker.is_none() && fresh.rows.is_empty());
}

#[test]
fn portrait_jpeg_is_upright_and_retains_no_metadata_in_either_copy() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("rotated.jpg");
    let mut bytes = image_bytes(99, codecs::Format::Jpeg);
    // EXIF little endian TIFF, orientation tag 6 = rotate clockwise by 90 degrees.
    let exif = b"\xff\xe1\0\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    bytes.splice(2..2, exif.iter().copied());
    fs::write(&path, &bytes).unwrap();
    let review = load::scan(Source::Files, vec![path], &AtomicBool::new(false)).unwrap();
    let (source, image) = &review.items[0];
    assert!(image.size[0] < image.size[1]);
    let folder = temp.path().join("album");
    let id = load::prepare(source, 36, 24).unwrap().publish(&folder).unwrap();
    for part in ["photo.png", "thumb.png"] {
        let saved = fs::read(folder.join(id.to_string()).join(part)).unwrap();
        assert!(!saved.windows(4).any(|word| word == b"Exif" || word == b"eXIf"));
    }
}

#[test]
fn failed_rows_are_the_only_retry_candidates_and_cancellation_keeps_finished_copies() {
    let temp = tempfile::tempdir().unwrap();
    let mut album = Album::default();
    album.root = temp.path().join("album");
    let paths = (1..=3)
        .map(|red| {
            let path = temp.path().join(format!("{red}.png"));
            fs::write(&path, image_bytes(red, codecs::Format::Png)).unwrap();
            path
        })
        .collect();
    let review = load::scan(Source::Files, paths, &AtomicBool::new(false)).unwrap();
    let mut import = Import::default();
    import.review(review, &egui::Context::default());
    for row in &mut import.rows {
        row.selected = true;
    }
    import.confirm();
    let first = load::prepare(&import.queue[0].source, 32, 22).unwrap();
    import.finish_one(&mut album, Ok(Some(first)));
    import.finish_one(&mut album, Err(io::ErrorKind::PermissionDenied.into()));
    import.finish_one(&mut album, Ok(None));
    assert_eq!((import.counts.added, import.counts.duplicates, import.selected()), (1, 1, 1));
    import.confirm();
    assert_eq!(import.queue.len(), 1);
    assert_eq!(import.queue[0].number, 2);
    import.stop_processing();
    assert!(!import.busy() && import.rows.is_empty());
    assert_eq!(files::list(&album.root).unwrap().len(), 1);
}

#[test]
fn selecting_twenty_files_and_timing_out_keeps_adult_history_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..20)
        .map(|i| {
            let path = temp.path().join(format!("candidate-{i}.png"));
            fs::write(&path, image_bytes(i, codecs::Format::Png)).unwrap();
            path
        })
        .collect();
    let service = Arc::new(ScriptedFiles::held());
    let mut session = photocraft_engine::Session::new();
    session.edit_prefs(|p| {
        p.file_handling.recent_files = vec!["prior-document.pcraft".into()];
        p.file_handling.recent_opened.insert("prior-document.pcraft".into(), 321);
    });
    let mut app = PhotocraftApp::new(session, Services { files: Some(service.clone()), ..Default::default() });
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.album.root = temp.path().join("album");
    state.store = crate::tokapen::store::Store::at(temp.path().join("art"));
    let history = app.session.prefs().file_handling.clone();
    let unchanged = |app: &PhotocraftApp| {
        assert_eq!(app.session.prefs().file_handling.recent_files, history.recent_files);
        assert_eq!(app.session.prefs().file_handling.recent_opened, history.recent_opened);
    };
    state.scene = Scene::Adult { last_input: 0. };
    app.child_canvas = false;
    state.adult_menu.open_import();
    let import = state.adult_menu.import.as_mut().unwrap();
    let ctx = egui::Context::default();
    import.pick(&mut app, Source::Files);
    service.answer(Picked::Paths(paths.clone())).unwrap();
    app.poll_file_dialog();
    import.poll_picker(&state.photo_worker);
    unchanged(&app);
    let batch = import.scan.take().unwrap().join().unwrap().unwrap();
    import.review(batch, &ctx);
    assert_eq!((import.rows.len(), import.selected()), (20, 0));
    unchanged(&app);
    import.stop_processing();
    assert!(import.rows.is_empty());
    unchanged(&app);
    import.pick(&mut app, Source::Files);
    assert!(state.adult_expired(3600.));
    state.scene = Scene::Returning;
    state.back_to_child(&mut app, &ctx);
    assert!(app.child_canvas && matches!(state.scene, Scene::Album));
    assert!(service.answer(Picked::Paths(paths)).is_none());
    assert!(state.adult_menu.import.is_none());
    assert!(!state.album.root.exists());
    unchanged(&app);
}

#[test]
fn all_eight_exif_orientations_and_transparent_pixels_are_flattened_before_review() {
    use image::{DynamicImage, Rgba, RgbaImage};
    let mut pixels = Vec::new();
    for y in 0..16 {
        for x in 0..24 {
            pixels.extend_from_slice(&[10 * x, 15 * y, 32]);
        }
    }
    let jpeg = codecs::Image::from_u8(24, 16, codecs::ChannelLayout::Rgb, pixels).unwrap();
    let bytes = codecs::encode(&jpeg, codecs::Format::Jpeg, &Default::default()).unwrap();
    let decode = |data: &[u8]| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("album");
        let id = load::prepare(data, 30, 30).unwrap().publish(&root).unwrap();
        let bytes = fs::read(root.join(id.to_string()).join("photo.png")).unwrap();
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap().into_rgba8()
    };
    let clear = DynamicImage::ImageRgba8(decode(&bytes));
    for orientation in 1..=8 {
        let mut tagged = bytes.clone();
        let mut exif = *b"\xff\xe1\0\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x01\0\0\0\0\0\0\0";
        exif[28] = orientation;
        tagged.splice(2..2, exif);
        let expected = match orientation {
            1 => clear.clone(),
            2 => clear.fliph(),
            3 => clear.rotate180(),
            4 => clear.flipv(),
            5 => clear.rotate90().fliph(),
            6 => clear.rotate90(),
            7 => clear.rotate90().flipv(),
            _ => clear.rotate270(),
        };
        let actual = decode(&tagged);
        assert_eq!(actual, expected.into_rgba8(), "orientation {orientation}");
    }
    let png = codecs::Image::from_u8(3, 2, codecs::ChannelLayout::Rgba, [30, 40, 50, 0].repeat(6)).unwrap();
    let bytes = codecs::encode(&png, codecs::Format::Png, &Default::default()).unwrap();
    assert_eq!(decode(&bytes), RgbaImage::from_pixel(3, 2, Rgba([255; 4])));
}

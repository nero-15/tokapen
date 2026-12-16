use super::*;
use files::publish;
use photocraft_doc::{ColorMode, Layer, SampleType, Size};

fn drawing() -> Document {
    let mut doc = Document::new("private-name", Size::new(96, 48), ColorMode::Rgb, SampleType::U8);
    let mut layer = Layer::raster("line", doc.pixel_format());
    let paint = layer.surface_mut().unwrap();
    for y in 0..48 {
        for x in 0..48 {
            paint.write_pixel(x, y, &[1., 0., 0., 1.]);
        }
    }
    doc.layers.push(layer);
    let mut hidden = Layer::raster("hidden-name", doc.pixel_format());
    hidden.visible = false;
    hidden.surface_mut().unwrap().write_pixel(72, 24, &[0., 0., 1., 1.]);
    doc.layers.push(hidden);
    doc
}

#[test]
fn visible_pixels_only_round_trip_each_copy_with_white_paper() {
    let original = drawing();
    for kind in [Kind::Png, Kind::Jpeg, Kind::Pdf] {
        let encoded = encode(render(&original).unwrap(), kind).unwrap();
        for name in ["private-name", "hidden-name"] {
            assert!(!encoded.windows(name.len()).any(|w| w == name.as_bytes()));
        }
        let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
        let imported = photocraft_io::import_with_options(&format!("test.{}", kind.ext()), &encoded, &options).unwrap().document;
        let (w, h) = (imported.size.width, imported.size.height);
        if kind == Kind::Pdf {
            assert_eq!(imported.artboards().len(), 1);
            assert!(w.abs_diff(842) <= 1 && h.abs_diff(595) <= 1, "{w}x{h}");
        } else {
            assert_eq!((w, h), (96, 48));
        }
        let pixels = photocraft_compose::flatten(&imported);
        let sample = |x, y| pixels.px[(y * w + x) as usize];
        let red = sample(w / 4, h / 2);
        assert!(red[0] > 0.9 && red[1] < 0.1 && red[2] < 0.1 && red[3] > 0.9, "{kind:?}: {red:?}");
        assert!(sample(w * 3 / 4, h / 2).iter().all(|&v| v > 0.9));
        if kind == Kind::Pdf {
            // The reader may leave unmarked PDF paper transparent. Evaluate on white.
            let margin = sample(w / 4, 2);
            assert!(margin[..3].iter().all(|&v| (1. - v) * margin[3] < 0.1));
        }
    }
    assert!(!original.layers[1].visible);
    assert_eq!(original.layers[0].surface().unwrap().pixel(72, 24)[3], 0.);
}

#[test]
fn repeated_names_do_not_replace_a_previous_copy_or_the_original() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("exports");
    let first = publish(&dir, Kind::Png, "20261014-120000", b"first").unwrap();
    let second = publish(&dir, Kind::Png, "20261014-120000", b"second").unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read(dir.join(first)).unwrap(), b"first");
    assert_eq!(std::fs::read(dir.join(second)).unwrap(), b"second");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    assert!(publish(Path::new("relative"), Kind::Pdf, "20261014-120000", b"invalid").is_err());
}

#[cfg(unix)]
#[test]
fn linked_export_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let link = root.path().join("exports");
    std::os::unix::fs::symlink(target.path(), &link).unwrap();
    assert!(publish(&link, Kind::Jpeg, "20261014-120000", b"x").is_err());
    assert_eq!(std::fs::read_dir(target.path()).unwrap().count(), 0);
}

fn wait(exporter: &mut Exporter) {
    let start = std::time::Instant::now();
    while matches!(exporter.phase, Phase::Preparing(_) | Phase::Writing(..)) {
        assert!(start.elapsed().as_secs() < 15);
        std::thread::yield_now();
        exporter.poll();
    }
}

#[test]
fn cancel_retry_and_double_click_do_not_touch_the_active_tab_or_undo_history() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("exports");
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.session.add_document(drawing(), None);
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let st = app.session.active().unwrap();
    let (before, revision, undo) = (st.doc.clone(), st.revision, st.history.can_undo());
    let ctx = app.ctx().clone();
    let mut exporter = Exporter::default();
    exporter.open(&app, &ctx).unwrap();
    wait(&mut exporter);
    assert!(matches!(exporter.phase, Phase::Ready(_)));
    exporter.back();
    exporter.confirm(&dir);
    assert!(!exporter.is_open());
    assert!(!dir.exists());

    exporter.open_doc(Arc::new(drawing()), &ctx).unwrap();
    wait(&mut exporter);
    let bad = root.path().join("blocked");
    std::fs::write(&bad, b"existing").unwrap();
    exporter.confirm(&bad);
    wait(&mut exporter);
    assert!(matches!(&exporter.phase, Phase::Ready(p) if p.retry == Some(FAILED)));
    assert_eq!(std::fs::read(&bad).unwrap(), b"existing");
    exporter.confirm(&dir);
    exporter.confirm(&dir);
    exporter.back();
    assert!(exporter.busy());
    wait(&mut exporter);
    assert!(matches!(exporter.phase, Phase::Result(Ok(_))));
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
    exporter.back();
    let st = app.session.active().unwrap();
    assert!(Arc::ptr_eq(&before, &st.doc));
    assert_eq!((st.revision, st.history.can_undo()), (revision, undo));
    assert!(st.path.is_none());
}

#[test]
fn empty_paper_is_not_exported_and_portrait_fits_without_cropping() {
    let doc = Document::new("empty", Size::new(32, 16), ColorMode::Rgb, SampleType::U8);
    assert!(render(&doc).is_err());
    let (x, y, w, h) = image::fit(300, 600);
    assert!((x * 2. + w - image::A4.0).abs() < 0.01);
    assert!(x > 0. && y.abs() < 0.01 && (h - image::A4.1).abs() < 0.01 && (w * 2. - h).abs() < 0.01);
}

#[test]
fn pdf_round_trip_keeps_four_edges_and_thin_ink_on_a_transparent_portrait() {
    let mut source = Document::new("private-name", Size::new(64, 96), ColorMode::Rgb, SampleType::U8);
    let mut layer = Layer::raster("photograph", source.pixel_format());
    for (x, y) in [(0, 0), (0, 90), (58, 0), (58, 90)] {
        for j in y..y + 6 {
            for i in x..x + 6 {
                layer.surface_mut().unwrap().write_pixel(i, j, &[1., 0., 0., 1.]);
            }
        }
    }
    source.layers.push(layer);
    let mut ink = Layer::raster("ink", source.pixel_format());
    for i in 0..64 {
        ink.surface_mut().unwrap().write_pixel(i, 48, &[0., 0., 1., 1.]);
    }
    source.layers.push(ink);
    let bytes = encode(render(&source).unwrap(), Kind::Pdf).unwrap();
    let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
    let doc = photocraft_io::import_with_options("sample.pdf", &bytes, &options).unwrap().document;
    let pixels = photocraft_compose::flatten(&doc);
    let (w, h) = (doc.size.width, doc.size.height);
    let sample = |x: f32, y: f32| {
        let px = (w as f32 / 2. + (x - 32.) * h as f32 / 96.) as u32;
        pixels.px[((y * h as f32 / 96.) as u32 * w + px) as usize]
    };
    for x in [3., 61.] {
        for y in [3., 93.] {
            let p = sample(x, y);
            assert!(p[0] > 0.9 && p[1] < 0.1 && p[2] < 0.1);
        }
    }
    let blue = sample(32., 48.5);
    assert!(blue[2] > 0.8 && blue[0] < 0.5, "{blue:?}");
    assert!(sample(32., 24.).iter().all(|&v| v > 0.9));
}

#[test]
fn delayed_full_disk_keeps_snapshot_for_a_single_retry_without_private_metadata() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    let timeout = Duration::from_secs(15);
    for kind in [Kind::Png, Kind::Jpeg, Kind::Pdf] {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("exports");
        let first = publish(&dir, kind, "20000101-000000", b"previous").unwrap();
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        let mut doc = drawing();
        doc.metadata.exif = Some(Arc::new(b"Exif\0\0GPS-private-marker".to_vec()));
        doc.metadata.xmp = Some("<xmp>private-location</xmp>".into());
        doc.metadata.text.push(("Author".into(), "synthetic-author".into()));
        doc.layers[0].xmp = Some("synthetic-layer".into());
        app.session.add_document(doc, Some("synthetic-path/photo.png".into()));
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        let source = app.session.active().unwrap();
        let original = source.doc.clone();
        let history = (source.revision, source.history.past_len(), source.history.can_redo());
        let mut exporter = Exporter::default();
        exporter.open(&app, app.ctx()).unwrap();
        wait(&mut exporter);
        let Phase::Ready(p) = &mut exporter.phase else { panic!("missing preview") };
        p.kind = kind;
        let preview = p.image.clone();
        let (started, blocked) = channel();
        let (resume, waiting) = channel();
        exporter.confirm_with(&dir, move |path, bytes| {
            started.send((path.to_owned(), bytes.to_vec())).unwrap();
            waiting.recv_timeout(timeout).unwrap();
            Err(photocraft_format::PublishNewError { published: false, error: std::io::ErrorKind::StorageFull.into() })
        });
        let (path, attempt) = blocked.recv_timeout(timeout).unwrap();
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert!(!path.exists());
        for _ in 0..3 {
            exporter.confirm(&dir);
            exporter.back();
            exporter.poll();
            assert!(exporter.busy());
        }
        resume.send(()).unwrap();
        wait(&mut exporter);
        assert!(matches!(&exporter.phase, Phase::Ready(p) if p.retry == Some(files::FULL) && p.kind == kind && Arc::ptr_eq(&preview, &p.image)));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        exporter.confirm(&dir);
        exporter.confirm(&dir);
        wait(&mut exporter);
        let Phase::Result(Ok(name)) = &exporter.phase else { panic!("missing result") };
        let bytes = std::fs::read(dir.join(name)).unwrap();
        assert_eq!(bytes.len(), attempt.len());
        assert!(bytes == attempt);
        assert_eq!(std::fs::read(dir.join(first)).unwrap(), b"previous");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        for marker in ["private-name", "hidden-name", "GPS-private-marker", "private-location", "synthetic-path", "synthetic-author", "synthetic-layer"] {
            assert!(!bytes.windows(marker.len()).any(|s| s == marker.as_bytes()));
        }
        let decoded = photocraft_io::import_with_options(name, &bytes, &photocraft_io::ImportOptions { pdf_dpi: 36., ..Default::default() }).unwrap().document;
        assert!(decoded.metadata.exif.is_none());
        assert!(decoded.metadata.xmp.is_none());
        exporter.back();
        let now = app.session.active().unwrap();
        assert!(Arc::ptr_eq(&original, &now.doc));
        assert_eq!(now.path.as_deref(), Some("synthetic-path/photo.png"));
        assert_eq!(history, (now.revision, now.history.past_len(), now.history.can_redo()));
    }
}

#[test]
fn failure_after_publication_never_offers_retry_or_creates_a_second_file() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("exports");
    let mut exporter = Exporter::default();
    exporter.open_doc(Arc::new(drawing()), &Context::default()).unwrap();
    wait(&mut exporter);
    exporter.confirm_with(&dir, |path, bytes| {
        photocraft_format::write_export_noreplace(path, bytes)?;
        Err(photocraft_format::PublishNewError { published: true, error: std::io::ErrorKind::StorageFull.into() })
    });
    wait(&mut exporter);
    assert!(matches!(exporter.phase, Phase::Result(Err(files::CHECK))));
    exporter.confirm(&dir);
    assert!(!exporter.busy());
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
}

#[test]
fn concurrent_destination_winner_is_preserved_and_quota_failure_does_not_publish() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("exports");
    let mut tries = 0;
    let result = files::publish_with(&dir, Kind::Png, "20000101-000000", b"synthetic", |path, bytes| {
        tries += 1;
        if tries == 1 {
            photocraft_format::write_export_noreplace(path, b"winner")?;
            return photocraft_format::write_export_noreplace(path, bytes);
        }
        Err(photocraft_format::PublishNewError { published: false, error: std::io::ErrorKind::QuotaExceeded.into() })
    });
    assert_eq!(tries, 2);
    assert_eq!(result, Err(files::FULL));
    assert_eq!(std::fs::read(dir.join("tokapen-20000101-000000-001.png")).unwrap(), b"winner");
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
}

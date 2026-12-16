use super::*;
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
    assert!(matches!(&exporter.phase,Phase::Ready(p) if p.retry));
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

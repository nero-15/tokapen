use super::*;
use files::publish;
use photocraft_doc::{ColorMode, Layer, SampleType, Size};

pub(super) fn drawing() -> Document {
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
fn letter_stamp_on_photo_survives_reopen_and_png_and_pdf_export() {
    use crate::tokapen::{letters, photo, store::Store};
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, pos2};

    let root = tempfile::tempdir().unwrap();
    let mut store = Store::at(root.path().join("art"));
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    let doc = photo::make_copy(&drawing(), Size::new(384, 192), photo::Mode::Photo).unwrap();
    let photo = render(&doc).unwrap();
    let ink = doc.layers[1].id;
    app.session.add_document(doc, None);
    app.run("layer.select", serde_json::json!({"layer": ink.0})).unwrap();
    let ctx = app.ctx().clone();
    crate::theme::install_fonts(&ctx);
    let paper = Rect::from_min_size(Pos2::ZERO, vec2(384., 192.));
    let pos = pos2(96., 96.);
    let press = Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Default::default() };
    for event in [Event::PointerMoved(pos), press] {
        let input = RawInput { screen_rect: Some(paper), events: vec![event], ..Default::default() };
        ctx.run_ui(input, |ui| letters::paint(&mut app, ui, paper, 'R', [0, 0, 255], 1).unwrap()).textures_delta.clear();
    }

    let expected = render(&app.session.active().unwrap().doc).unwrap();
    let blue = |p: &[u8]| p[2] > 127 && p[0] < 128;
    let mark: Vec<_> = expected.data.chunks_exact(3).map(blue).collect();
    let area = mark.iter().filter(|&&b| b).count();
    assert!(area > 0 && mark.iter().enumerate().all(|(i, &b)| !b || i % 384 < 192));
    store.flush(&mut app).unwrap();
    store.refresh().unwrap();
    let mut saved = store.snapshot(&store.entries[0].dir).unwrap();
    assert!(render(&saved).unwrap().data == expected.data);
    for kind in [Kind::Png, Kind::Pdf] {
        let bytes = encode(render(&saved).unwrap(), kind).unwrap();
        let options = photocraft_io::ImportOptions { pdf_dpi: 144., ..Default::default() };
        let imported = photocraft_io::import_with_options(&format!("stamp.{}", kind.ext()), &bytes, &options).unwrap().document;
        let copy = render(&imported).unwrap();
        if kind == Kind::Png {
            assert_eq!((copy.width, copy.height), (384, 192));
            assert!(copy.data == expected.data);
            continue;
        }
        // Compare every source pixel at its centre on A4. Allow antialiasing at the letter outline.
        let (x, y, w, h) = image::fit(384, 192);
        let mut changed = 0;
        for (i, &painted) in mark.iter().enumerate() {
            let px = (2. * (x + ((i % 384) as f64 + 0.5) * w / 384.)) as usize;
            let py = (2. * (y + ((i / 384) as f64 + 0.5) * h / 192.)) as usize;
            let offset = 3 * (py * copy.width as usize + px);
            changed += usize::from(blue(&copy.data[offset..offset + 3]) != painted);
        }
        assert!(changed * 5 < area, "{changed} mask differences for {area} ink pixels");
    }
    saved.layers[1].visible = false;
    assert!(render(&saved).unwrap().data == photo.data);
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

#[test]
fn sizes_and_crop_are_explicit_and_do_not_stretch() {
    let src = render(&drawing()).unwrap();
    let mut plan = Plan::new(src.width, src.height);
    assert_eq!(plan.size, [96, 48]);
    plan.size = [48, 48];
    assert_eq!(plan.content(), [0, 12, 48, 24]);
    let letterboxed = image::resize(&src, &plan).unwrap();
    assert_eq!(&letterboxed.data[..3], &[255; 3]);
    plan.crop = Some(Area::fit(plan.source, plan.size));
    assert_eq!(plan.crop, Some(Area { x: 24, y: 0, w: 48, h: 48 }));
    plan.crop.as_mut().unwrap().x = 48;
    let right = image::resize(&src, &plan).unwrap();
    assert!(right.data.iter().all(|v| *v == 255));
    plan.crop.as_mut().unwrap().x = 0;
    let left = image::resize(&src, &plan).unwrap();
    assert!(left.data.chunks_exact(3).all(|p| p == [255, 0, 0]));
    assert_eq!(src.data, render(&drawing()).unwrap().data);
    plan.crop.as_mut().unwrap().x = 49;
    assert!(image::resize(&src, &plan).is_err());
    plan.reset();
    assert_eq!(plan.crop, None);
    for invalid in [[0, 12], [1, 0], [7016, 4960], [u32::MAX, u32::MAX], [1, 16000000]] {
        plan.size = invalid;
        assert!(image::resize(&src, &plan).is_err());
    }
    let mut a4 = Plan::new(3508, 2480);
    a4.scale(1, 2);
    assert_eq!(a4.size, [1754, 1240]);
    a4.change_side(0, 1080);
    assert_eq!(a4.size, [1080, 764]);
}

#[test]
fn trim_a_single_pixel_and_resize_an_odd_portrait() {
    let mut plan = Plan::new(96, 48);
    plan.crop = Some(Area { x: 47, y: 47, w: 1, h: 1 });
    plan.size = [7, 9];
    let result = image::resize(&render(&drawing()).unwrap(), &plan).unwrap();
    assert_eq!((result.width, result.height, result.data.len()), (7, 9, 189));
    assert_eq!(&result.data[3 * 31..3 * 32], &[255, 0, 0]);
    for paper in [Paper::A4, Paper::A5, Paper::Postcard] {
        let (w, h) = paper.mm(true);
        assert!(w < h);
        let (x, y, rw, rh) = image::place(77, 15, (w, h), 5.);
        assert!((rw / rh - 77. / 15.).abs() < 1e-8);
        assert!(x >= 4.99 && y >= 4.99);
    }
}

#[test]
fn white_ink_stays_opaque_in_sticker_exports() {
    let mut original = drawing();
    original.layers[0].name = crate::tokapen::paper::LINE.into();
    original.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 1., 1., 1.]);
    let sheet = image::sticker(&original).unwrap();
    assert_eq!(sheet.channels, 4);
    assert_eq!(&sheet.data[..4], &[255; 4]);
    assert_eq!(&sheet.data[64 * 4..65 * 4], &[0; 4]);
    for kind in [Kind::Png, Kind::WebP, Kind::Tiff] {
        let encoded = encode(sheet.clone(), kind).unwrap();
        let decoded = photocraft_codecs::decode(&encoded).unwrap().convert(photocraft_codecs::ChannelLayout::Rgba, photocraft_codecs::SampleType::U8);
        assert_eq!((decoded.width(), decoded.height()), (96, 48));
        assert_eq!(&decoded.data()[..4], &[255; 4]);
        assert_eq!(decoded.data()[64 * 4 + 3], 0);
    }
}

#[test]
fn file_names_are_single_components_and_existing_files_survive() {
    for bad in ["..", "../x", "a/b", r"a\b", "NUL", "com1.txt", "aux", "x.", "a:stream", "\u{202e}xy"] {
        assert!(!files::valid_name(bad), "{bad}");
    }
    let dir = tempfile::tempdir().unwrap();
    let mut write = photocraft_format::write_export_noreplace;
    for (i, expected) in ["くじら.png", "くじら-001.png"].into_iter().enumerate() {
        let name = files::write_copy(dir.path(), Kind::Png, "くじら", &[i as u8], || Ok(()), &mut write).unwrap();
        assert_eq!(name, expected);
        assert_eq!(std::fs::read(dir.path().join(expected)).unwrap(), [i as u8]);
    }
}

#[test]
fn even_a_tiny_original_pays_for_resampling_and_the_output_buffer() {
    let mut p = Plan::for_document(&drawing()).unwrap();
    let original = p.scratch_bytes();
    p.preset([4000, 4000]);
    assert!(p.validate().is_ok());
    assert!(p.scratch_bytes() >= original + 16_000_000 * 8);
    p.preset([4000, 4001]);
    assert_eq!(p.validate(), Err(plan::LIMIT));
    let mut large = Plan::new(3508, 2480);
    large.scale(2, 1);
    assert_eq!(large.validate(), Err(plan::LIMIT));
    let wide = Document::new("", Size::new(16384, 1), ColorMode::Rgb, SampleType::U8);
    assert!(Plan::for_document(&wide).is_err());
}

#[test]
fn each_handle_keeps_the_opposite_corner_and_clamps_to_an_odd_canvas() {
    let src = [17, 11];
    let origin = Area { x: 2, y: 1, w: 11, h: 7 };
    for corner in 0..4 {
        let anchor = |a: Area| (if matches!(corner, 0 | 3) { a.x + a.w } else { a.x }, if matches!(corner, 0 | 1) { a.y + a.h } else { a.y });
        for delta in [-99, -1, 1, 99] {
            for ratio in [None, Some([4, 3])] {
                let area = view::adjust(origin, Some(corner), src, delta, -delta, ratio);
                assert!(area.valid(src));
                assert_eq!(anchor(area), anchor(origin));
            }
        }
    }
    let moved = view::adjust(origin, None, src, 99, 99, None);
    assert_eq!((moved.x, moved.y), (6, 4));
    let mut plan = Plan::new(17, 11);
    plan.crop = Some(Area { x: 11, y: 2, w: 4, h: 6 });
    plan.size = [800, 1200];
    plan.ratio = Some([2, 3]);
    plan.flip();
    assert_eq!(plan.size, [1200, 800]);
    assert_eq!(plan.crop, Some(Area { x: 10, y: 3, w: 6, h: 4 }));
    assert_eq!(plan.ratio, Some([3, 2]));
}

#[test]
fn flat_tiff_contains_only_the_visible_image_and_no_location_or_layer_tags() {
    let mut original = drawing();
    let marker = "synthetic-gps-private";
    original.metadata.exif = Some(Arc::new(marker.as_bytes().to_vec()));
    original.metadata.xmp = Some(Arc::from(format!("<exif:GPSLatitude>{marker}</exif:GPSLatitude>")));
    original.metadata.psd_resources.push((1036, "preview".into(), Arc::new(marker.as_bytes().to_vec())));
    let bytes = encode(render(&original).unwrap(), Kind::Tiff).unwrap();
    for forbidden in [marker, "private-name", "hidden-name"] {
        assert!(!bytes.windows(forbidden.len()).any(|w| w == forbidden.as_bytes()));
    }
    let decoded = ::image::load_from_memory_with_format(&bytes, ::image::ImageFormat::Tiff).unwrap().to_rgb8();
    assert_eq!(decoded.dimensions(), (96, 48));
    assert_eq!(decoded.get_pixel(1, 1).0, [255, 0, 0]);
    assert_eq!(decoded.get_pixel(72, 24).0, [255; 3]);
    let le = match &bytes[..2] {
        b"II" => true,
        b"MM" => false,
        _ => panic!("not a TIFF"),
    };
    let short = |i: usize| {
        let b = bytes[i..i + 2].try_into().unwrap();
        if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }
    };
    let long = |i: usize| {
        let b = bytes[i..i + 4].try_into().unwrap();
        if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
    };
    assert_eq!(short(2), 42);
    let off = long(4) as usize;
    let n = short(off) as usize;
    for i in 0..n {
        let tag = short(off + 2 + i * 12);
        assert!(!matches!(tag, 37724 | 34377 | 34665 | 34853 | 700 | 330), "private tag {tag}");
    }
    assert_eq!(long(off + 2 + n * 12), 0, "single image only");
}

#[test]
fn print_fallback_opens_only_the_pdf_preview_and_preserves_the_editor() {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.session.add_document(drawing(), None);
    let before = app.session.active().unwrap().doc.clone();
    let mut exporter = Exporter::default();
    exporter.open_pdf(&app, app.ctx()).unwrap();
    wait(&mut exporter);
    assert!(matches!(&exporter.phase,Phase::Ready(p) if p.kind==Kind::Pdf && !p.choosing));
    assert!(!exporter.busy());
    exporter.back();
    assert!(!exporter.is_open());
    assert!(Arc::ptr_eq(&before, &app.session.active().unwrap().doc));
}

#[test]
fn a_white_only_stroke_on_white_paper_is_still_a_sticker() {
    let mut doc = Document::new("", Size::new(5, 7), ColorMode::Rgb, SampleType::U8);
    let mut layer = Layer::raster(crate::tokapen::paper::LINE, doc.pixel_format());
    layer.surface_mut().unwrap().write_pixel(4, 6, &[1.; 4]);
    doc.layers.push(layer);
    let preview = Preview::new(&doc, &Context::default()).unwrap();
    assert!(preview.plan.transparent);
    let sticker = preview.layers().0;
    assert_eq!(&sticker.data[..4], &[0; 4]);
    assert_eq!(&sticker.data[34 * 4..], &[255; 4]);
}

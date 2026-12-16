use super::art::*;
use super::*;

fn pattern() -> Raster {
    let mut image = white(120, 80);
    for (x, y, color) in [(0, 0, [255, 0, 0]), (119, 0, [0, 255, 0]), (0, 79, [0, 0, 255]), (119, 79, [0, 0, 0])] {
        dot(&mut image, x, y, 3, color);
    }
    image
}

#[test]
fn frame_keeps_all_corners_and_source_pixels() {
    let original = pattern();
    for border in [Border::White, Border::Flowers, Border::None] {
        let framed = frame(&original, border);
        for color in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [0, 0, 0]] {
            assert!(framed.data.chunks_exact(3).any(|p| p == color));
        }
        assert_eq!(original.data, pattern().data);
    }
}

#[test]
fn tent_card_opposite_faces_are_upright_after_folding() {
    let mut front = white(120, 80);
    let mut back = white(120, 80);
    dot(&mut front, 60, 10, 8, [255, 0, 0]);
    dot(&mut back, 60, 10, 8, [0, 0, 255]);
    let sheet = card(&front, &back, false);
    let (w, h) = (sheet.width as usize, sheet.height as usize);
    for (y, rgb) in [(h * 3 / 8, [0, 0, 255]), (h * 5 / 8, [255, 0, 0])] {
        assert!(sheet.data[3 * y * w..3 * (y + 1) * w].chunks_exact(3).any(|p| p == rgb));
    }
    assert_ne!(sheet.data, card(&front, &back, true).data);
}

#[test]
fn safe_ids_cannot_escape_and_workspace_survives_restart() {
    for key in ["..", "1/2", "123../", "", "/tmp", "13", "123-4-5"] {
        assert!(!valid_id(key));
    }
    assert!(valid_id("123-000"));
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("book");
    let mut project = Project::default();
    project.shelf.push("123-000".into());
    project.pages.push(Page::new("123-000"));
    files::save(&root, &project).unwrap();
    let reopened = files::load(&root).unwrap();
    assert_eq!(project, reopened);
    project.shelf.push("../adult".into());
    assert!(files::save(&root, &project).is_err());
    assert_eq!(files::load(&root).unwrap(), reopened);
}

fn project_paths(root: &std::path::Path) -> Paths {
    Paths { root: root.join("tokapenData/book"), art: root.join("art"), out: root.join("exports") }
}

fn colored(paths: &Paths, id: &str, rgb: [u8; 3]) -> Page {
    let mut image = white(96, 48);
    for pixel in image.data.chunks_exact_mut(3) {
        pixel.copy_from_slice(&rgb);
    }
    let mut page = Page::new(id);
    page.copy = Some(files::store_image(&paths.root, &image).unwrap());
    page
}

#[test]
fn book_pdf_round_trip_observes_cover_order_and_abort_leaves_previous_pdf_alone() {
    let root = tempfile::tempdir().unwrap();
    let paths = project_paths(root.path());
    let red = colored(&paths, "1-000", [255, 0, 0]);
    let blue = colored(&paths, "2-000", [0, 0, 255]);
    let mut book = Book::default();
    book.project.pages = vec![red.clone(), blue.clone()];
    book.move_to(&paths, 1, 0).unwrap();
    assert_eq!(files::load(&paths.root).unwrap().pages, [blue.clone(), red.clone()]);
    let stopped = AtomicBool::new(false);
    let name = files::publish(&paths, &book.project.pages, &stopped).unwrap();
    let path = paths.out.join(name);
    let pdf = std::fs::read(&path).unwrap();
    let options = photocraft_io::ImportOptions { pdf_dpi: 36., ..Default::default() };
    let doc = photocraft_io::import_with_options("book.pdf", &pdf, &options).unwrap().document;
    assert_eq!(doc.artboards().len(), 2);
    let raster = photocraft_compose::flatten(&doc);
    let w = doc.size.width as usize;
    let sample = |x: usize| raster.px[(doc.size.height as usize / 2) * w + x];
    assert!(sample(w / 4)[2] > 0.95 && sample(w / 4)[0] < 0.05);
    assert!(sample(w * 3 / 4)[0] > 0.95 && sample(w * 3 / 4)[2] < 0.05);
    assert!(files::publish(&paths, &[blue, Page::new("99-001")], &stopped).is_err());
    stopped.store(true, Ordering::Release);
    assert!(files::publish(&paths, &[red], &stopped).is_err());
    assert_eq!(std::fs::read_dir(&paths.out).unwrap().count(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), pdf);
}

#[test]
fn duplicated_frames_are_independent_and_shelf_removal_preserves_art() {
    use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};
    let root = tempfile::tempdir().unwrap();
    let paths = project_paths(root.path());
    let source = paths.art.join("123-000");
    std::fs::create_dir_all(&source).unwrap();
    let doc = Document::with_background("private", Size::new(64, 32), ColorMode::Rgb, SampleType::U8, Color::BLACK);
    let bytes = photocraft_io::export(&doc, "art.pcraft", &Default::default()).unwrap().bytes;
    std::fs::write(source.join("art.pcraft"), &bytes).unwrap();
    let mut book = Book { tab: Tab::Movie, ..Default::default() };
    book.add(&paths, "123-000").unwrap();
    assert_eq!(book.len(), 2);
    assert_eq!(book.index, 1);
    let blue = colored(&paths, "123-000", [0, 0, 255]);
    book.change(&paths, blue.clone()).unwrap();
    assert_ne!(book.pages()[0].copy, book.pages()[1].copy);
    book.move_to(&paths, 1, 0).unwrap();
    book.remove(&paths).unwrap();
    book.undo(&paths).unwrap();
    assert_eq!(files::load(&paths.root).unwrap().slides[0], blue);
    book.tab = Tab::Shelf;
    book.add(&paths, "123-000").unwrap();
    assert!(book.add(&paths, "123-000").is_err());
    book.remove(&paths).unwrap();
    assert!(files::load(&paths.root).unwrap().shelf.is_empty());
    assert_eq!(std::fs::read(source.join("art.pcraft")).unwrap(), bytes);
}

#[test]
fn escape_dismisses_one_book_action_without_losing_the_undo_stack() {
    let temp = tempfile::tempdir().unwrap();
    let paths = project_paths(temp.path());
    let mut book = Book::default();
    book.project.pages = vec![Page::new("1-000"), Page::new("2-000")];
    let original = book.project.clone();
    book.move_to(&paths, 1, 0).unwrap();
    let ctx = Context::default();
    for typing in [true, false] {
        book.edit = Some(edit::Editor::new(&ctx, pattern(), typing, false, None));
        assert!(!book.cancel());
        assert!(book.edit.is_none());
    }
    book.confirm = true;
    assert!(!book.cancel());
    assert!(!book.confirm);
    book.picking = true;
    assert!(!book.cancel());
    assert!(!book.picking);
    book.fullscreen = true;
    assert!(!book.cancel());
    assert!(!book.fullscreen);
    book.undo(&paths).unwrap();
    assert_eq!(book.project, original);
    assert!(book.cancel());
}

#[test]
fn offline_shelf_keeps_order_and_can_remove_a_broken_source_after_restart() {
    use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};
    let root = tempfile::tempdir().unwrap();
    let paths = project_paths(root.path());
    let mut book = Book { tab: Tab::Shelf, ..Default::default() };
    let mut doc = Document::with_background("private", Size::new(32, 16), ColorMode::Rgb, SampleType::U8, Color::BLACK);
    for id in ["121-001", "121-002"] {
        let source = paths.art.join(id);
        std::fs::create_dir_all(&source).unwrap();
        let bytes = photocraft_format::save_to_bytes(&doc, &Default::default()).unwrap();
        std::fs::write(source.join("art.pcraft"), bytes).unwrap();
        book.add(&paths, id).unwrap();
    }
    book.move_to(&paths, 1, 0).unwrap();
    let mut loaded = Book { project: files::load(&paths.root).unwrap(), tab: Tab::Shelf, ..Default::default() };
    assert_eq!(loaded.project.shelf, ["121-002", "121-001"]);
    doc.layers[0].surface_mut().unwrap().write_pixel(0, 0, &[1., 0., 0., 1.]);
    std::fs::write(paths.art.join("121-001/art.pcraft"), photocraft_format::save_to_bytes(&doc, &Default::default()).unwrap()).unwrap();
    std::fs::write(paths.art.join("121-002/art.pcraft"), b"broken").unwrap();
    assert!(paths.front(&Page::new("121-002")).is_err());
    loaded.index = 0;
    loaded.remove(&paths).unwrap();
    let shelf = files::load(&paths.root).unwrap().shelf;
    assert_eq!(shelf, ["121-001"]);
    assert_eq!(&paths.front(&Page::new(&shelf[0])).unwrap().data[..3], &[255, 0, 0]);
}

#[test]
fn a_decorated_page_keeps_art_inside_the_border_in_png_and_a4_pdf() {
    use crate::tokapen::export::{Kind, image};
    let mut original = white(120, 80);
    for pixel in original.data.chunks_exact_mut(3) {
        pixel.copy_from_slice(&[0, 0, 0]);
    }
    for border in [Border::White, Border::Flowers] {
        let framed = frame(&original, border);
        for (kind, filename) in [(Kind::Png, "frame.png"), (Kind::Pdf, "frame.pdf")] {
            let bytes = image::encode(framed.clone(), kind).unwrap();
            let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
            let doc = photocraft_io::import_with_options(filename, &bytes, &options).unwrap().document;
            let (w, h) = (doc.size.width, doc.size.height);
            let row = photocraft_compose::flatten(&doc);
            let black = |x: u32| {
                let p = row.px[(h / 2 * w + x) as usize];
                p[3] > 0.9 && p[..3].iter().all(|&v| v < 0.15)
            };
            let start = (0..w).find(|&x| black(x)).unwrap();
            let end = (0..w).rfind(|&x| black(x)).unwrap();
            assert!(black(w / 2) && start > 0 && end < w - 1);
            assert!(start.abs_diff(w - 1 - end) <= w / 25 + 2);
        }
        assert!(original.data.iter().all(|&v| v == 0));
    }
}

#[test]
fn tent_card_keeps_all_eight_corners_in_the_folded_preview_and_reopened_a4_pdf() {
    use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let paths = project_paths(root.path());
    let source = paths.art.join("123-456");
    fs::create_dir_all(&source).unwrap();
    // Nine output pixels per source pixel. Four different marks on each
    // face distinguish rotation from a reflection or a swapped panel.
    let mut front = white(374, 122);
    let mut back = white(374, 122);
    let marks = [
        (0, 0, [255, 0, 0], [0, 255, 255]),
        (373, 0, [0, 255, 0], [255, 0, 255]),
        (0, 121, [0, 0, 255], [255, 255, 0]),
        (373, 121, [0, 0, 0], [128, 128, 128]),
    ];
    for (x, y, a, b) in marks {
        dot(&mut front, x, y, 10, a);
        dot(&mut back, x, y, 10, b);
    }
    let mut doc = Document::with_background("synthetic", Size::new(374, 122), ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let rgba: Vec<u8> = front.data.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    let bounds = doc.bounds();
    doc.layers[0].surface_mut().unwrap().try_write_interleaved(bounds, &rgba).unwrap();
    let original = photocraft_format::save_to_bytes(&doc, &Default::default()).unwrap();
    fs::write(source.join("art.pcraft"), &original).unwrap();
    let mut page = Page::new("123-456");
    page.card = true;
    page.back = Some(files::store_image(&paths.root, &back).unwrap());
    let at = |sheet: &Raster, x: usize, y: usize| -> [u8; 3] {
        let p = 3 * (y * sheet.width as usize + x);
        sheet.data[p..p + 3].try_into().unwrap()
    };
    let plain = paths.render(&page).unwrap();
    assert_eq!((plain.width, plain.height), (3508, 2480));
    assert!((0..3508).all(|x| at(&plain, x, 1240) == [255; 3]));
    drop(plain);
    page.fold = true;
    files::save(&paths.root, &Project { pages: vec![page.clone()], ..Default::default() }).unwrap();
    let mut book = Book { project: files::load(&paths.root).unwrap(), folded: true, ..Default::default() };
    let sheet = paths.render(&book.current().unwrap()).unwrap();
    assert_eq!(at(&sheet, 80, 1240), [107, 122, 139]);
    for (x, y, a, b) in marks {
        let x = if x == 0 { 71 } else { 3436 };
        let y = if y == 0 { 1311 } else { 2408 };
        assert_eq!(at(&sheet, x, y), a);
        assert_eq!(at(&sheet, 3507 - x, 2479 - y), b);
    }
    for y in [70, 1169, 1310, 2409] {
        assert!((0..3508).all(|x| at(&sheet, x, y) == [255; 3]));
    }
    assert!((0..2480).all(|y| at(&sheet, 69, y) == [255; 3] && at(&sheet, 3438, y) == [255; 3]));

    // Inspect the actual folded preview's texture coordinates, including
    // the left/right reversal required for the back face of the tent.
    let ctx = Context::default();
    let preview = texture(&ctx, &sheet);
    drop(sheet);
    let tag = preview.id();
    book.preview = Some(preview);
    let mut store = Store::at(paths.art.clone());
    let mut exporter = Exporter::default();
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 700.))), ..Default::default() }, |ui| {
        assert!(!book.ui(ui, &paths, &mut store, &mut exporter, None, true).unwrap());
    });
    output.textures_delta.clear();
    let faces: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == tag => Some(&mesh.vertices),
            _ => None,
        })
        .collect();
    assert_eq!(faces.len(), 2);
    for (face, uv) in faces.iter().zip([[(0., 0.5), (1., 0.5), (0., 1.), (1., 1.)], [(1., 0.5), (0., 0.5), (1., 0.), (0., 0.)]]) {
        assert_eq!(face.len(), 4);
        for (v, (x, y)) in face.iter().zip(uv) {
            assert_eq!(v.uv, egui::pos2(x, y));
        }
    }
    assert!(!book.cancel() && !book.folded);
    book.confirm = true;
    assert!(!book.cancel() && !book.confirm);
    assert!(files::publish(&paths, &book.project.pages, &AtomicBool::new(true)).is_err());
    assert!(!paths.out.exists());
    assert_eq!(fs::read(source.join("art.pcraft")).unwrap(), original);
    assert_eq!(files::load(&paths.root).unwrap(), book.project);
    assert_eq!(paths.back(&page).unwrap().data, back.data);

    let filename = files::publish(&paths, &book.project.pages, &AtomicBool::new(false)).unwrap();
    let bytes = fs::read(paths.out.join(filename)).unwrap();
    let opts = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
    let pdf = photocraft_io::import_with_options("card.pdf", &bytes, &opts).unwrap().document;
    let (w, h) = (pdf.size.width as usize, pdf.size.height as usize);
    assert!(w.abs_diff(842) <= 1 && h.abs_diff(595) <= 1);
    let image = photocraft_compose::flatten(&pdf);
    for (x, y, a, b) in marks {
        let x = if x == 0 { 25 } else { w - 26 };
        let y = if y == 0 { h / 2 + 25 } else { h - 26 };
        for (u, v, color) in [(x, y, a), (w - 1 - x, h - 1 - y, b)] {
            let sample = image.px[v * w + u];
            assert!(
                sample[..3].iter().zip(color).all(|(&actual, expected)| (actual - expected as f32 / 255.).abs() < 0.1),
                "{u},{v} {sample:?}, expected {color:?}"
            );
        }
    }
}

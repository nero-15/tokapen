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

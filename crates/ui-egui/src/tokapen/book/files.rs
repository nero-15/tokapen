//! Artwork IDs only. Nothing in the saved project can name an arbitrary path.
use super::super::{export, store::Store};
use super::{
    FAILED, Page, Project, ResultOf,
    art::{self, Raster},
    valid_id,
};
use photocraft_codecs as codecs;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone)]
pub(super) struct Paths {
    pub root: PathBuf,
    pub art: PathBuf,
    #[cfg(test)]
    pub out: PathBuf,
}

fn private_dir(dir: &Path) -> ResultOf<()> {
    let parent = dir.parent().ok_or(FAILED)?;
    if !dir.is_absolute() {
        return Err(FAILED);
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(true).create(parent).map_err(|_| FAILED)?;
    if !parent.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(FAILED);
    }
    builder.create(dir).map_err(|_| FAILED)?;
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir())
        || dir.canonicalize().map_err(|_| FAILED)?.parent() != Some(parent.canonicalize().map_err(|_| FAILED)?.as_path())
    {
        return Err(FAILED);
    }
    Ok(())
}

fn read(path: &Path, limit: u64) -> ResultOf<Vec<u8>> {
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(FAILED);
    }
    photocraft_format::read_file_limited(path, limit).map_err(|_| FAILED)
}

pub(super) fn load(dir: &Path) -> ResultOf<Project> {
    private_dir(dir)?;
    let path = dir.join("shelf.json");
    if matches!(path.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
        return Ok(Project::default());
    }
    let state: Project = serde_json::from_slice(&read(&path, 256 * 1024)?).map_err(|_| FAILED)?;
    if !state.valid() {
        return Err(FAILED);
    }
    Ok(state)
}

pub(super) fn save(dir: &Path, state: &Project) -> ResultOf<()> {
    if !state.valid() {
        return Err(FAILED);
    }
    private_dir(dir)?;
    let bytes = serde_json::to_vec(state).map_err(|_| FAILED)?;
    photocraft_format::atomic_write_no_follow(&dir.join("shelf.json"), &bytes).map_err(|_| FAILED)
}

fn asset(dir: &Path, key: &str) -> ResultOf<PathBuf> {
    if !valid_id(key) {
        return Err(FAILED);
    }
    Ok(dir.join(format!("{key}.png")))
}

pub(super) fn store_image(dir: &Path, image: &Raster) -> ResultOf<String> {
    private_dir(dir)?;
    let bytes = export::image::encode(image.clone(), export::Kind::Png)?;
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_| FAILED)?.as_nanos();
    for n in 0..1000 {
        let key = format!("{time}-{n:03}");
        match photocraft_format::write_export_noreplace(&asset(dir, &key)?, &bytes) {
            Ok(()) => return Ok(key),
            Err(e) if !e.published && e.error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(FAILED),
        }
    }
    Err(FAILED)
}

impl Paths {
    fn image(&self, key: &str) -> ResultOf<Raster> {
        private_dir(&self.root)?;
        let bytes = read(&asset(&self.root, key)?, 64 << 20)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(FAILED);
        }
        let options = codecs::DecodeOptions {
            limits: codecs::Limits { max_width: 8192, max_height: 8192, max_pixels: 16_000_000, max_alloc: 256 << 20 },
            ..Default::default()
        };
        let img = codecs::decode_with(&bytes, &options).map_err(|_| FAILED)?.convert(codecs::ChannelLayout::Rgb, codecs::SampleType::U8);
        Ok(Raster { width: img.width(), height: img.height(), channels: 3, icc: None, data: img.data().to_vec() })
    }
    pub fn front(&self, page: &Page) -> ResultOf<Raster> {
        if let Some(key) = &page.copy {
            return self.image(key);
        }
        if !valid_id(&page.source) || !self.art.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(FAILED);
        }
        let doc = Store::at(self.art.clone()).snapshot(&self.art.join(&page.source)).map_err(|_| FAILED)?;
        if doc.size.width.max(doc.size.height) > 8192 {
            return Err(FAILED);
        }
        export::image::render(&doc)
    }
    pub fn back(&self, page: &Page) -> ResultOf<Raster> {
        if let Some(id) = &page.back { self.image(id) } else { Ok(art::white(1683, 549)) }
    }
    pub fn render(&self, page: &Page) -> ResultOf<Raster> {
        let front = art::frame(&self.front(page)?, page.border);
        if page.card { Ok(art::card(&front, &self.back(page)?, page.fold)) } else { Ok(front) }
    }
}

pub(super) fn pdf(paths: &Paths, pages: &[Page], cancel: &AtomicBool) -> ResultOf<Vec<u8>> {
    use craft_pdf::write_raster::print::{Limits, PdfInfo, RgbaSheet, write_rgba_sheets_with_limits};
    let sheets = pages.iter().map(|page| {
        if cancel.load(Ordering::Acquire) {
            return Err(String::from(FAILED));
        }
        let src = paths.render(page)?;
        let page = if (src.width, src.height) == (3508, 2480) { src } else { art::sheet(&src) };
        let mut rgba = Vec::with_capacity(page.data.len() / 3 * 4);
        for rgb in page.data.chunks_exact(3) {
            rgba.extend_from_slice(rgb);
            rgba.push(255);
        }
        let (w, h) = export::image::A4;
        Ok(RgbaSheet { size_points: [w, h], size_pixels: [page.width, page.height], rgba })
    });
    let limits = Limits { input_bytes: 192 << 20, output_bytes: 192 << 20 };
    write_rgba_sheets_with_limits(sheets, false, &PdfInfo::default(), limits).map_err(|_| FAILED)
}

#[cfg(test)]
pub(super) fn publish(paths: &Paths, pages: &[Page], cancel: &AtomicBool) -> ResultOf<String> {
    if pages.is_empty() {
        return Err(FAILED);
    }
    let bytes = pdf(paths, pages, cancel)?;
    if cancel.load(Ordering::Acquire) {
        return Err(FAILED);
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    export::files::publish(&paths.out, export::Kind::Pdf, &stamp, &bytes)
}

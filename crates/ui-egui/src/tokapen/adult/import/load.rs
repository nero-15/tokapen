//! Adult-only local photo review. Hold a bounded snapshot, not a path, so a
//! file changed after preview cannot silently replace what the adult approved.
use super::{Source, files};
use image::{DynamicImage, RgbaImage, imageops};
use photocraft_codecs::{self as codecs, ChannelLayout, Format};
use std::{
    collections::HashSet,
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const ITEM_BYTES: u64 = 40 << 20;
const REVIEW_BYTES: u64 = 256 << 20;
const MAX_ITEMS: usize = 50;
const MAX_PIXELS: u64 = 40_000_000;

pub(super) type Snapshot = Arc<Vec<u8>>;

#[derive(Default)]
pub(super) struct Counts {
    pub added: usize,
    pub duplicates: usize,
    pub unreadable: usize,
    pub excluded: usize,
    pub limited: usize,
}

#[derive(Default)]
pub(super) struct Batch {
    pub counts: Counts,
    pub items: Vec<(Snapshot, egui::ColorImage)>,
}

pub(super) fn visible(path: &Path, meta: &fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    if std::os::macos::fs::MetadataExt::st_flags(meta) & 0x8000 != 0 {
        return false; // UF_HIDDEN
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Hidden, system or reparse point (including junctions).
        if meta.file_attributes() & (0x2 | 0x4 | 0x400) != 0 {
            return false;
        }
    }
    !meta.is_symlink() && path.file_name().is_some_and(|s| !s.as_encoded_bytes().starts_with(b"."))
}

fn check_folder(dir: &Path) -> io::Result<fs::Metadata> {
    let meta = dir.symlink_metadata()?;
    if dir.is_absolute() && meta.is_dir() && visible(dir, &meta) { Ok(meta) } else { Err(ErrorKind::InvalidInput.into()) }
}

fn bytes_format(bytes: &[u8]) -> io::Result<Format> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(Format::Png)
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok(Format::Jpeg)
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

fn image(bytes: &[u8]) -> io::Result<DynamicImage> {
    let options = codecs::DecodeOptions {
        keep_orientation: false, // Decode the eight EXIF orientations before dropping metadata.
        limits: codecs::Limits { max_width: 40_000, max_height: 40_000, max_pixels: MAX_PIXELS, max_alloc: 512 << 20 },
    };
    let decoded = codecs::decode_as_with(bytes_format(bytes)?, bytes, &options).map_err(|_| ErrorKind::InvalidData)?;
    let rgba = decoded.convert(ChannelLayout::Rgba, codecs::SampleType::U8);
    drop(decoded);
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut pixels = rgba.into_data();
    // The child sees an opaque paper. Never export the RGB of hidden transparent pixels.
    for pixel in pixels.chunks_exact_mut(4) {
        let a = u16::from(pixel[3]);
        if a != 255 {
            for c in &mut pixel[..3] {
                *c = (255 - ((255 - u16::from(*c)) * a + 127) / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    Ok(DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, pixels).ok_or(ErrorKind::InvalidData)?))
}

pub(super) fn prepare(source: &[u8], w: u32, h: u32) -> io::Result<files::Prepared> {
    // Keep the aspect ratio. White margins belong to the new paper, not to
    // the source used by rotate, crop, sticker placement or tracing.
    let image = image(source)?;
    let image = if image.width() > w || image.height() > h { image.resize(w, h, imageops::FilterType::Triangle) } else { image };
    files::Prepared::from_paper(image.into_rgba8())
}

#[derive(Default)]
struct Review {
    batch: Batch,
    seen: HashSet<Snapshot>,
    attempts: usize,
    used: u64,
}

impl Review {
    fn inspect(&mut self, path: &Path, folder: Option<&fs::Metadata>) -> io::Result<()> {
        let counts = &mut self.batch.counts;
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if !path.is_absolute() || path.file_name().is_none_or(|n| n.as_encoded_bytes().starts_with(b".")) || !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
            counts.excluded += 1;
            return Ok(());
        }
        let metadata = path.symlink_metadata()?;
        if !visible(path, &metadata) || !metadata.is_file() {
            counts.excluded += 1;
            return Ok(());
        }
        if self.attempts >= MAX_ITEMS || metadata.len() > ITEM_BYTES.min(REVIEW_BYTES - self.used) {
            counts.excluded += 1;
            counts.limited += 1;
            return Ok(());
        }
        self.attempts += 1;
        let source = Arc::new(super::read::snapshot(path, folder, &metadata, ITEM_BYTES.min(REVIEW_BYTES - self.used))?);
        // A duplicate or malformed candidate still consumes the read budget.
        self.used += source.len() as u64;
        if matches!(bytes_format(&source)?, Format::Png) != (ext == "png") {
            return Err(ErrorKind::InvalidData.into());
        }
        if self.seen.contains(&source) {
            counts.duplicates += 1;
            return Ok(());
        }
        let thumbnail = image(&source)?.thumbnail(320, 226).into_rgba8();
        let size = [thumbnail.width() as usize, thumbnail.height() as usize];
        let preview = egui::ColorImage::from_rgba_unmultiplied(size, thumbnail.as_raw());
        self.seen.insert(Arc::clone(&source));
        self.batch.items.push((source, preview));
        Ok(())
    }
}

pub(super) fn scan(source: Source, paths: Vec<PathBuf>, cancel: &AtomicBool) -> io::Result<Batch> {
    let mut review = Review::default();
    let mut check = |entry: io::Result<PathBuf>, folder: Option<&fs::Metadata>| -> io::Result<()> {
        if cancel.load(Ordering::Relaxed) {
            return Err(ErrorKind::Interrupted.into());
        }
        if entry.and_then(|path| review.inspect(&path, folder)).is_err() {
            review.batch.counts.unreadable += 1;
        }
        Ok(())
    };
    match source {
        Source::Folder => {
            let [dir] = paths.as_slice() else { return Err(ErrorKind::InvalidInput.into()) };
            let parent = check_folder(dir)?;
            for entry in fs::read_dir(dir)? {
                check(entry.map(|e| e.path()), Some(&parent))?;
            }
        }
        Source::Files => {
            for path in paths {
                check(Ok(path), None)?;
            }
        }
    }
    Ok(review.batch)
}

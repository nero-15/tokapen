//! Only the flattened preview and a small thumbnail belong here. Never store
//! an adult path, file bytes, edit history or EXIF in the child's album.
use photocraft_codecs::{self as codecs, ChannelLayout, Image};
use photocraft_doc::{Color, ColorMode, Document, Layer, SampleType, Size};
use photocraft_format::{atomic_write_no_follow, read_file_limited};
use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};

fn directory(path: &Path) -> bool {
    path.is_absolute() && path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn check(root: &Path, dir: &Path) -> io::Result<()> {
    if directory(root) && directory(dir) && dir.canonicalize()?.parent() == Some(root.canonicalize()?.as_path()) {
        Ok(())
    } else {
        Err(ErrorKind::InvalidInput.into())
    }
}

pub(crate) fn list(root: &Path) -> io::Result<Vec<u128>> {
    if !root.is_absolute() {
        return Err(ErrorKind::InvalidInput.into());
    }
    if !root.try_exists()? {
        return Ok(Vec::new());
    }
    if !directory(root) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut ids = Vec::new();
    for entry in fs::read_dir(root)?.flatten() {
        let Some(id) = entry.file_name().to_str().and_then(|s| s.parse::<u128>().ok()) else { continue };
        if entry.path() == root.join(id.to_string())
            && check(root, &entry.path()).is_ok()
            && entry.path().join("photo.png").symlink_metadata().is_ok_and(|m| m.is_file())
        {
            ids.push(id);
        }
    }
    ids.sort_unstable_by(|a, b| b.cmp(a));
    Ok(ids)
}

fn png(w: u32, h: u32, pixels: Vec<u8>) -> io::Result<Vec<u8>> {
    let image = Image::from_u8(w, h, ChannelLayout::Rgba, pixels).map_err(|_| ErrorKind::InvalidData)?;
    codecs::encode(&image, codecs::Format::Png, &Default::default()).map_err(|_| ErrorKind::InvalidData.into())
}

pub(crate) fn register(root: &Path, doc: &Document) -> io::Result<u128> {
    let surface = doc.layers.first().and_then(Layer::surface).ok_or(ErrorKind::InvalidData)?;
    let pixels = surface.try_to_interleaved(doc.bounds()).map_err(|_| ErrorKind::InvalidData)?;
    let bytes = png(doc.size.width, doc.size.height, pixels)?;
    let thumb = photocraft_compose::thumbnail(doc, 320);
    let preview = png(thumb.width, thumb.height, thumb.pixels)?;
    Prepared { bytes, preview }.publish(root)
}

/// The only payload allowed past an adult's selection. A worker can prepare it
/// off-thread but cannot publish after its owning screen has gone away.
pub(in crate::tokapen) struct Prepared {
    bytes: Vec<u8>,
    preview: Vec<u8>,
}

impl Prepared {
    pub(in crate::tokapen) fn from_paper(paper: image::RgbaImage) -> io::Result<Self> {
        let (w, h) = paper.dimensions();
        if !(1..=3508).contains(&w) || !(1..=2480).contains(&h) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let thumb = image::DynamicImage::ImageRgba8(paper);
        let mini = thumb.thumbnail(320, 320).into_rgba8();
        let preview = png(mini.width(), mini.height(), mini.into_raw())?;
        let bytes = png(w, h, thumb.into_rgba8().into_raw())?;
        Ok(Self { bytes, preview })
    }

    // A thumbnail is a cheap shortlist, never proof that two photos are equal.
    pub(in crate::tokapen) fn exists_in(&self, root: &Path) -> io::Result<bool> {
        let matches = |path: &Path, expected: &[u8]| {
            let size = expected.len() as u64;
            path.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() == size) && read_file_limited(path, size).is_ok_and(|bytes| bytes == expected)
        };
        Ok(list(root)?.into_iter().any(|id| {
            let dir = root.join(id.to_string());
            matches(&dir.join("thumb.png"), &self.preview) && matches(&dir.join("photo.png"), &self.bytes)
        }))
    }

    pub(in crate::tokapen) fn publish(&self, root: &Path) -> io::Result<u128> {
        if self.bytes.len() > 40 << 20 || self.preview.len() > 1 << 20 {
            return Err(ErrorKind::InvalidData.into());
        }
        write_pair(root, &self.bytes, &self.preview)
    }
}

fn write_pair(root: &Path, bytes: &[u8], preview: &[u8]) -> io::Result<u128> {
    if !root.is_absolute() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(true).create(root)?;
    if !directory(root) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    for id in now..now + 1000 {
        let dir = root.join(id.to_string());
        match fs::create_dir(&dir) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            result => result?,
        }
        check(root, &dir)?;
        // Publish the full photo last. An interrupted write cannot create a selectable tile.
        let thumb = dir.join("thumb.png");
        if let Err(e) = atomic_write_no_follow(&thumb, preview).and_then(|_| atomic_write_no_follow(&dir.join("photo.png"), bytes)) {
            let _ = fs::remove_file(&thumb);
            let _ = fs::remove_dir(&dir);
            return Err(e);
        }
        return Ok(id);
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn decode(root: &Path, id: u128, thumb: bool) -> io::Result<Image> {
    let dir = root.join(id.to_string());
    check(root, &dir)?;
    let (name, w, h, limit) = if thumb { ("thumb.png", 320, 320, 1 << 20) } else { ("photo.png", 3508, 2480, 40 << 20) };
    let path = dir.join(name);
    if !path.symlink_metadata()?.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    let bytes = read_file_limited(&path, limit)?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(ErrorKind::InvalidData.into());
    }
    let options = codecs::DecodeOptions {
        limits: codecs::Limits { max_width: w, max_height: h, max_pixels: u64::from(w) * u64::from(h), max_alloc: limit * 8 },
        ..Default::default()
    };
    let image = codecs::decode_with(&bytes, &options).map_err(|_| ErrorKind::InvalidData)?;
    Ok(image.convert(ChannelLayout::Rgba, codecs::SampleType::U8))
}

pub(crate) fn preview(root: &Path, id: u128) -> io::Result<egui::ColorImage> {
    let img = decode(root, id, true)?;
    Ok(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.data()))
}

pub(crate) fn open(root: &Path, id: u128) -> io::Result<Document> {
    let image = decode(root, id, false)?;
    let size = Size::new(image.width(), image.height());
    let mut doc = Document::with_background("しゃしん", size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    doc.resolution_dpi = 300.;
    let rect = doc.bounds();
    doc.layers[0].surface_mut().ok_or(ErrorKind::InvalidData)?.try_write_interleaved(rect, image.data()).map_err(|_| ErrorKind::InvalidData)?;
    doc.layers.push(Layer::raster("おえかき", doc.pixel_format()));
    Ok(doc)
}

pub(crate) fn remove(root: &Path, id: u128) -> io::Result<()> {
    let dir = root.join(id.to_string());
    check(root, &dir)?;
    for path in [dir.join("thumb.png"), dir.join("photo.png")] {
        match path.symlink_metadata() {
            Ok(m) if m.is_file() => fs::remove_file(&path)?,
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            _ => return Err(ErrorKind::InvalidInput.into()),
        }
    }
    // Never recurse into this directory: unrelated files must survive removal.
    let _ = fs::remove_dir(dir);
    Ok(())
}

use super::{Entry, MAIN};
use photocraft_format::{atomic_write_no_follow as write, read_file, read_file_limited};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use web_time::{SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

pub(super) fn allocate(root: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(root)?;
    if !root.symlink_metadata()?.is_dir() {
        return Err(ErrorKind::InvalidData.into());
    }
    let created = now();
    for n in 0..1000 {
        let dir = root.join(format!("{created}-{n:03}"));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

pub(super) fn inside(root: &Path, dir: &Path) -> bool {
    root.symlink_metadata().is_ok_and(|m| m.is_dir())
        && dir.parent() == Some(root)
        && dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit() || c == b'-'))
        && fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir())
        && root.canonicalize().is_ok_and(|base| dir.canonicalize().is_ok_and(|p| p.parent() == Some(&base)))
}

fn previous(dir: &Path, n: usize) -> PathBuf {
    dir.join(format!("art.prev-{n}.pcraft"))
}

fn regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

// Keep one stable inode beside the atomically replaced document. Closing the handle
// releases the OS lock even on a crash. Never remove it or wait on another window.
pub(super) fn lock(root: &Path, dir: &Path) -> io::Result<fs::File> {
    if !inside(root, dir) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let path = dir.join(".tokapen-write.lock");
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use winsafe::co;
        options.share_mode((co::FILE_SHARE::READ | co::FILE_SHARE::WRITE).raw()).custom_flags(co::FILE_FLAG::OPEN_REPARSE_POINT.raw());
    }
    let file = options.open(&path)?;
    let meta = file.metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & winsafe::co::FILE_ATTRIBUTE::REPARSE_POINT.raw() != 0 {
            return Err(ErrorKind::InvalidData.into());
        }
    }
    if !meta.is_file() || meta.len() != 0 || !regular(&path) {
        return Err(ErrorKind::InvalidData.into());
    }
    file.try_lock()?;
    Ok(file)
}

pub(super) fn current(dir: &Path) -> io::Result<Vec<u8>> {
    let path = dir.join(MAIN);
    if !regular(&path) {
        return Err(ErrorKind::InvalidData.into());
    }
    read_file(&path)
}

pub(super) fn list(root: &Path) -> io::Result<Vec<Entry>> {
    if !root.try_exists()? {
        return Ok(Vec::new());
    }
    if !root.symlink_metadata()?.is_dir() {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut entries = Vec::new();
    for dir in fs::read_dir(root)?.flatten().map(|e| e.path()).filter(|d| inside(root, d)) {
        let path = dir.join(MAIN);
        if regular(&path) || (1..=3).any(|n| regular(&previous(&dir, n))) {
            let modified = fs::symlink_metadata(path).and_then(|m| m.modified()).ok();
            let modified_ms = modified.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_millis()).ok());
            let meta = metadata(&dir);
            entries.push((
                modified,
                Entry {
                    title: display_title(&meta.title),
                    created_ms: meta.created_ms.min(i64::MAX as u64) as i64,
                    star: meta.star,
                    dir,
                    preview: None,
                    tried: false,
                    modified_ms,
                },
            ));
        }
    }
    entries.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    Ok(entries.into_iter().map(|(_, entry)| entry).collect())
}

pub(super) fn rotate(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let newest = previous(dir, 1);
    if regular(&newest) && read_file(&newest)? == bytes {
        return Ok(());
    }
    for n in (1..=2).rev() {
        let src = previous(dir, n);
        if regular(&src) {
            write(&previous(dir, n + 1), &read_file(&src)?)?;
        }
    }
    write(&previous(dir, 1), bytes)
}

#[derive(serde::Deserialize, serde::Serialize, Default)]
struct Metadata {
    created_ms: u64,
    updated_ms: u64,
    saves: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    star: bool,
}

fn metadata(dir: &Path) -> Metadata {
    let path = dir.join("meta.json");
    if regular(&path)
        && let Ok(bytes) = read_file_limited(&path, 4096)
        && let Ok(meta) = serde_json::from_slice(&bytes)
    {
        return meta;
    }
    let created_ms = dir.file_name().and_then(|s| s.to_str()).and_then(|s| s.split_once('-')).and_then(|(ms, _)| ms.parse().ok()).unwrap_or_else(now);
    Metadata { created_ms, ..Default::default() }
}

fn display_title(title: &str) -> String {
    title.chars().filter(|c| !c.is_control()).take(32).collect()
}

pub(super) fn annotate(entry: &mut Entry, title: &str, star: bool) -> io::Result<()> {
    let path = entry.dir.join("meta.json");
    let mut meta: Metadata = match path.symlink_metadata() {
        Ok(m) if m.is_file() => serde_json::from_slice(&read_file_limited(&path, 4096)?)?,
        Err(e) if e.kind() == ErrorKind::NotFound => metadata(&entry.dir),
        _ => return Err(ErrorKind::InvalidData.into()),
    };
    // A card contains both values. Apply only the fields this window edited,
    // and refuse a simultaneous rename instead of discarding another title.
    if title != entry.title {
        let current = display_title(&meta.title);
        if current != entry.title && current != title {
            return Err(ErrorKind::InvalidData.into());
        }
        meta.title = title.to_owned();
    }
    if star != entry.star {
        meta.star = star;
    }
    write(&path, &serde_json::to_vec(&meta)?)?;
    entry.title = display_title(&meta.title);
    entry.star = meta.star;
    Ok(())
}

fn thumbnail(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let png = photocraft_format::read_thumbnail(bytes).ok().flatten().ok_or(ErrorKind::InvalidData)?;
    write(&dir.join("thumb.png"), &png)
}

pub(super) fn publish(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = dir.join(MAIN);
    let mut meta = metadata(dir);
    meta.saves = meta.saves.saturating_add(1);
    if !path.try_exists()? {
        // A new entry becomes visible in list() only when its main file exists.
        thumbnail(dir, bytes)?;
        meta.updated_ms = now();
        write(&dir.join("meta.json"), &serde_json::to_vec(&meta)?)?;
        return write(&path, bytes);
    }
    {
        if !regular(&path) {
            return Err(ErrorKind::InvalidData.into());
        }
        if meta.saves.is_multiple_of(5) || !regular(&previous(dir, 1)) {
            rotate(dir, &read_file(&path)?)?;
        }
    }
    write(&path, bytes)?;
    thumbnail(dir, bytes)?;
    meta.updated_ms = now();
    write(&dir.join("meta.json"), &serde_json::to_vec(&meta)?)
}

// Native files can omit the embedded PNG. A valid recovery must still open
// on the first attempt and must not retain the damaged revision's preview.
fn recovered_thumbnail(bytes: &[u8], doc: &photocraft_doc::Document) -> io::Result<Vec<u8>> {
    if let Ok(Some(png)) = photocraft_format::read_thumbnail(bytes) {
        return Ok(png);
    }
    let preview = photocraft_compose::thumbnail(doc, 256);
    let image = photocraft_codecs::Image::from_u8(preview.width, preview.height, photocraft_codecs::ChannelLayout::Rgba, preview.pixels)
        .map_err(|_| ErrorKind::InvalidData)?;
    photocraft_codecs::encode(&image, photocraft_codecs::Format::Png, &Default::default()).map_err(|_| ErrorKind::InvalidData.into())
}

pub(super) enum Failure {
    Unreadable,
    Corrupt,
}

// Only a missing generation can be silently skipped. If all copies fail,
// tell the adult whether a read error may have hidden an intact version.
pub(super) fn latest(dir: &Path, read: impl Fn(&Path) -> io::Result<Vec<u8>>, rescue: bool) -> Result<(PathBuf, Vec<u8>, photocraft_doc::Document), Failure> {
    let mut failure = Failure::Corrupt;
    for (n, candidate) in std::iter::once(dir.join(MAIN)).chain((1..=3).map(|n| previous(dir, n))).enumerate() {
        // Only a new, independent rescue destination may skip an unreadable main.
        if n == 1 && !rescue && matches!(failure, Failure::Unreadable) {
            return Err(failure);
        }
        match fs::symlink_metadata(&candidate) {
            Ok(meta) if meta.is_file() => {}
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            _ => {
                failure = Failure::Unreadable;
                continue;
            }
        }
        let Ok(bytes) = read(&candidate) else {
            failure = Failure::Unreadable;
            continue;
        };
        if let Ok(doc) = photocraft_format::load_from_bytes(&bytes) {
            return Ok((candidate, bytes, doc));
        }
    }
    Err(failure)
}

pub(super) fn restore(dir: &Path) -> io::Result<(photocraft_doc::Document, blake3::Hash)> {
    let path = dir.join(MAIN);
    let (candidate, bytes, doc) = latest(dir, read_file, false).map_err(|failure| match failure {
        Failure::Unreadable => ErrorKind::PermissionDenied,
        Failure::Corrupt => ErrorKind::InvalidData,
    })?;
    if candidate == path {
        rotate(dir, &bytes)?;
    } else {
        match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() => return Err(ErrorKind::InvalidData.into()),
            Ok(_) => {
                let backup = dir.join(format!("art.broken-{}.pcraft", now()));
                if backup.try_exists()? {
                    return Err(ErrorKind::AlreadyExists.into());
                }
                write(&backup, &read_file(&path)?)?;
            }
        }
        let preview = recovered_thumbnail(&bytes, &doc)?;
        write(&path, &bytes)?;
        write(&dir.join("thumb.png"), &preview)?;
    }
    Ok((doc, blake3::hash(&bytes)))
}

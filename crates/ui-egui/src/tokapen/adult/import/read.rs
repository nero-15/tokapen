//! Open only regular files from the reviewed directory. A fresh descriptor
//! check closes the gap between inspecting an entry and reading its pixels.
use std::{
    fs::{File, Metadata},
    io::{self, ErrorKind, Read},
    path::Path,
};

fn same(a: &Metadata, b: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    {
        a.created().ok() == b.created().ok() && a.modified().ok() == b.modified().ok()
    }
}

#[cfg(unix)]
fn open(path: &Path, parent: &Metadata) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open, openat};
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?;
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    let pinned = File::from(open(dir, flags | OFlags::DIRECTORY, Mode::empty())?);
    if !same(parent, &pinned.metadata()?) {
        return Err(ErrorKind::InvalidInput.into());
    }
    // O_NONBLOCK prevents a replacement FIFO from hanging the only worker.
    Ok(File::from(openat(&pinned, name, flags, Mode::empty())?))
}

#[cfg(not(unix))]
fn open(path: &Path, parent: &Metadata) -> io::Result<File> {
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?;
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT. Reject the link itself below.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    let current = dir.symlink_metadata()?;
    if !current.is_dir() || !same(parent, &current) {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

fn bounded(reader: impl Read, expected: u64) -> io::Result<Vec<u8>> {
    let bytes = photocraft_format::read::read_all(&mut reader.take(expected + 1), expected)?;
    if bytes.len() as u64 != expected {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

pub(super) fn snapshot(path: &Path, folder: Option<&Metadata>, expected: &Metadata, limit: u64) -> io::Result<Vec<u8>> {
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?.symlink_metadata()?;
    if !dir.is_dir() || folder.is_some_and(|m| !same(m, &dir)) || !expected.is_file() || expected.len() > limit {
        return Err(ErrorKind::InvalidInput.into());
    }
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&dir) & 0x400 != 0 {
        return Err(ErrorKind::InvalidInput.into());
    }
    let file = open(path, &dir)?;
    let valid = |meta: &Metadata| {
        meta.is_file()
            && super::load::visible(path, meta)
            && same(expected, meta)
            && meta.len() == expected.len()
            && meta.modified().ok() == expected.modified().ok()
    };
    if !valid(&file.metadata()?) {
        return Err(ErrorKind::InvalidData.into());
    }
    let bytes = bounded(&file, expected.len())?;
    if !valid(&file.metadata()?) {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn growing_or_truncated_files_never_publish_partial_bytes() {
        let mut reader = io::repeat(1).take(500);
        assert!(bounded(&mut reader, 40).is_err());
        assert_eq!(reader.limit(), 459);
        assert!(bounded(&b"abc"[..], 4).is_err());
        assert_eq!(bounded(&b"abc"[..], 3).unwrap(), b"abc");
    }

    #[cfg(unix)]
    #[test]
    fn file_and_directory_swaps_are_rejected_before_reading() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("photos");
        fs::create_dir(&dir).unwrap();
        let file = dir.join("one.png");
        fs::write(&file, b"abc").unwrap();
        let metadata = file.symlink_metadata().unwrap();
        let parent = dir.symlink_metadata().unwrap();
        assert_eq!(snapshot(&file, Some(&parent), &metadata, 3).unwrap(), b"abc");
        assert!(snapshot(&file, Some(&parent), &metadata, 2).is_err());
        fs::rename(&file, dir.join("old.png")).unwrap();
        fs::write(&file, b"xyz").unwrap();
        assert!(snapshot(&file, Some(&parent), &metadata, 3).is_err());
        fs::rename(&file, dir.join("new.png")).unwrap();
        std::os::unix::fs::symlink(dir.join("old.png"), &file).unwrap();
        assert!(snapshot(&file, Some(&parent), &metadata, 3).is_err());
        fs::rename(&dir, temp.path().join("before")).unwrap();
        fs::create_dir(&dir).unwrap();
        fs::write(&file, b"abc").unwrap();
        assert!(snapshot(&file, Some(&parent), &file.symlink_metadata().unwrap(), 3).is_err());
    }
}

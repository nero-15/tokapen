//! Publish only a complete copy, never replace a previous file.
use super::{Kind, Outcome};
use std::{fs, io::ErrorKind, path::Path};

pub(in crate::tokapen) const FAILED: &str = "かきだせなかったよ。おとなを よんでね";
pub(super) const FULL: &str = "あきが たりないよ。おとなを よんでね";
pub(in crate::tokapen) const CHECK: &str = "ファイルは あるよ。おとなと たしかめてね";

fn storage_error(error: std::io::Error) -> &'static str {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => FULL,
        _ => FAILED,
    }
}

fn folder(dir: &Path) -> Outcome<()> {
    if !dir.is_absolute() {
        return Err(FAILED);
    }
    let Some(root) = dir.parent() else {
        return Err(FAILED);
    };
    fs::create_dir_all(root).map_err(storage_error)?;
    if !root.symlink_metadata().map_err(storage_error)?.is_dir() {
        return Err(FAILED);
    }
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    if let Err(e) = builder.create(dir)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(storage_error(e));
    }
    if !dir.symlink_metadata().map_err(storage_error)?.is_dir()
        || dir.canonicalize().map_err(storage_error)?.parent() != Some(root.canonicalize().map_err(storage_error)?.as_path())
    {
        return Err(FAILED);
    }
    Ok(())
}

pub(in crate::tokapen) fn publish(dir: &Path, kind: Kind, stamp: &str, bytes: &[u8]) -> Outcome<String> {
    publish_with(dir, kind, stamp, bytes, photocraft_format::write_export_noreplace)
}

// Keep exclusive-name selection and the distinction between failed and already published
// files in one place, including when a test injects a storage error at the write boundary.
pub(super) fn publish_with(
    dir: &Path,
    kind: Kind,
    stamp: &str,
    bytes: &[u8],
    mut write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError>,
) -> Outcome<String> {
    if bytes.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(FAILED);
    }
    folder(dir)?;
    for n in 1..=999 {
        let name = format!("tokapen-{stamp}-{n:03}.{}", kind.ext());
        let path = dir.join(&name);
        // Skip a known collision cheaply. The exclusive write also covers races.
        if path.try_exists().map_err(storage_error)? {
            continue;
        }
        match write(&path, bytes) {
            Ok(()) => return Ok(name),
            Err(error) if error.published => return Err(CHECK),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(storage_error(error.error)),
        }
    }
    Err(FAILED)
}

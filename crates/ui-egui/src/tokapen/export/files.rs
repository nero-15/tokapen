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

pub(super) fn folder(dir: &Path) -> Outcome<()> {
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

#[cfg(test)]
pub(in crate::tokapen) fn publish(dir: &Path, kind: Kind, stamp: &str, bytes: &[u8]) -> Outcome<String> {
    publish_with(dir, kind, stamp, bytes, photocraft_format::write_export_noreplace)
}

// Keep exclusive-name selection and the distinction between failed and already published
// files in one place, including when a test injects a storage error at the write boundary.
#[cfg(test)]
pub(super) fn publish_with(
    dir: &Path,
    kind: Kind,
    stamp: &str,
    bytes: &[u8],
    write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError>,
) -> Outcome<String> {
    if bytes.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(FAILED);
    }
    folder(dir)?;
    publish_named(dir, kind, &format!("tokapen-{stamp}"), bytes, 1, || Ok(()), write)
}

pub(super) fn valid_name(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 180
        || name.trim() != name
        || name.starts_with('.')
        || name.ends_with('.')
        || name.chars().any(|c| c.is_control() || r#"/\:*?"<>|"#.contains(c) || matches!(c,'\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        && !["COM", "LPT"]
            .iter()
            .any(|prefix| stem.strip_prefix(*prefix).is_some_and(|s| matches!(s, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")))
}

pub(super) fn write_copy(
    dir: &Path,
    kind: Kind,
    base: &str,
    bytes: &[u8],
    check: impl Fn() -> Outcome<()>,
    write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError>,
) -> Outcome<String> {
    publish_named(dir, kind, base, bytes, 0, check, write)
}

fn publish_named(
    dir: &Path,
    kind: Kind,
    base: &str,
    bytes: &[u8],
    first: usize,
    check: impl Fn() -> Outcome<()>,
    mut write: impl FnMut(&Path, &[u8]) -> Result<(), photocraft_format::PublishNewError>,
) -> Outcome<String> {
    if !valid_name(base) || bytes.is_empty() || !dir.is_absolute() || !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(FAILED);
    }
    for n in first..=999 {
        let name = if n == 0 { format!("{base}.{}", kind.ext()) } else { format!("{base}-{n:03}.{}", kind.ext()) };
        let path = dir.join(&name);
        // Skip a known collision cheaply. The exclusive write also covers races.
        if path.try_exists().map_err(storage_error)? {
            continue;
        }
        check()?;
        match write(&path, bytes) {
            Ok(()) => return Ok(name),
            Err(error) if error.published => return Err(CHECK),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(storage_error(error.error)),
        }
    }
    Err(FAILED)
}

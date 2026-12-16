//! Publish only a complete copy, never replace a previous file.
use super::{Kind, Outcome};
use std::{fs, io::ErrorKind, path::Path};

pub(in crate::tokapen) const FAILED: &str = "かきだせなかったよ。おとなを よんでね";
pub(in crate::tokapen) const CHECK: &str = "ファイルは あるよ。おとなと たしかめてね";

fn folder(dir: &Path) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let Some(root) = dir.parent() else {
        return false;
    };
    if fs::create_dir_all(root).is_err() || !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return false;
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
        return false;
    }
    dir.symlink_metadata().is_ok_and(|m| m.is_dir()) && root.canonicalize().is_ok_and(|base| dir.canonicalize().is_ok_and(|p| p.parent() == Some(&base)))
}

pub(in crate::tokapen) fn publish(dir: &Path, kind: Kind, stamp: &str, bytes: &[u8]) -> Outcome<String> {
    if bytes.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-') || !folder(dir) {
        return Err(FAILED);
    }
    for n in 1..=999 {
        let name = format!("tokapen-{stamp}-{n:03}.{}", kind.ext());
        let path = dir.join(&name);
        // Skip a known collision cheaply. The exclusive write also covers races.
        if path.try_exists().map_err(|_| FAILED)? {
            continue;
        }
        match photocraft_format::write_export_noreplace(&path, bytes) {
            Ok(()) => return Ok(name),
            Err(error) if error.published => return Err(CHECK),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(FAILED),
        }
    }
    Err(FAILED)
}

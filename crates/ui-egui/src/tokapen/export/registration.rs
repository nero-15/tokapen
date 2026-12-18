//! Only the adult's explicit registration persists. Reading this private file never
//! opens or creates the registered directory, which may be an offline volume.
use super::{Outcome, destination::AGAIN, files};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const NAME: &str = "export-location.json";
const MAX: u64 = 16384;

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub(super) dir: PathBuf,
    identity: (u64, u64),
    generation: i64,
}

impl Record {
    pub(super) fn new(dir: &Path, root: &Path) -> Outcome<Self> {
        if !dir.is_absolute() || !dir.symlink_metadata().is_ok_and(|v| v.is_dir()) {
            return Err(AGAIN);
        }
        let dir = dir.canonicalize().map_err(|_| AGAIN)?;
        Self::allowed(&dir, root)?;
        let identity = identity(&dir)?;
        let generation = chrono::Utc::now().timestamp_nanos_opt().ok_or(AGAIN)?;
        Ok(Self { dir, identity, generation })
    }
    fn allowed(dir: &Path, root: &Path) -> Outcome<()> {
        if !dir.is_absolute() || dir.parent().is_none() || dir.starts_with(root.canonicalize().map_err(|_| AGAIN)?) {
            return Err(AGAIN);
        }
        #[cfg(windows)]
        if !matches!(dir.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
        {
            return Err(AGAIN);
        }
        Ok(())
    }
    pub(super) fn verify(&self) -> Outcome<()> {
        if !self.dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            || self.dir.canonicalize().as_deref().ok() != Some(self.dir.as_path())
            || identity(&self.dir)? != self.identity
        {
            return Err(AGAIN);
        }
        Ok(())
    }
    pub(super) fn load(root: &Path) -> Option<Self> {
        let folder = root.join("tokapenData");
        let path = folder.join(NAME);
        if !root.is_absolute()
            || !root.symlink_metadata().ok()?.is_dir()
            || !folder.symlink_metadata().ok()?.is_dir()
            || folder.canonicalize().ok()?.parent() != Some(root.canonicalize().ok()?.as_path())
            || !path.symlink_metadata().ok()?.is_file()
        {
            return None;
        }
        let bytes = photocraft_format::read_file_limited(&path, MAX).ok()?;
        let saved: Self = serde_json::from_slice(&bytes).ok()?;
        Self::allowed(&saved.dir, root).ok()?;
        Some(saved)
    }
    pub(super) fn store(root: &Path, saved: Option<&Self>) -> Outcome<()> {
        let bytes = serde_json::to_vec(&saved).map_err(|_| AGAIN)?;
        if bytes.len() > MAX as usize {
            return Err(AGAIN);
        }
        let folder = root.join("tokapenData");
        files::folder(&folder)?;
        let path = folder.join(NAME);
        if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(AGAIN);
        }
        photocraft_format::atomic_write_no_follow(&path, &bytes).map_err(|_| AGAIN)
    }
}

#[cfg(unix)]
fn identity(dir: &Path) -> Outcome<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = dir.symlink_metadata().map_err(|_| AGAIN)?;
    if !m.is_dir() || m.ino() == 0 {
        return Err(AGAIN);
    }
    Ok((m.dev(), m.ino()))
}

#[cfg(windows)]
fn identity(dir: &Path) -> Outcome<(u64, u64)> {
    use winsafe::{HFILE, co};
    let (handle, _) = HFILE::CreateFile(
        dir.to_str().ok_or(AGAIN)?,
        co::GENERIC::default(),
        Some(co::FILE_SHARE::READ | co::FILE_SHARE::WRITE | co::FILE_SHARE::DELETE),
        None,
        co::DISPOSITION::OPEN_EXISTING,
        co::FILE_ATTRIBUTE::NORMAL,
        Some(co::FILE_FLAG::BACKUP_SEMANTICS | co::FILE_FLAG::OPEN_REPARSE_POINT),
        None,
        None,
    )
    .map_err(|_| AGAIN)?;
    let info = handle.GetFileInformationByHandle().map_err(|_| AGAIN)?;
    if !info.dwFileAttributes.has(co::FILE_ATTRIBUTE::DIRECTORY) || info.dwFileAttributes.has(co::FILE_ATTRIBUTE::REPARSE_POINT) || info.nFileIndex() == 0 {
        return Err(AGAIN);
    }
    Ok((u64::from(info.dwVolumeSerialNumber), info.nFileIndex()))
}

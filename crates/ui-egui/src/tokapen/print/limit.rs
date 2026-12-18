use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use web_time::{Duration, Instant};

const LIMIT: &str = "今日の上限（10枚）に達しました。";
const DAILY: usize = 10;

#[derive(Default)]
pub(super) struct Lock {
    busy: bool,
    ended: Option<Instant>,
}

impl Lock {
    pub(super) fn available(&self, now: Instant) -> bool {
        !self.busy && self.ended.is_none_or(|end| now.saturating_duration_since(end) >= Duration::from_secs(20))
    }

    pub(super) fn begin(&mut self, now: Instant) -> bool {
        if !self.available(now) {
            return false;
        }
        self.busy = true;
        true
    }

    pub(super) fn finish(&mut self, now: Instant) {
        self.busy = false;
        self.ended = Some(now);
    }
}

// Never follow a redirected ticket directory. Windows junctions also carry
// FILE_ATTRIBUTE_REPARSE_POINT and need not appear as ordinary symbolic links.
fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
    }
    if !meta.is_dir() {
        return Err(std::io::Error::from(ErrorKind::InvalidData));
    }
    Ok(())
}

// Validate all ten slots before resetting any. Only empty regular files are tickets.
fn tickets(root: &Path, date: &str) -> std::io::Result<Vec<PathBuf>> {
    ensure_dir(root)?;
    let day = root.join(date);
    ensure_dir(&day)?;
    let mut used = Vec::new();
    for n in 1..=DAILY {
        let ticket = day.join(n.to_string());
        match fs::symlink_metadata(&ticket) {
            Ok(meta) if meta.is_file() && meta.len() == 0 => used.push(ticket),
            Ok(_) => return Err(std::io::Error::from(ErrorKind::InvalidData)),
            Err(err) if err.kind() == ErrorKind::NotFound => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(used)
}

pub(super) fn remaining(root: &Path, date: &str) -> Result<usize, &'static str> {
    let used = tickets(root, date).map_err(|_| super::HELP)?.len();
    if used >= DAILY {
        return Err(LIMIT);
    }
    Ok(DAILY - used)
}

pub(super) fn check(root: &Path, date: &str) -> Result<(), &'static str> {
    remaining(root, date).map(|_| ())
}

// Recheck at confirmation, even after a successful preview. Exclusive creation
// protects the cap across app instances. Uncertain submissions retain their slot.
pub(super) fn reserve(root: &Path, date: &str) -> Result<PathBuf, &'static str> {
    check(root, date)?;
    for n in 1..=DAILY {
        let ticket = root.join(date).join(n.to_string());
        match fs::File::create_new(&ticket) {
            Ok(_) => return Ok(ticket),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(super::HELP),
        }
    }
    Err(LIMIT)
}

pub(super) fn reset(root: &Path, date: &str) -> std::io::Result<()> {
    for ticket in tickets(root, date)? {
        fs::remove_file(ticket)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_starts_before_spooling_and_cools_after_the_worker_returns() {
        let mut lock = Lock::default();
        let now = Instant::now();
        assert!(lock.begin(now));
        let finished = now + Duration::from_secs(60);
        assert!(!lock.begin(finished));
        lock.finish(finished);
        assert!(!lock.begin(finished + Duration::from_secs(19)));
        assert!(lock.begin(finished + Duration::from_secs(20)));
    }

    #[test]
    fn daily_count_survives_reopening_and_can_be_reset() {
        let temp = tempfile::tempdir().unwrap();
        let date = "2026-12-15";
        for _ in 0..10 {
            reserve(temp.path(), date).unwrap();
        }
        assert_eq!(check(temp.path(), date), Err(LIMIT));
        assert_eq!(reserve(temp.path(), date), Err(LIMIT));
        reserve(temp.path(), "2026-12-16").unwrap();
        reset(temp.path(), date).unwrap();
        reserve(temp.path(), date).unwrap();
    }

    #[test]
    fn adult_reset_preserves_unrecognized_files() {
        let temp = tempfile::tempdir().unwrap();
        let date = "2026-12-15";
        let ticket = reserve(temp.path(), date).unwrap();
        fs::write(&ticket, b"not a ticket").unwrap();
        assert!(reset(temp.path(), date).is_err());
        assert_eq!(fs::read(ticket).unwrap(), b"not a ticket");
    }

    #[cfg(unix)]
    #[test]
    fn never_follow_a_redirected_ticket_folder() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let date = "2026-12-15";
        std::os::unix::fs::symlink(outside.path(), temp.path().join(date)).unwrap();
        let other = outside.path().join("1");
        fs::File::create(&other).unwrap();
        assert!(reset(temp.path(), date).is_err());
        assert!(other.exists());
        assert!(reserve(temp.path(), date).is_err());
    }
}

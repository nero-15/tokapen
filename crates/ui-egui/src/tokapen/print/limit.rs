use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use web_time::{Duration, Instant};

const LIMIT: &str = "きょうは おしまい";
const DAILY: u8 = 10;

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

// An exclusive file creation reserves one sheet even across simultaneous app instances.
// On a crash or ambiguous spooler error keep the reservation until an adult resets it.
pub(super) fn reserve(root: &Path, date: &str) -> Result<PathBuf, &'static str> {
    let day = root.join(date);
    fs::create_dir_all(&day).map_err(|_| super::HELP)?;
    for n in 1..=DAILY {
        let ticket = day.join(n.to_string());
        match fs::File::create_new(&ticket) {
            Ok(_) => return Ok(ticket),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(super::HELP),
        }
    }
    Err(LIMIT)
}

pub(super) fn reset(root: &Path, date: &str) -> std::io::Result<()> {
    for n in 1..=DAILY {
        match fs::remove_file(root.join(date).join(n.to_string())) {
            Err(err) if err.kind() != ErrorKind::NotFound => return Err(err),
            _ => {}
        }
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
        assert_eq!(reserve(temp.path(), date), Err(LIMIT));
        reserve(temp.path(), "2026-12-16").unwrap();
        reset(temp.path(), date).unwrap();
        reserve(temp.path(), date).unwrap();
    }
}

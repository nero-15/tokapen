//! The deadline starts with the first unsaved edit, even during an uncommitted brush gesture.
#[derive(Default)]
pub(crate) struct Clock {
    started: Option<f64>,
    changed: f64,
    revision: u64,
}

impl Clock {
    pub(crate) fn wait(&mut self, now: f64, revision: u64, live: bool) -> f64 {
        self.wait_for_input(now, revision, live, false)
    }

    // The clock runs before the canvas. A tip just touching the paper has no
    // live stroke yet. Keep the original hard deadline even on repeated taps.
    pub(crate) fn wait_for_input(&mut self, now: f64, revision: u64, live: bool, pressed: bool) -> f64 {
        if self.started.is_none() || revision != self.revision || live {
            self.changed = now;
            self.revision = revision;
        }
        let deadline = *self.started.get_or_insert(now) + 10.;
        let due = if live {
            deadline
        } else if pressed {
            deadline.min(now + 0.016)
        } else {
            deadline.min(self.changed + 3.)
        };
        (due - now).max(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::Clock;

    #[test]
    fn saving_waits_for_idle_but_does_not_starve_under_continuous_edits() {
        let mut clock = Clock::default();
        assert_eq!(clock.wait(0., 1, false), 3.);
        assert_eq!(clock.wait(2., 2, false), 3.);
        assert_eq!(clock.wait(5., 2, false), 0.);
        let mut clock = Clock::default();
        for i in 0..10 {
            assert!(clock.wait(i as f64, i, false) > 0.);
        }
        assert_eq!(clock.wait(10., 10, false), 0.);
    }

    #[test]
    fn pen_down_wins_over_an_idle_checkpoint_but_never_resets_the_deadline() {
        let mut clock = Clock::default();
        clock.wait(0., 1, false);
        assert!(clock.wait_for_input(3.5, 1, false, true) > 0.);
        assert_eq!(clock.wait_for_input(4., 2, false, false), 3.);
        assert_eq!(clock.wait_for_input(10., 2, false, true), 0.);
    }

    #[test]
    fn a_long_live_stroke_has_a_deadline_without_a_revision_change() {
        let mut clock = Clock::default();
        assert_eq!(clock.wait(1., 7, true), 10.);
        assert_eq!(clock.wait(8., 7, true), 3.);
        assert_eq!(clock.wait(11., 7, true), 0.);
        clock = Clock::default();
        clock.wait(12., 7, true);
        assert_eq!(clock.wait(14., 8, false), 3.);
    }
}

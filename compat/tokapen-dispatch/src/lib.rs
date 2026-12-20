//! tokapen's private adapter for the single `dispatch` call in
//! `objc2-foundation 0.2.2` (src/thread.rs, feature enabled by winit 0.30.13).
//! It contains no code from the crates.io `dispatch 0.2.0` package.
//! Main-thread scheduling is provided by the objc2 project's dispatch2 0.3.1
//! (https://github.com/madsmtm/objc2, Zlib OR Apache-2.0 OR MIT).
//! Drop this crate and its Cargo patch when the Apple dependency tree no
//! longer requests `dispatch`. Recheck the sole caller on dependency updates.
#![cfg(target_vendor = "apple")]

/// Only the application's main queue is supported.
pub struct Queue;

impl Queue {
    pub fn main() -> Self {
        Self
    }

    /// The app's main run loop must be active when called from another thread.
    pub fn exec_sync<R: Send>(&self, work: impl FnOnce() -> R + Send) -> R {
        dispatch2::run_on_main(move |_| work())
    }
}

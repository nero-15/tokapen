// Cocoa needs the process main thread, not a test runner's worker thread.
#[cfg(target_os = "macos")]
fn main() {
    use std::thread;
    use std::time::{Duration, Instant};

    use dispatch::Queue;
    use objc2_foundation::{NSDate, NSRunLoop};

    let main_id = thread::current().id();
    let run_loop = NSRunLoop::currentRunLoop();
    let worker = thread::spawn(|| {
        let mut calls = 0;
        let callback_id = Queue::main().exec_sync(|| {
            calls += 1;
            thread::current().id()
        });
        (callback_id, calls)
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    while !worker.is_finished() {
        assert!(Instant::now() < deadline, "main queue did not complete");
        run_loop.runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
    }
    assert_eq!(worker.join().unwrap(), (main_id, 1));
}

#[cfg(not(target_os = "macos"))]
fn main() {}

//! File-level tests for the physics thread (Phase 9.3), public API only:
//! stopping is prompt when the running flag is cleared, and a reader that only
//! reads the snapshot keeps seeing new frames arrive.

use std::{
    thread,
    time::{Duration, Instant},
};

use vectroids_core::GameState;
use vectroids_gui::physics_thread::read_snapshot;

use vectroids_gui::physics_thread::PhysicsThread;

/// Polls `check` for up to two seconds (threads get scheduled late on busy machines).
fn eventually(mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    false
}

#[test]
fn clearing_running_stops_the_thread_within_100_ms() {
    let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
    physics
        .shared()
        .running
        .store(false, std::sync::atomic::Ordering::Release);

    let started = Instant::now();
    let stopped = eventually(|| !physics.is_running());

    assert!(stopped, "the thread never noticed the flag");
    assert!(
        started.elapsed() < Duration::from_millis(100),
        "stopping took {:?}",
        started.elapsed()
    );
}

#[test]
fn a_reader_thread_only_reading_the_snapshot_sees_it_advance() {
    let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));

    let snapshot = std::sync::Arc::clone(&physics.shared().snapshot);
    let reader = thread::spawn(move || {
        let mut last_tick = 0u64;
        let mut fresh_frames = 0u32;
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline {
            // The "renderer" only ever reads; it never sends commands or writes.
            let guard = read_snapshot(&snapshot);
            let tick = guard.tick;
            drop(guard);

            assert!(
                tick >= last_tick,
                "the snapshot went backwards: {last_tick} -> {tick}"
            );
            if tick > last_tick {
                fresh_frames += 1;
                last_tick = tick;
            }
            thread::sleep(Duration::from_millis(2));
        }
        (last_tick, fresh_frames)
    });

    // The reader runs its whole observation window while physics is still alive;
    // only once it is done do we stop the thread and wait for it.
    let (final_tick, fresh) = reader.join().expect("the reader thread panicked");
    physics.stop();

    assert!(final_tick > 0, "the snapshot kept updating while only read");
    assert!(fresh > 0, "the reader saw {fresh} new frames over 200 ms");
}

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

pub const MIN_INTERVAL_MS: u64 = 50;
pub const MAX_INTERVAL_MS: u64 = 2000;

/// State shared between the UI thread, the global input hooks and the jump worker.
pub struct Shared {
    enabled: AtomicBool,
    paused: AtomicBool,
    key_hold: AtomicBool,
    interval_ms: AtomicU64,
    fps: AtomicU64,
    jump_count: AtomicU64,
    last_jump_ms: AtomicU64,
    started: Instant,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            paused: AtomicBool::new(false),
            key_hold: AtomicBool::new(true),
            interval_ms: AtomicU64::new(500),
            fps: AtomicU64::new(60),
            jump_count: AtomicU64::new(0),
            last_jump_ms: AtomicU64::new(0),
            started: Instant::now(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, value: bool) {
        self.enabled.store(value, Ordering::Relaxed);
    }

    pub fn toggle_enabled(&self) -> bool {
        !self.enabled.fetch_xor(true, Ordering::Relaxed)
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, value: bool) {
        self.paused.store(value, Ordering::Relaxed);
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_ms.load(Ordering::Relaxed)
    }

    pub fn set_interval_ms(&self, value: u64) {
        self.interval_ms
            .store(value.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS), Ordering::Relaxed);
    }

    pub fn key_hold(&self) -> bool {
        self.key_hold.load(Ordering::Relaxed)
    }

    pub fn set_key_hold(&self, value: bool) {
        self.key_hold.store(value, Ordering::Relaxed);
    }

    /// How long the jump key is held down.
    ///
    /// `Hold` keeps it down for two frames at the configured FPS (never under
    /// 35 ms) so slow games always see the press. `Tap` releases after one
    /// frame for the snappiest possible input.
    pub fn hold_ms(&self) -> u64 {
        let fps = self.fps().max(10);
        if self.key_hold() {
            (2000 / fps).clamp(35, 200)
        } else {
            (1000 / fps).clamp(20, 60)
        }
    }

    /// The real time between jumps. Very low intervals are widened so the
    /// key release of one jump always finishes before the next press.
    pub fn jump_period_ms(&self) -> u64 {
        self.interval_ms().max(self.hold_ms() + 10)
    }

    pub fn fps(&self) -> u64 {
        self.fps.load(Ordering::Relaxed)
    }

    pub fn set_fps(&self, value: u64) {
        self.fps.store(value.clamp(10, 480), Ordering::Relaxed);
    }

    pub fn jump_count(&self) -> u64 {
        self.jump_count.load(Ordering::Relaxed)
    }

    pub fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn last_jump_ms(&self) -> u64 {
        self.last_jump_ms.load(Ordering::Relaxed)
    }

    pub fn note_jump(&self) {
        self.last_jump_ms.store(self.now_ms(), Ordering::Relaxed);
        self.jump_count.fetch_add(1, Ordering::Relaxed);
    }
}

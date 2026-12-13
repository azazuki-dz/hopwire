use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

pub const MIN_INTERVAL_MS: u64 = 1;
pub const MAX_INTERVAL_MS: u64 = 10_000;
pub const DEFAULT_INTERVAL_MS: u64 = 250;

/// What drives the jump sender.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TriggerMode {
    /// Send a jump every interval while Roblox is focused.
    Auto,
    /// Spam the jump key only while the user physically holds it
    /// (Smart Bunnyhop).
    Bhop,
}

impl TriggerMode {
    pub fn from_u64(value: u64) -> Self {
        if value == 1 { Self::Bhop } else { Self::Auto }
    }

    pub fn as_u64(self) -> u64 {
        match self {
            Self::Auto => 0,
            Self::Bhop => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Bhop => "BHOP",
        }
    }
}

/// How the jump key is sent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyStyle {
    /// Shortest possible press: one frame down, then release.
    Tap,
    /// Hold for two frames (or more at low FPS), then release.
    Pulse,
    /// Press once and keep the key held until stopped. Roblox keeps
    /// bouncing the character by itself while the key stays down.
    Latch,
}

impl KeyStyle {
    pub fn from_u64(value: u64) -> Self {
        match value {
            0 => Self::Tap,
            2 => Self::Latch,
            _ => Self::Pulse,
        }
    }

    pub fn as_u64(self) -> u64 {
        match self {
            Self::Tap => 0,
            Self::Pulse => 1,
            Self::Latch => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tap => "TAP",
            Self::Pulse => "PULSE",
            Self::Latch => "LATCH",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Tap => "Shortest press - best for responsive games",
            Self::Pulse => "Holds for 2 frames - best default",
            Self::Latch => "Presses once and holds - lets Roblox bounce",
        }
    }
}

/// State shared between the UI thread and the engine thread.
pub struct Shared {
    enabled: AtomicBool,
    paused: AtomicBool,
    trigger: AtomicU64,
    physical_held: AtomicBool,
    interval_ms: AtomicU64,
    fps: AtomicU64,
    key_style: AtomicU64,
    jump_key: AtomicU64,
    hotkey: AtomicU64,
    chat_guard: AtomicBool,
    start_minimized: AtomicBool,
    capture: AtomicU64,
    jump_count: AtomicU64,
    /// The virtual key actually held down right now (0 = none), so the
    /// release always targets the key that was pressed.
    held_vk: AtomicU64,
    stopping: AtomicBool,
    engine_stopped: AtomicBool,
    cpu_permille: AtomicU64,
    ram_mb: AtomicU64,
    input_per_sec: AtomicU64,
    started: Instant,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            paused: AtomicBool::new(false),
            trigger: AtomicU64::new(TriggerMode::Auto.as_u64()),
            physical_held: AtomicBool::new(false),
            interval_ms: AtomicU64::new(DEFAULT_INTERVAL_MS),
            fps: AtomicU64::new(60),
            key_style: AtomicU64::new(KeyStyle::Pulse.as_u64()),
            jump_key: AtomicU64::new(0x20), // VK_SPACE
            hotkey: AtomicU64::new(0x75),   // VK_F6
            chat_guard: AtomicBool::new(true),
            start_minimized: AtomicBool::new(false),
            capture: AtomicU64::new(0),
            jump_count: AtomicU64::new(0),
            held_vk: AtomicU64::new(0),
            stopping: AtomicBool::new(false),
            engine_stopped: AtomicBool::new(false),
            cpu_permille: AtomicU64::new(0),
            ram_mb: AtomicU64::new(0),
            input_per_sec: AtomicU64::new(0),
            started: Instant::now(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, value: bool) {
        self.enabled.store(value, Ordering::Relaxed);
    }

    pub fn toggle_enabled(&self) {
        self.enabled.fetch_xor(true, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, value: bool) {
        self.paused.store(value, Ordering::Relaxed);
    }

    pub fn trigger(&self) -> TriggerMode {
        TriggerMode::from_u64(self.trigger.load(Ordering::Relaxed))
    }

    pub fn set_trigger(&self, mode: TriggerMode) {
        self.trigger.store(mode.as_u64(), Ordering::Relaxed);
    }

    /// True while the user physically holds the jump key (set by the
    /// keyboard watch; injected key events are ignored).
    pub fn physical_held(&self) -> bool {
        self.physical_held.load(Ordering::Relaxed)
    }

    pub fn set_physical_held(&self, value: bool) {
        self.physical_held.store(value, Ordering::Relaxed);
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_ms.load(Ordering::Relaxed)
    }

    pub fn set_interval_ms(&self, value: u64) {
        self.interval_ms
            .store(value.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS), Ordering::Relaxed);
    }

    pub fn fps(&self) -> u64 {
        self.fps.load(Ordering::Relaxed)
    }

    pub fn set_fps(&self, value: u64) {
        self.fps.store(value.clamp(10, 480), Ordering::Relaxed);
    }

    pub fn key_style(&self) -> KeyStyle {
        KeyStyle::from_u64(self.key_style.load(Ordering::Relaxed))
    }

    pub fn set_key_style(&self, style: KeyStyle) {
        self.key_style.store(style.as_u64(), Ordering::Relaxed);
    }

    /// Virtual key code that is sent as the jump key.
    pub fn jump_key(&self) -> u16 {
        self.jump_key.load(Ordering::Relaxed) as u16
    }

    pub fn set_jump_key(&self, vk: u16) {
        if vk != 0 {
            self.jump_key.store(vk as u64, Ordering::Relaxed);
        }
    }

    pub fn hotkey(&self) -> u16 {
        self.hotkey.load(Ordering::Relaxed) as u16
    }

    pub fn set_hotkey(&self, vk: u16) {
        if vk != 0 {
            self.hotkey.store(vk as u64, Ordering::Relaxed);
        }
    }

    pub fn chat_guard(&self) -> bool {
        self.chat_guard.load(Ordering::Relaxed)
    }

    pub fn set_chat_guard(&self, value: bool) {
        self.chat_guard.store(value, Ordering::Relaxed);
    }

    pub fn start_minimized(&self) -> bool {
        self.start_minimized.load(Ordering::Relaxed)
    }

    pub fn set_start_minimized(&self, value: bool) {
        self.start_minimized.store(value, Ordering::Relaxed);
    }

    pub fn capture(&self) -> u64 {
        self.capture.load(Ordering::Relaxed)
    }

    pub fn set_capture(&self, value: u64) {
        self.capture.store(value, Ordering::Relaxed);
    }

    pub fn jump_count(&self) -> u64 {
        self.jump_count.load(Ordering::Relaxed)
    }

    /// Virtual key currently held down by the engine, if any.
    pub fn held_key(&self) -> Option<u16> {
        match self.held_vk.load(Ordering::Relaxed) {
            0 => None,
            vk => Some(vk as u16),
        }
    }

    pub fn set_held_key(&self, vk: u16) {
        self.held_vk.store(vk as u64, Ordering::Relaxed);
    }

    pub fn held(&self) -> bool {
        self.held_vk.load(Ordering::Relaxed) != 0
    }

    pub fn stopping(&self) -> bool {
        self.stopping.load(Ordering::Relaxed)
    }

    pub fn set_stopping(&self, value: bool) {
        self.stopping.store(value, Ordering::Relaxed);
    }

    pub fn engine_stopped(&self) -> bool {
        self.engine_stopped.load(Ordering::Relaxed)
    }

    pub fn set_engine_stopped(&self, value: bool) {
        self.engine_stopped.store(value, Ordering::Relaxed);
    }

    pub fn cpu_permille(&self) -> u64 {
        self.cpu_permille.load(Ordering::Relaxed)
    }

    pub fn set_cpu_permille(&self, value: u64) {
        self.cpu_permille.store(value, Ordering::Relaxed);
    }

    pub fn ram_mb(&self) -> u64 {
        self.ram_mb.load(Ordering::Relaxed)
    }

    pub fn set_ram_mb(&self, value: u64) {
        self.ram_mb.store(value, Ordering::Relaxed);
    }

    pub fn input_per_sec(&self) -> u64 {
        self.input_per_sec.load(Ordering::Relaxed)
    }

    pub fn set_input_per_sec(&self, value: u64) {
        self.input_per_sec.store(value, Ordering::Relaxed);
    }

    pub fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn note_jump(&self) {
        self.jump_count.fetch_add(1, Ordering::Relaxed);
    }

    /// How long the key stays down for one jump.
    pub fn hold_ms(&self) -> u64 {
        let fps = self.fps().max(10);
        match self.key_style() {
            KeyStyle::Tap => (1000 / fps).clamp(8, 50),
            KeyStyle::Pulse => (2000 / fps).clamp(20, 120),
            KeyStyle::Latch => 0,
        }
    }

    /// Real time between jump starts. Very low intervals are widened so the
    /// release of one press always finishes before the next press.
    pub fn effective_period_ms(&self) -> u64 {
        if self.trigger() == TriggerMode::Bhop {
            return self.interval_ms();
        }
        match self.key_style() {
            KeyStyle::Latch => self.interval_ms(),
            _ => self.interval_ms().max(self.hold_ms() + 1),
        }
    }

    /// Safe interval suggested for a given FPS: roughly one jump per 30 frames.
    pub fn recommended_ms(fps: u64) -> u64 {
        let fps = fps.max(10) as f32;
        let raw = 30000.0 / fps;
        ((raw / 10.0).round() * 10.0).clamp(50.0, 2000.0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_clamped() {
        let shared = Shared::new();
        shared.set_interval_ms(0);
        assert_eq!(shared.interval_ms(), MIN_INTERVAL_MS);
        shared.set_interval_ms(99_999);
        assert_eq!(shared.interval_ms(), MAX_INTERVAL_MS);
        shared.set_interval_ms(250);
        assert_eq!(shared.interval_ms(), 250);
    }

    #[test]
    fn recommendation_scales_with_fps() {
        assert_eq!(Shared::recommended_ms(30), 1000);
        assert_eq!(Shared::recommended_ms(60), 500);
        assert_eq!(Shared::recommended_ms(120), 250);
        assert!(Shared::recommended_ms(240) < Shared::recommended_ms(144));
        assert_eq!(Shared::recommended_ms(0), Shared::recommended_ms(10));
        assert_eq!(Shared::recommended_ms(480), 60);
    }

    #[test]
    fn period_never_undercuts_the_hold() {
        let shared = Shared::new();
        shared.set_fps(60);
        shared.set_key_style(KeyStyle::Pulse);
        shared.set_interval_ms(1);
        assert!(shared.effective_period_ms() >= shared.hold_ms() + 1);
    }

    #[test]
    fn latch_uses_the_plain_interval() {
        let shared = Shared::new();
        shared.set_key_style(KeyStyle::Latch);
        shared.set_interval_ms(5);
        assert_eq!(shared.hold_ms(), 0);
        assert_eq!(shared.effective_period_ms(), 5);
    }
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, SetWaitableTimer, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_LBUTTON, VK_RETURN};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::input::{self, CpuMeter, ForegroundCache};
use crate::state::{KeyStyle, Shared, TriggerMode};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

// `CreateWaitableTimerExW` is gated behind the Win32_Security feature in
// windows-sys, which this project does not enable. Resolve it at runtime
// from kernel32 (already linked) instead.
type CreateWaitableTimerExFn =
    unsafe extern "system" fn(*const core::ffi::c_void, *const u16, u32, u32) -> HANDLE;

const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
const TIMER_ALL_ACCESS: u32 = 0x1F_0003;

fn create_high_res_timer() -> Option<HANDLE> {
    unsafe {
        let module = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, c"CreateWaitableTimerExW".as_ptr() as *const u8)?;
        let func: CreateWaitableTimerExFn = std::mem::transmute(proc);
        let handle = func(
            std::ptr::null(),
            std::ptr::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        );
        (!handle.is_null()).then_some(handle)
    }
}

/// Sleeps with sub-millisecond precision when the OS supports it.
struct HiResTimer {
    handle: Option<HANDLE>,
}

impl HiResTimer {
    fn new() -> Self {
        Self {
            handle: create_high_res_timer(),
        }
    }

    fn wait(&self, duration: Duration) {
        let Some(handle) = self.handle else {
            std::thread::sleep(duration);
            return;
        };

        if duration.is_zero() {
            return;
        }

        let due = -((duration.as_nanos() / 100).max(1) as i64);
        unsafe {
            if SetWaitableTimer(handle, &due, 0, None, std::ptr::null(), 0) != 0 {
                WaitForSingleObject(handle, u32::MAX);
                return;
            }
        }
        std::thread::sleep(duration);
    }
}

impl Drop for HiResTimer {
    fn drop(&mut self) {
        if let Some(handle) = self.handle {
            unsafe { CloseHandle(handle) };
        }
    }
}

/// Releases the jump key if the engine stops while it is held down.
struct ReleaseGuard(Arc<Shared>);

impl Drop for ReleaseGuard {
    fn drop(&mut self) {
        release_held(&self.0);
    }
}

fn release_held(shared: &Shared) {
    if let Some(vk) = shared.held_key() {
        input::release_vk(vk);
        shared.set_held_key(0);
    }
}

pub fn spawn(shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("hopwire-engine".into())
        .spawn(move || run(shared))
        .expect("spawn engine thread");
}

fn own_window_focused() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        pid == GetCurrentProcessId()
    }
}

fn run(shared: Arc<Shared>) {
    let _guard = ReleaseGuard(shared.clone());
    let timer = HiResTimer::new();

    let mut fg_cache: Option<ForegroundCache> = None;
    let mut next_jump = Instant::now();
    let mut release_at: Option<Instant> = None;

    let mut hotkey_was = false;
    let mut slash_was = false;
    let mut enter_was = false;
    let mut lmb_was = false;

    let mut capture_was = 0u64;
    let mut blocked = [false; 256];
    let mut capture_down = [false; 256];

    let mut meter = CpuMeter::new();
    let mut last_meter = Instant::now();
    let mut last_count = 0u64;
    let mut last_count_at = Instant::now();

    loop {
        if shared.stopping() {
            release_held(&shared);
            shared.set_engine_stopped(true);
            return;
        }

        let roblox = input::roblox_foreground(&mut fg_cache);
        let capture = shared.capture();

        if capture != 0 {
            if capture_was == 0 {
                // Ignore keys that are already down (e.g. the click that
                // opened the capture) until they are released once.
                for vk in 1..256usize {
                    let down = input::is_down(vk as u16);
                    blocked[vk] = down;
                    capture_down[vk] = down;
                }
            }
            if own_window_focused() {
                poll_capture(&shared, &mut blocked, &mut capture_down);
            } else {
                // Losing focus cancels the capture: otherwise a later key
                // press in the game would silently rebind the shortcut.
                shared.set_capture(0);
            }
        }
        capture_was = shared.capture();

        let hotkey_edge = input::pressed(shared.hotkey(), &mut hotkey_was);
        let slash_edge = input::pressed(input::vk_for_scancode(0x35), &mut slash_was);
        let enter_edge = input::pressed(VK_RETURN, &mut enter_was);
        let lmb_edge = input::pressed(VK_LBUTTON, &mut lmb_was);

        if capture == 0 {
            if hotkey_edge {
                let was_enabled = shared.enabled();
                shared.toggle_enabled();
                if !was_enabled {
                    // A fresh start should not inherit a stale chat pause.
                    shared.set_paused(false);
                }
            }
            if roblox && shared.chat_guard() {
                if slash_edge {
                    shared.set_paused(true);
                }
                if enter_edge {
                    // Enter opens the chat (pause) and sends the message
                    // (resume), so it mirrors the chat state.
                    let paused = shared.paused();
                    shared.set_paused(!paused);
                }
                if lmb_edge && shared.paused() {
                    shared.set_paused(false);
                }
            }
        }

        let now = Instant::now();

        if let Some(at) = release_at {
            if now >= at {
                release_held(&shared);
                release_at = None;
            }
        }

        let mode = shared.trigger();
        let active = shared.enabled()
            && !shared.paused()
            && roblox
            && shared.capture() == 0
            && (mode == TriggerMode::Auto || shared.physical_held());

        if mode == TriggerMode::Bhop {
            // Smart Bunnyhop: while the user physically holds the jump key,
            // alternate keydown/keyup at half the interval so the game sees
            // fresh press edges. Release immediately when it stops.
            if active {
                if now >= next_jump {
                    let half = (shared.interval_ms() / 2).max(1);
                    if shared.held() {
                        release_held(&shared);
                    } else {
                        let vk = shared.jump_key();
                        let (scan, extended) = input::scan_for_vk(vk);
                        input::send_down(scan, extended);
                        shared.set_held_key(vk);
                        shared.note_jump();
                    }
                    next_jump = now + Duration::from_millis(half);
                }
            } else {
                release_held(&shared);
                next_jump = now;
            }
            release_at = None;
        } else if active {
            if now >= next_jump {
                if !shared.held() {
                    let vk = shared.jump_key();
                    let (scan, extended) = input::scan_for_vk(vk);
                    input::send_down(scan, extended);
                    shared.set_held_key(vk);
                    shared.note_jump();
                    if shared.key_style() != KeyStyle::Latch {
                        release_at = Some(now + Duration::from_millis(shared.hold_ms()));
                    }
                }

                let period = Duration::from_millis(shared.effective_period_ms());
                next_jump += period;
                if next_jump < now {
                    next_jump = now + period;
                }
            }
        } else {
            release_held(&shared);
            release_at = None;
            next_jump = now;
        }

        if last_meter.elapsed() >= Duration::from_millis(1000) {
            let (cpu, ram) = meter.sample();
            shared.set_cpu_permille(cpu);
            shared.set_ram_mb(ram);

            let count = shared.jump_count();
            let seconds = last_count_at.elapsed().as_secs_f64().max(0.001);
            let rate = ((count - last_count) as f64 / seconds).round() as u64;
            shared.set_input_per_sec(rate);
            last_count = count;
            last_count_at = Instant::now();
            last_meter = Instant::now();
        }

        let poll = if roblox || shared.paused() || shared.capture() != 0 {
            8
        } else {
            30
        };
        let mut wake = Instant::now() + Duration::from_millis(poll);
        if shared.enabled() && !shared.paused() && roblox && shared.capture() == 0 {
            wake = wake.min(next_jump);
        }
        if let Some(at) = release_at {
            wake = wake.min(at);
        }

        let wait = wake
            .saturating_duration_since(Instant::now())
            .max(Duration::from_micros(200));
        timer.wait(wait);
    }
}

/// Captures the next key press for the hotkey or jump-key fields.
fn poll_capture(shared: &Shared, blocked: &mut [bool; 256], was: &mut [bool; 256]) {
    for vk in 1..256usize {
        let down = input::is_down(vk as u16);
        if blocked[vk] {
            if !down {
                blocked[vk] = false;
            }
            was[vk] = down;
            continue;
        }

        let pressed = down && !was[vk];
        was[vk] = down;
        if !pressed {
            continue;
        }

        let vk16 = vk as u16;
        if vk16 == VK_ESCAPE {
            shared.set_capture(0);
            return;
        }
        if input::is_modifier(vk16) || input::is_mouse_button(vk16) {
            continue;
        }

        match shared.capture() {
            1 => {
                shared.set_hotkey(vk16);
                shared.set_capture(0);
                return;
            }
            2 => {
                shared.set_jump_key(vk16);
                shared.set_capture(0);
                return;
            }
            _ => return,
        }
    }
}

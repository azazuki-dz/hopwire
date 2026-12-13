use std::sync::{Arc, OnceLock};
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HINSTANCE, LPARAM, LRESULT, WPARAM};
use crate::state::Shared;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC,
    MAPVK_VK_TO_VSC_EX, MAPVK_VSC_TO_VK, MAPVK_VSC_TO_VK_EX,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, SetWindowsHookExW, TranslateMessage, HC_ACTION, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------------------
// Physical jump-key watch (Smart Bunnyhop)
// ---------------------------------------------------------------------------
//
// The bhop mode injects the same key the user holds, so the async key state
// cannot tell us whether the key is still physically down. A low-level
// keyboard hook that ignores injected events (LLKHF_INJECTED) can, which is
// the same approach the reference macro uses. The hook only observes; it
// always forwards the event.

static WATCH: OnceLock<Arc<Shared>> = OnceLock::new();

pub fn spawn_physical_key_watch(shared: Arc<Shared>) {
    let _ = WATCH.set(shared);

    std::thread::Builder::new()
        .name("hopwire-key-watch".into())
        .spawn(|| unsafe {
            let hinst = GetModuleHandleW(std::ptr::null()) as HINSTANCE;
            let _hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_watch), hinst, 0);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .ok();
}

unsafe extern "system" fn keyboard_watch(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let event = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if let Some(shared) = WATCH.get() {
            let injected = event.flags & LLKHF_INJECTED != 0;
            if !injected && event.vkCode as u16 == shared.jump_key() {
                match wparam as u32 {
                    WM_KEYDOWN | WM_SYSKEYDOWN => shared.set_physical_held(true),
                    WM_KEYUP | WM_SYSKEYUP => shared.set_physical_held(false),
                    _ => {}
                }
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

// ---------------------------------------------------------------------------
// Roblox foreground detection (cached per window/process)
// ---------------------------------------------------------------------------

pub struct ForegroundCache {
    hwnd: isize,
    pid: u32,
    verdict: bool,
}

/// True while the foreground window belongs to the Roblox player.
///
/// The expensive part (opening the process) only runs when the foreground
/// window changes; steady-state polls cost two cheap Win32 calls.
pub fn roblox_foreground(cache: &mut Option<ForegroundCache>) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return false;
        }

        if let Some(entry) = cache {
            if entry.hwnd == hwnd as isize && entry.pid == pid {
                return entry.verdict;
            }
        }

        let verdict = is_roblox_window(hwnd, pid);
        *cache = Some(ForegroundCache {
            hwnd: hwnd as isize,
            pid,
            verdict,
        });
        verdict
    }
}

/// Roblox through any launcher/bootstrapper still owns a window of the
/// client class, so match the window class too and not only the exe name.
fn is_roblox_window(hwnd: windows_sys::Win32::Foundation::HWND, pid: u32) -> bool {
    class_is_roblox(hwnd) || exe_is_roblox(pid)
}

fn class_is_roblox(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    let mut buffer = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if len <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buffer[..len as usize]);
    class.eq_ignore_ascii_case("WINDOWSCLIENT")
}

fn exe_is_roblox(pid: u32) -> bool {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }

        let mut buffer = [0u16; 512];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size);
        CloseHandle(process);

        if ok == 0 {
            return false;
        }

        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        let exe = path
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        exe.starts_with("robloxplayer") || exe == "roblox.exe"
    }
}

// ---------------------------------------------------------------------------
// Key helpers
// ---------------------------------------------------------------------------

pub fn vk_for_scancode(scancode: u16) -> u16 {
    unsafe {
        let vk = MapVirtualKeyW(scancode as u32, MAPVK_VSC_TO_VK_EX);
        if vk != 0 {
            vk as u16
        } else {
            MapVirtualKeyW(scancode as u32, MAPVK_VSC_TO_VK) as u16
        }
    }
}

/// Physical scan code for a virtual key plus whether it is an extended key
/// (arrow keys, numpad Enter, right-side modifiers, ...).
pub fn scan_for_vk(vk: u16) -> (u16, bool) {
    let raw = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_EX) };
    let scan = (raw & 0xFF) as u16;
    let extended = (raw >> 8) == 0xE0 || (raw >> 8) == 0xE1;
    if scan == 0 {
        // Fall back to the plain mapping for keys without an EX entry.
        (unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16, false)
    } else {
        (scan, extended)
    }
}

pub fn is_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Returns true only on the frame a key goes from up to down.
pub fn pressed(vk: u16, was_down: &mut bool) -> bool {
    let down = is_down(vk);
    let edge = down && !*was_down;
    *was_down = down;
    edge
}

pub fn is_modifier(vk: u16) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0x14)
}

pub fn is_mouse_button(vk: u16) -> bool {
    (0x01..=0x06).contains(&vk)
}

pub fn key_label_vk(vk: u16) -> String {
    match vk {
        0x01 => "M1".into(),
        0x02 => "M2".into(),
        0x03 => "CANCEL".into(),
        0x04 => "M3".into(),
        0x05 => "M4".into(),
        0x06 => "M5".into(),
        0x08 => "BACKSPACE".into(),
        0x09 => "TAB".into(),
        0x0D => "ENTER".into(),
        0x10 => "SHIFT".into(),
        0x11 => "CTRL".into(),
        0x12 => "ALT".into(),
        0x14 => "CAPS".into(),
        0x1B => "ESC".into(),
        0x20 => "SPACE".into(),
        0x21 => "PGUP".into(),
        0x22 => "PGDN".into(),
        0x23 => "END".into(),
        0x24 => "HOME".into(),
        0x25 => "LEFT".into(),
        0x26 => "UP".into(),
        0x27 => "RIGHT".into(),
        0x28 => "DOWN".into(),
        0x2C => "PRTSC".into(),
        0x2D => "INS".into(),
        0x2E => "DEL".into(),
        0x5B => "LWIN".into(),
        0x5C => "RWIN".into(),
        0x90 => "NUMLOCK".into(),
        0x91 => "SCROLL".into(),
        vk @ 0x30..=0x39 => char::from(vk as u8).to_string(),
        vk @ 0x41..=0x5A => char::from(vk as u8).to_string(),
        vk @ 0x60..=0x69 => format!("NUM{}", vk - 0x60),
        vk @ 0x70..=0x7B => format!("F{}", vk - 0x6F),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        other => format!("VK {other:02X}"),
    }
}

// ---------------------------------------------------------------------------
// Input injection
// ---------------------------------------------------------------------------

fn key_input(scancode: u16, extended: bool, flags: u32) -> INPUT {
    let mut dw_flags = KEYEVENTF_SCANCODE | flags;
    if extended {
        dw_flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: scancode,
                dwFlags: dw_flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(input: &INPUT) {
    unsafe {
        let size = std::mem::size_of::<INPUT>() as i32;
        if SendInput(1, input, size) == 0 {
            // A single retry covers the rare partial delivery on a busy queue.
            std::thread::sleep(std::time::Duration::from_millis(1));
            SendInput(1, input, size);
        }
    }
}

pub fn send_down(scancode: u16, extended: bool) {
    send(&key_input(scancode, extended, 0));
}

pub fn send_up(scancode: u16, extended: bool) {
    send(&key_input(scancode, extended, KEYEVENTF_KEYUP));
}

/// Releases the given virtual key.
pub fn release_vk(vk: u16) {
    let (scan, extended) = scan_for_vk(vk);
    send_up(scan, extended);
}

// ---------------------------------------------------------------------------
// Process resource meter
// ---------------------------------------------------------------------------

pub struct CpuMeter {
    last_cpu: u64,
    last_wall: Instant,
    cores: u64,
}

impl CpuMeter {
    pub fn new() -> Self {
        Self {
            last_cpu: process_cpu_100ns(),
            last_wall: Instant::now(),
            cores: std::thread::available_parallelism()
                .map(|n| n.get() as u64)
                .unwrap_or(1),
        }
    }

    /// Returns (cpu in per-mille of the whole machine, working set in MB).
    pub fn sample(&mut self) -> (u64, u64) {
        let cpu = process_cpu_100ns();
        let now = Instant::now();
        let wall_100ns = now.duration_since(self.last_wall).as_nanos() as u64 / 100;

        let permille = if wall_100ns == 0 {
            0
        } else {
            cpu.saturating_sub(self.last_cpu) * 1000 / wall_100ns / self.cores.max(1)
        };

        self.last_cpu = cpu;
        self.last_wall = now;
        (permille, working_set_mb())
    }
}

fn filetime_to_u64(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

fn process_cpu_100ns() -> u64 {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return 0;
    }
    filetime_to_u64(kernel) + filetime_to_u64(user)
}

// `K32GetProcessMemoryInfo` lives in the ProcessStatus feature, which this
// project does not enable. Resolve it at runtime from kernel32 instead.
#[repr(C)]
struct MemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

type GetProcessMemoryInfoFn =
    unsafe extern "system" fn(HANDLE, *mut MemoryCounters, u32) -> i32;

fn memory_info_fn() -> Option<GetProcessMemoryInfoFn> {
    static CACHE: std::sync::OnceLock<Option<GetProcessMemoryInfoFn>> = std::sync::OnceLock::new();

    *CACHE.get_or_init(|| unsafe {
        let module = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, c"K32GetProcessMemoryInfo".as_ptr() as *const u8)?;
        Some(std::mem::transmute::<_, GetProcessMemoryInfoFn>(proc))
    })
}

fn working_set_mb() -> u64 {
    let Some(func) = memory_info_fn() else {
        return 0;
    };

    let mut counters = MemoryCounters {
        cb: std::mem::size_of::<MemoryCounters>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
    };

    let ok = unsafe {
        func(
            GetCurrentProcess(),
            &mut counters,
            std::mem::size_of::<MemoryCounters>() as u32,
        )
    };
    if ok == 0 {
        0
    } else {
        (counters.working_set_size as u64) / (1024 * 1024)
    }
}

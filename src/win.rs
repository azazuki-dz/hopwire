use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, VK_F6, VK_OEM_2, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    SetWindowsHookExW, TranslateMessage, HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_SYSKEYDOWN,
};

use crate::state::Shared;

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

/// True when the window currently in the foreground belongs to the Roblox player.
pub fn is_roblox_foreground() -> bool {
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

/// Installs global low-level keyboard and mouse hooks on a dedicated thread.
pub fn spawn_input_hooks(shared: Arc<Shared>) {
    let _ = SHARED.set(shared);

    thread::spawn(|| unsafe {
        let hinst = GetModuleHandleW(std::ptr::null()) as HINSTANCE;
        let _keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hinst, 0);
        let _mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hinst, 0);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let pressed = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);

        if pressed {
            if let Some(shared) = SHARED.get() {
                // The slash key is matched by its physical position (scan code)
                // as well: keyboard layouts map "/" to different virtual keys.
                let is_slash = kb.vkCode as u16 == VK_OEM_2 || kb.scanCode == 0x35;

                if is_slash {
                    // "/" opens the chat: hold all jumps until the user is back.
                    if is_roblox_foreground() {
                        shared.set_paused(true);
                    }
                } else {
                    match kb.vkCode as u16 {
                        VK_F6 => {
                            shared.toggle_enabled();
                        }
                        VK_RETURN => {
                            // Enter opens the chat (pause) and sends the message
                            // (resume), so it mirrors the chat state.
                            if is_roblox_foreground() {
                                let paused = shared.paused();
                                shared.set_paused(!paused);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, _lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && wparam as u32 == WM_LBUTTONDOWN {
        if let Some(shared) = SHARED.get() {
            if shared.paused() && is_roblox_foreground() {
                shared.set_paused(false);
            }
        }
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, _lparam) }
}

/// Sends the jump key while Roblox is focused and the chat guard is idle.
pub fn spawn_jump_worker(shared: Arc<Shared>) {
    thread::spawn(move || {
        let mut last_jump = Instant::now();
        loop {
            // Poll finer at very low intervals so the timing stays accurate.
            let poll = (shared.jump_period_ms() / 4).clamp(5, 40);
            thread::sleep(Duration::from_millis(poll));

            if !shared.enabled() || shared.paused() || !is_roblox_foreground() {
                continue;
            }

            if last_jump.elapsed() >= Duration::from_millis(shared.jump_period_ms()) {
                // Hold the key long enough for the game to see it: at least
                // two frames at the configured FPS, never under 35 ms.
                send_jump(shared.hold_ms());
                shared.note_jump();
                last_jump = Instant::now();
            }
        }
    });
}

fn send_jump(hold_ms: u64) {
    fn key(flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: 0x39, // physical scan code of Space
                    dwFlags: KEYEVENTF_SCANCODE | flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    unsafe {
        SendInput(1, &key(0), std::mem::size_of::<INPUT>() as i32);
        thread::sleep(Duration::from_millis(hold_ms));
        SendInput(1, &key(KEYEVENTF_KEYUP), std::mem::size_of::<INPUT>() as i32);
    }
}

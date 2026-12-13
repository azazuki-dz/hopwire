use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Hopwire";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open(access: u32) -> Option<HKEY> {
    let key = wide(RUN_KEY);
    let mut handle: HKEY = std::ptr::null_mut();
    let result = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, access, &mut handle) };
    (result == 0).then_some(handle)
}

/// True when Hopwire is registered to start with Windows.
pub fn enabled() -> bool {
    let Some(handle) = open(KEY_QUERY_VALUE) else {
        return false;
    };
    let name = wide(VALUE_NAME);
    let mut kind = 0;
    let mut size = 0u32;
    let result = unsafe {
        RegQueryValueExW(
            handle,
            name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(handle) };
    result == 0
}

/// Writes or removes the Run entry. Returns true when the registry state
/// matches the request afterwards.
pub fn set_enabled(on: bool) -> bool {
    let Some(handle) = open(KEY_SET_VALUE) else {
        return false;
    };
    let name = wide(VALUE_NAME);

    let result = if on {
        let Ok(exe) = std::env::current_exe() else {
            unsafe { RegCloseKey(handle) };
            return false;
        };
        let command = wide(&format!("\"{}\"", exe.display()));
        unsafe {
            RegSetValueExW(
                handle,
                name.as_ptr(),
                0,
                REG_SZ,
                command.as_ptr() as *const u8,
                (command.len() * 2) as u32,
            )
        }
    } else {
        let result = unsafe { RegDeleteValueW(handle, name.as_ptr()) };
        if result == ERROR_FILE_NOT_FOUND { 0 } else { result }
    };

    unsafe { RegCloseKey(handle) };
    result == 0
}

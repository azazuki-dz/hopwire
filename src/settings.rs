use std::path::PathBuf;

use crate::state::{KeyStyle, Shared, TriggerMode};

fn settings_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Hopwire")
            .join("settings.conf"),
    )
}

/// Loads the last session's settings. Missing or malformed values keep defaults.
pub fn load(shared: &Shared) {
    let Some(path) = settings_path() else { return };
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };

    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "interval_ms" => parse(value, |v| shared.set_interval_ms(v)),
            "fps" => parse(value, |v| shared.set_fps(v)),
            "key_style" => parse(value, |v| shared.set_key_style(KeyStyle::from_u64(v))),
            "trigger" => parse(value, |v| shared.set_trigger(TriggerMode::from_u64(v))),
            "jump_key" => parse(value, |v| shared.set_jump_key(v as u16)),
            "hotkey" => parse(value, |v| shared.set_hotkey(v as u16)),
            "chat_guard" => shared.set_chat_guard(value == "1"),
            "start_minimized" => shared.set_start_minimized(value == "1"),
            "enabled" => shared.set_enabled(value == "1"),
            _ => {}
        }
    }
}

fn parse(value: &str, apply: impl FnOnce(u64)) {
    if let Ok(parsed) = value.parse::<u64>() {
        apply(parsed);
    }
}

pub fn save(shared: &Shared) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let text = format!(
        "interval_ms={}\nfps={}\nkey_style={}\ntrigger={}\njump_key={}\nhotkey={}\nchat_guard={}\nstart_minimized={}\nenabled={}\n",
        shared.interval_ms(),
        shared.fps(),
        shared.key_style().as_u64(),
        shared.trigger().as_u64(),
        shared.jump_key(),
        shared.hotkey(),
        u8::from(shared.chat_guard()),
        u8::from(shared.start_minimized()),
        u8::from(shared.enabled()),
    );
    let _ = std::fs::write(path, text);
}

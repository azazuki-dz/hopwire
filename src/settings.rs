use std::path::PathBuf;

use crate::state::Shared;

fn settings_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Hopwire").join("settings.json"))
}

/// Loads the last session's settings so the app starts where it left off.
pub fn load(shared: &Shared) {
    let Some(path) = settings_path() else { return };
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };

    if let Some(value) = number(&text, "interval_ms") {
        shared.set_interval_ms(value);
    }
    if let Some(value) = number(&text, "fps") {
        shared.set_fps(value);
    }
    if let Some(value) = boolean(&text, "enabled") {
        shared.set_enabled(value);
    }
    if let Some(value) = boolean(&text, "key_hold") {
        shared.set_key_hold(value);
    }
}

pub fn save(shared: &Shared) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let text = format!(
        "{{\n  \"interval_ms\": {},\n  \"fps\": {},\n  \"key_hold\": {},\n  \"enabled\": {}\n}}\n",
        shared.interval_ms(),
        shared.fps(),
        shared.key_hold(),
        shared.enabled()
    );
    let _ = std::fs::write(path, text);
}

/// Minimal reader for the flat JSON this app writes itself.
fn number(text: &str, key: &str) -> Option<u64> {
    let rest = text.split(&format!("\"{key}\"")).nth(1)?;
    let rest = rest.split(':').nth(1)?;
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn boolean(text: &str, key: &str) -> Option<bool> {
    let rest = text.split(&format!("\"{key}\"")).nth(1)?;
    let rest = rest.split(':').nth(1)?.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

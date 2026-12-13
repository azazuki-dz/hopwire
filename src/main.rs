#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod engine;
mod icon;
mod input;
mod settings;
mod state;
mod theme;
mod tray;

use std::sync::Arc;

use eframe::egui;

pub const APP_VERSION: &str = "2.0.0-beta.4";

fn main() -> eframe::Result {
    if !single_instance() {
        return Ok(());
    }

    let shared = Arc::new(state::Shared::new());
    settings::load(&shared);

    let icon = egui::IconData {
        rgba: icon::rgba(64),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Hopwire")
            .with_inner_size([460.0, 360.0])
            .with_resizable(false)
            .with_visible(!shared.start_minimized())
            .with_decorations(false)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    input::spawn_physical_key_watch(shared.clone());
    engine::spawn(shared.clone());

    eframe::run_native(
        "Hopwire",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shared)))),
    )
}

/// One Hopwire per session: an existing main window means a second launch
/// would fight over the same hotkey and jump key.
fn single_instance() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "Hopwire\0".encode_utf16().collect();
    unsafe { FindWindowW(std::ptr::null(), title.as_ptr()).is_null() }
}

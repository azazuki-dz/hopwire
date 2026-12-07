#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod icon;
mod settings;
mod state;
mod theme;
mod tray;
mod win;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    let shared = Arc::new(state::Shared::new());
    win::spawn_input_hooks(shared.clone());
    win::spawn_jump_worker(shared.clone());

    let icon = egui::IconData {
        rgba: icon::rgba(64),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Hopwire")
            .with_inner_size([380.0, 775.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    eframe::run_native(
        "Hopwire",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shared)))),
    )
}

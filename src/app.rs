use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Layout,
    Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, ViewportCommand,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::autostart;
use crate::settings;
use crate::state::Shared;
use crate::theme::{self, ACCENT, AMBER, BG, BORDER, DIM, MUTED, OFF, SURFACE, SURFACE_2, TEXT};
use crate::tray::{Tray, TrayEvent};
use crate::win;

const RED: Color32 = Color32::from_rgb(0xF2, 0x6B, 0x5C);

pub struct App {
    shared: Arc<Shared>,
    tray: Option<Tray>,
    hidden: bool,
    quitting: bool,
    window_styled: bool,
    interval_text: String,
    fps_text: String,
    autostart: bool,
    saved: (u64, u64, bool, bool),
    last_height: f32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Arc<Shared>) -> Self {
        theme::install(&cc.egui_ctx);
        settings::load(&shared);
        let saved = (
            shared.interval_ms(),
            shared.fps(),
            shared.key_hold(),
            shared.enabled(),
        );
        Self {
            tray: Tray::new(shared.enabled()),
            interval_text: shared.interval_ms().to_string(),
            fps_text: shared.fps().to_string(),
            autostart: autostart::enabled(),
            saved,
            last_height: 0.0,
            shared,
            hidden: false,
            quitting: false,
            window_styled: false,
        }
    }

    fn persist_if_changed(&mut self) {
        let current = (
            self.shared.interval_ms(),
            self.shared.fps(),
            self.shared.key_hold(),
            self.shared.enabled(),
        );
        if current != self.saved {
            settings::save(&self.shared);
            self.saved = current;
        }
    }

    fn titlebar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 60.0).max(0.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::drag());

            if response.drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }

            let painter = ui.painter();
            let logo =
                Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(18.0));
            draw_logo(painter, logo);
            painter.text(
                pos2(logo.right() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                "HOPWIRE",
                FontId::new(10.5, FontFamily::Monospace),
                MUTED,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if window_button(ui, WindowAction::Close).clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
                    self.hidden = true;
                }
                if window_button(ui, WindowAction::Minimize).clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let repaint = if self.shared.enabled()
            && !self.shared.paused()
            && win::is_roblox_foreground()
        {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(150)
        };
        ctx.request_repaint_after(repaint);

        if !self.window_styled {
            self.window_styled = true;
            round_window_corners();
        }

        if let Some(tray) = &mut self.tray {
            for event in tray.poll() {
                match event {
                    TrayEvent::Open => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                        self.hidden = false;
                    }
                    TrayEvent::Toggle(enabled) => self.shared.set_enabled(enabled),
                    TrayEvent::Quit => {
                        self.quitting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            tray.sync_toggle(self.shared.enabled());
            tray.sync_tooltip(tooltip(&self.shared));
        }

        if !self.hidden && !self.quitting && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.hidden = true;
        }

        self.persist_if_changed();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let output = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .fill(BG)
                    .inner_margin(Margin::symmetric(22, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        self.titlebar(ui);
                        ui.add_space(24.0);
                        status(&self.shared, ui);
                        ui.add_space(20.0);
                        divider(ui);
                        ui.add_space(14.0);
                        toggle_row(&self.shared, ui);
                        ui.add_space(18.0);
                        self.speed_section(ui);
                        ui.add_space(16.0);
                        self.fps_section(ui);
                        ui.add_space(18.0);
                        chat_guard(ui);
                        ui.add_space(12.0);
                        self.autostart_row(ui);
                        ui.add_space(12.0);
                        footer(&self.shared, ui);
                    });
            });

        // The window height follows the content, so the layout is never
        // clipped no matter the DPI scaling or font metrics.
        let desired = output.content_size.y.ceil() + 1.0;
        if (desired - self.last_height).abs() > 2.0 {
            let monitor = ui.ctx().input(|i| i.viewport().monitor_size);
            let max_height = monitor.map(|size| size.y - 60.0).unwrap_or(2000.0);
            let height = desired.min(max_height).max(300.0);
            if (height - self.last_height).abs() > 2.0 {
                self.last_height = height;
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::InnerSize(vec2(380.0, height)));
            }
        }
    }
}

impl App {
    fn speed_section(&mut self, ui: &mut Ui) {
        let shared = &self.shared;
        let mut value = shared.interval_ms();

        section_label(ui, "INTERVAL", Some("How often a jump is sent while Roblox is focused"));

        ui.horizontal(|ui| {
            let response = number_field(ui, &mut self.interval_text, 62.0, "ms");
            if response.has_focus() {
                let cleaned: String = self
                    .interval_text
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .take(4)
                    .collect();
                if cleaned != self.interval_text {
                    self.interval_text = cleaned;
                }
            } else {
                self.interval_text = shared.interval_ms().to_string();
            }

            if response.changed() {
                if let Ok(parsed) = self.interval_text.parse::<u64>() {
                    shared.set_interval_ms(parsed);
                }
            }
            if response.lost_focus() {
                shared.set_interval_ms(
                    self.interval_text.parse::<u64>().unwrap_or(shared.interval_ms()),
                );
            }

            ui.add_space(2.0);
            ui.label(
                RichText::new(format!(
                    "≈ {:.1} jumps/s",
                    1000.0 / shared.jump_period_ms().max(1) as f32
                ))
                .font(theme::mono(9.5))
                .color(MUTED),
            )
            .on_hover_text("Based on the interval and the key hold time at this FPS");

            let level = speed_level(shared.interval_ms(), shared.fps());
            if level > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let color = if level == 2 { RED } else { AMBER };
                    let t = ui
                        .ctx()
                        .animate_bool_with_time(ui.scope_id().with("speed-warning"), true, 0.18);
                    ui.label(
                        RichText::new(if level == 2 { "TOO FAST" } else { "FAST" })
                            .font(theme::mono(9.0))
                            .color(color.gamma_multiply(t)),
                    );
                });
            }
        });

        ui.add_space(6.0);
        interval_slider(ui, &mut value);
        shared.set_interval_ms(value);

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("50 ms").font(theme::mono(9.0)).color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("2 s").font(theme::mono(9.0)).color(DIM));
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("KEY STYLE")
                    .font(theme::mono(9.5))
                    .color(DIM),
            )
            .on_hover_text(
                "Tap: shortest press. Hold: keeps the key down longer, better for low FPS.",
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip(ui, "HOLD", shared.key_hold()).clicked() {
                    shared.set_key_hold(true);
                }
                if chip(ui, "TAP", !shared.key_hold()).clicked() {
                    shared.set_key_hold(false);
                }
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("{} ms key", shared.hold_ms()))
                        .font(theme::mono(9.0))
                        .color(DIM),
                );
            });
        });
    }

    fn fps_section(&mut self, ui: &mut Ui) {
        let shared = &self.shared;

        section_label(
            ui,
            "GAME FPS",
            Some("Frames per second the game runs at - used for the safe-speed hint"),
        );

        ui.horizontal(|ui| {
            let response = number_field(ui, &mut self.fps_text, 46.0, "fps");
            if response.has_focus() {
                let cleaned: String = self
                    .fps_text
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .take(3)
                    .collect();
                if cleaned != self.fps_text {
                    self.fps_text = cleaned;
                }
            }
            if response.changed() {
                if let Ok(parsed) = self.fps_text.parse::<u64>() {
                    shared.set_fps(parsed);
                }
            }
            if response.lost_focus() {
                shared.set_fps(self.fps_text.parse::<u64>().unwrap_or(shared.fps()));
            }
            if !response.has_focus() {
                self.fps_text = shared.fps().to_string();
            }

            ui.add_space(6.0);
            for fps in [30, 60, 120, 144, 240] {
                if chip(ui, &fps.to_string(), shared.fps() == fps).clicked() {
                    shared.set_fps(fps);
                    self.fps_text = fps.to_string();
                }
            }
        });

        ui.add_space(8.0);
        let recommended = recommended_ms(shared.fps());
        let interval = shared.interval_ms();

        egui::Frame::NONE
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} fps · recommended", shared.fps()))
                            .font(theme::sans(11.0))
                            .color(MUTED),
                    );
                    ui.label(
                        RichText::new(format!("{recommended} ms"))
                            .font(theme::mono_semi(11.0))
                            .color(TEXT),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if interval != recommended
                            && action_chip(ui, "USE").clicked()
                        {
                            shared.set_interval_ms(recommended);
                        }
                    });
                });

                let level = speed_level(interval, shared.fps());
                let message = match level {
                    2 => Some((
                        RED,
                        if interval < 100 {
                            "Very fast - presses may overlap; only use if the game keeps up"
                                .to_owned()
                        } else {
                            "Too fast for this FPS - jumps may be dropped or feel jittery"
                                .to_owned()
                        },
                    )),
                    1 => Some((
                        AMBER,
                        "Close to the limit - slightly slower is usually smoother".to_owned(),
                    )),
                    _ => None,
                };

                if let Some((color, text)) = message {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(5.0, 12.0), Sense::hover());
                        ui.painter().circle_filled(
                            pos2(rect.left() + 2.0, rect.center().y),
                            1.8,
                            color,
                        );
                        ui.add_space(2.0);
                        ui.label(RichText::new(text).font(theme::sans(10.5)).color(color));
                    });
                }
            });
    }

    fn autostart_row(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let clicked = checkbox(ui, self.autostart).clicked();
            ui.add_space(2.0);
            let label = ui.add(
                egui::Label::new(
                    RichText::new("Start with Windows")
                        .font(theme::sans(11.5))
                        .color(MUTED),
                )
                .sense(Sense::click()),
            );

            if clicked || label.clicked() {
                let next = !self.autostart;
                // Only flip the shown state when the registry write worked.
                if autostart::set_enabled(next) {
                    self.autostart = next;
                }
            }
        });
    }
}

fn recommended_ms(fps: u64) -> u64 {
    let fps = fps.max(10) as f32;
    let raw = 6000.0 / fps + 250.0;
    let rounded = (raw / 50.0).round() * 50.0;
    (rounded as u64).clamp(300, 1500)
}

fn speed_level(interval: u64, fps: u64) -> u8 {
    let recommended = recommended_ms(fps);
    if interval < recommended * 7 / 10 {
        2
    } else if interval < recommended {
        1
    } else {
        0
    }
}

fn tooltip(shared: &Shared) -> &'static str {
    if !shared.enabled() {
        "Hopwire · Off"
    } else if shared.paused() {
        "Hopwire · Paused (chat)"
    } else if win::is_roblox_foreground() {
        "Hopwire · Jumping"
    } else {
        "Hopwire · Waiting for Roblox"
    }
}

fn round_window_corners() {
    let title: Vec<u16> = "Hopwire\0".encode_utf16().collect();

    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return;
        }

        let preference = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &preference as *const _ as *const _,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

fn status(shared: &Shared, ui: &mut Ui) {
    let enabled = shared.enabled();
    let paused = shared.paused();
    let roblox = win::is_roblox_foreground();

    let (title, subtitle, color) = if !enabled {
        (
            "Off",
            "Flip the switch or press F6 to start".to_owned(),
            OFF,
        )
    } else if paused {
        (
            "Paused",
            "Chat guard - send the message or click to resume".to_owned(),
            AMBER,
        )
    } else if roblox {
        (
            "Jumping",
            format!(
                "Roblox is focused - one jump every {} ms",
                shared.interval_ms()
            ),
            ACCENT,
        )
    } else {
        (
            "Waiting",
            "Jumps start when Roblox is the front window".to_owned(),
            MUTED,
        )
    };

    ui.label(RichText::new("STATUS").font(theme::mono(9.5)).color(DIM));
    ui.add_space(7.0);

    ui.horizontal(|ui| {
        status_dot(ui, shared, color, enabled && roblox && !paused);
        ui.add_space(4.0);
        ui.label(RichText::new(title).font(theme::semi(27.0)).color(color));
    });

    ui.add_space(2.0);
    ui.label(RichText::new(subtitle).font(theme::sans(11.5)).color(MUTED));
}

fn status_dot(ui: &mut Ui, shared: &Shared, color: Color32, jumping: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 32.0), Sense::hover());
    let center = pos2(rect.left() + 6.0, rect.center().y);

    if jumping {
        let interval = shared.interval_ms().max(1);
        let since = shared.now_ms().saturating_sub(shared.last_jump_ms());
        let phase = (since as f32 / interval as f32).min(1.0);
        let alpha = ((1.0 - phase) * 150.0) as u8;
        ui.painter().circle_filled(
            center,
            3.5 + phase * 6.5,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
        );
    }

    ui.painter().circle_filled(center, 3.5, color);
}

fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, BORDER));
}

fn section_label(ui: &mut Ui, text: &str, hint: Option<&str>) {
    let label = ui.label(RichText::new(text).font(theme::mono(9.5)).color(DIM));
    if let Some(hint) = hint {
        label.on_hover_text(hint);
    }
    ui.add_space(7.0);
}

fn toggle_row(shared: &Shared, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Auto Jump").font(theme::semi(15.0)).color(TEXT));
            ui.add_space(3.0);
            ui.label(
                RichText::new("F6 toggles anywhere")
                    .font(theme::mono(9.0))
                    .color(DIM),
            );
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, shared.enabled()).clicked() {
                shared.set_enabled(!shared.enabled());
            }
        });
    });
}

fn toggle_switch(ui: &mut Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(48.0, 26.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(response.id, on, 0.16);

    let track = lerp_color(Color32::from_rgb(0x26, 0x2A, 0x30), ACCENT, t);
    let knob = lerp_color(Color32::from_rgb(0xC4, 0xCA, 0xD2), BG, t);
    let knob_x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(13), track);
    painter.circle_filled(pos2(knob_x, rect.center().y), 8.5, knob);

    response
}

fn interval_slider(ui: &mut Ui, value: &mut u64) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click_and_drag());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    const MIN: f32 = crate::state::MIN_INTERVAL_MS as f32;
    const MAX: f32 = crate::state::MAX_INTERVAL_MS as f32;
    let pad = 7.0;
    let track_width = rect.width() - pad * 2.0;

    if let Some(pointer) = response.interact_pointer_pos() {
        if response.clicked() || response.dragged() {
            let t = ((pointer.x - rect.left() - pad) / track_width).clamp(0.0, 1.0);
            let raw = MIN + t * (MAX - MIN);
            *value = ((raw / 10.0).round() * 10.0) as u64;
        }
    }

    let t = ((*value as f32 - MIN) / (MAX - MIN)).clamp(0.0, 1.0);
    let x = rect.left() + pad + t * track_width;
    let center = pos2(x, rect.center().y);
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));

    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(2), SURFACE_2);
    painter.rect_filled(
        Rect::from_min_max(track.min, pos2(x, track.max.y)),
        CornerRadius::same(2),
        ACCENT,
    );

    for tick in [250.0, 500.0, 1000.0, 1500.0] {
        let tx = rect.left() + pad + ((tick - MIN) / (MAX - MIN)) * track_width;
        painter.circle_filled(
            pos2(tx, track.center().y),
            1.2,
            Color32::from_rgb(0x3B, 0x40, 0x47),
        );
    }

    let radius = if response.hovered() || response.dragged() {
        7.5
    } else {
        6.5
    };
    painter.circle_filled(center, radius, ACCENT);
    painter.circle_filled(center, radius - 3.0, BG);
}

fn number_field(ui: &mut Ui, text: &mut String, width: f32, suffix: &str) -> Response {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(
                    TextEdit::singleline(text)
                        .frame(egui::Frame::NONE)
                        .font(theme::mono_semi(13.0))
                        .text_color(TEXT)
                        .desired_width(width)
                        .margin(Margin::ZERO),
                );
                ui.label(RichText::new(suffix).font(theme::mono(9.0)).color(DIM));
                response
            })
            .inner
        })
        .inner
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 22.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(response.id, selected, 0.14);

    let bg = lerp_color(SURFACE_2, ACCENT, t);
    let fg = lerp_color(MUTED, BG, t);

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    if t < 0.5 {
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::mono_semi(10.0),
        fg,
    );

    response
}

fn action_chip(ui: &mut Ui, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 20.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), SURFACE_2);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0, if hovered { ACCENT } else { BORDER }),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::mono_semi(9.0),
        if hovered { ACCENT } else { MUTED },
    );

    response
}

fn checkbox(ui: &mut Ui, checked: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(response.id, checked, 0.14);

    let fill = lerp_color(SURFACE_2, ACCENT, t);
    let border = lerp_color(BORDER, ACCENT, t);

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    if t > 0.2 {
        let center = rect.center();
        let stroke = Stroke::new(1.4, BG.gamma_multiply(t));
        painter.line_segment(
            [
                center + vec2(-3.0, 0.2),
                center + vec2(-0.8, 2.5),
            ],
            stroke,
        );
        painter.line_segment(
            [
                center + vec2(-0.8, 2.5),
                center + vec2(3.2, -2.4),
            ],
            stroke,
        );
    }

    response
}

fn chat_guard(ui: &mut Ui) {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                keycap(ui, "/");
                ui.add_space(2.0);
                ui.label(
                    RichText::new("holds jumps while you type in chat")
                        .font(theme::sans(11.0))
                        .color(MUTED),
                );
            });

            ui.add_space(6.0);

            ui.horizontal(|ui| {
                keycap(ui, "Enter");
                keycap(ui, "Click");
                ui.label(RichText::new("resumes").font(theme::sans(11.0)).color(MUTED));
            });
        });
}

fn keycap(ui: &mut Ui, label: &str) {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::new(9.5, FontFamily::Monospace), TEXT);
    let size = galley.size() + vec2(10.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

    ui.painter()
        .rect_filled(rect, CornerRadius::same(4), SURFACE_2);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, TEXT);
}

fn footer(shared: &Shared, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(5.0, 10.0), Sense::hover());
        ui.painter().circle_filled(
            pos2(rect.left() + 2.0, rect.center().y),
            1.8,
            Color32::from_rgb(0x39, 0x3E, 0x45),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new("ROBLOX FOREGROUND ONLY")
                .font(theme::mono(8.5))
                .color(DIM),
        );
        ui.label(
            RichText::new(format!("· {} jumps", shared.jump_count()))
                .font(theme::mono(8.5))
                .color(DIM),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .font(theme::mono(8.5))
                    .color(DIM),
            );
        });
    });
}

enum WindowAction {
    Minimize,
    Close,
}

fn window_button(ui: &mut Ui, action: WindowAction) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let color = if hovered { TEXT } else { MUTED };

    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), SURFACE_2);
    }

    let center = rect.center();
    match action {
        WindowAction::Minimize => {
            ui.painter().line_segment(
                [
                    pos2(center.x - 4.0, center.y + 0.5),
                    pos2(center.x + 4.0, center.y + 0.5),
                ],
                Stroke::new(1.3, color),
            );
        }
        WindowAction::Close => {
            ui.painter().line_segment(
                [center + vec2(-3.5, -3.5), center + vec2(3.5, 3.5)],
                Stroke::new(1.3, color),
            );
            ui.painter().line_segment(
                [center + vec2(3.5, -3.5), center + vec2(-3.5, 3.5)],
                Stroke::new(1.3, color),
            );
        }
    }

    response
}

fn draw_logo(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::same(5), ACCENT);

    let center = rect.center();
    let s = rect.width() * 0.27;
    let stroke = Stroke::new(1.8, BG);

    painter.line_segment(
        [
            center + vec2(-s, s * 0.15),
            center + vec2(0.0, -s * 0.65),
        ],
        stroke,
    );
    painter.line_segment(
        [
            center + vec2(s, s * 0.15),
            center + vec2(0.0, -s * 0.65),
        ],
        stroke,
    );
    painter.line_segment(
        [
            center + vec2(0.0, -s * 0.2),
            center + vec2(0.0, s * 0.8),
        ],
        stroke,
    );
}

fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
        channel(from.a(), to.a()),
    )
}

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, ViewportCommand,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::input::{self, ForegroundCache};
use crate::state::{KeyStyle, Shared, TriggerMode, MAX_INTERVAL_MS, MIN_INTERVAL_MS};
use crate::theme::{
    self, AMBER, BG, BLUE, BORDER, HOVER, INSET, LED_OFF, MUTED, TEXT, TEXT2, WAITING, WARN,
};
use crate::tray::{Tray, TrayEvent};
use crate::{APP_VERSION, autostart, settings};

const RAIL_SLOTS: usize = 20;
const RAIL_WINDOW_MS: u64 = 600;
const FACE_HEIGHT: f32 = 92.0;

type Snapshot = (u64, u64, u64, u64, u16, u16, bool, bool, bool);

pub struct App {
    shared: Arc<Shared>,
    tray: Option<Tray>,
    hidden: bool,
    quitting: bool,
    window_styled: bool,
    startup_done: bool,
    interval_text: String,
    fps_text: String,
    autostart: bool,
    saved: Snapshot,
    rail: [u64; RAIL_SLOTS],
    seen_jumps: u64,
    fg_cache: Option<ForegroundCache>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Arc<Shared>) -> Self {
        theme::install(&cc.egui_ctx);
        let saved = snapshot(&shared);
        Self {
            tray: Tray::new(shared.enabled()),
            interval_text: shared.interval_ms().to_string(),
            fps_text: shared.fps().to_string(),
            autostart: autostart::enabled(),
            saved,
            rail: [0; RAIL_SLOTS],
            seen_jumps: shared.jump_count(),
            fg_cache: None,
            shared,
            hidden: false,
            quitting: false,
            window_styled: false,
            startup_done: false,
        }
    }

    fn persist_if_changed(&mut self) {
        let current = snapshot(&self.shared);
        if current != self.saved {
            settings::save(&self.shared);
            self.saved = current;
        }
    }

    /// Asks the engine to release any held key, waits briefly for it, then
    /// closes the window.
    fn quit(&mut self, ctx: &egui::Context) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        self.shared.set_stopping(true);
        let deadline = std::time::Instant::now() + Duration::from_millis(150);
        while !self.shared.engine_stopped() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn title_band(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 92.0).max(0.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::drag());

            if response.drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }

            let mut quit = false;
            response.context_menu(|ui| {
                if ui.button("Quit Hopwire").clicked() {
                    quit = true;
                    ui.close();
                }
            });
            if quit {
                self.quit(ui.ctx());
            }

            let painter = ui.painter();
            let logo =
                Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), Vec2::splat(16.0));
            draw_logo(painter, logo);
            painter.text(
                pos2(logo.right() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                "HOPWIRE",
                FontId::new(10.0, egui::FontFamily::Monospace),
                TEXT2,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if window_button(ui, WindowAction::Close).clicked() {
                    self.shared.set_capture(0);
                    ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
                    self.hidden = true;
                }
                if window_button(ui, WindowAction::Minimize).clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                if power_button(ui, self.shared.enabled()).clicked() {
                    self.shared.toggle_enabled();
                }
            });
        });
    }

    fn settings_grid(&mut self, ui: &mut Ui) {
        ui.columns(2, |columns| {
            self.timing_column(&mut columns[0]);
            self.behavior_column(&mut columns[1]);
        });
    }

    fn timing_column(&mut self, ui: &mut Ui) {
        let shared = self.shared.clone();
        section_header(ui, "TIMING");

        ui.horizontal(|ui| {
            row_label(ui, "Interval");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let response = number_field(ui, &mut self.interval_text, 44.0, "ms");
                if response.has_focus() {
                    let cleaned: String = self
                        .interval_text
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(5)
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
                        self.interval_text
                            .parse::<u64>()
                            .unwrap_or(shared.interval_ms()),
                    );
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Game FPS");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let response = number_field(ui, &mut self.fps_text, 34.0, "fps");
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
                } else {
                    self.fps_text = shared.fps().to_string();
                }
                if response.changed() {
                    if let Ok(parsed) = self.fps_text.parse::<u64>() {
                        shared.set_fps(parsed);
                    }
                }
                if response.lost_focus() {
                    shared.set_fps(
                        self.fps_text.parse::<u64>().unwrap_or(shared.fps()),
                    );
                }
            });
        });
        ui.add_space(7.0);

        let recommended = Shared::recommended_ms(shared.fps());
        ui.horizontal(|ui| {
            let label = ui.label(
                RichText::new(format!("{recommended} ms recommended"))
                    .font(theme::mono(9.0))
                    .color(MUTED),
            );
            label.on_hover_text("About one jump per 30 rendered frames (30000 / FPS)");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if shared.interval_ms() != recommended
                    && link(ui, "USE", AMBER).clicked()
                {
                    shared.set_interval_ms(recommended);
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Mode").on_hover_text(
                "AUTO: jumps on a timer · BHOP: spams while you hold the jump key",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let options = [TriggerMode::Auto.label(), TriggerMode::Bhop.label()];
                if let Some(index) = segmented(ui, &options, trigger_index(shared.trigger())) {
                    shared.set_trigger(match index {
                        1 => TriggerMode::Bhop,
                        _ => TriggerMode::Auto,
                    });
                }
            });
        });
        ui.add_space(7.0);

        ui.add_enabled_ui(shared.trigger() == TriggerMode::Auto, |ui| {
            ui.horizontal(|ui| {
                row_label(ui, "Style").on_hover_text(shared.key_style().hint());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let options = [
                        KeyStyle::Tap.label(),
                        KeyStyle::Pulse.label(),
                        KeyStyle::Latch.label(),
                    ];
                    if let Some(index) =
                        segmented(ui, &options, style_index(shared.key_style()))
                    {
                        shared.set_key_style(match index {
                            0 => KeyStyle::Tap,
                            2 => KeyStyle::Latch,
                            _ => KeyStyle::Pulse,
                        });
                    }
                });
            });
        });
    }

    fn behavior_column(&mut self, ui: &mut Ui) {
        let shared = self.shared.clone();
        section_header(ui, "BEHAVIOR");

        ui.horizontal(|ui| {
            row_label(ui, "Jump key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let capturing = shared.capture() == 2;
                if capture_field(ui, &input::key_label_vk(shared.jump_key()), capturing)
                    .clicked()
                {
                    shared.set_capture(if capturing { 0 } else { 2 });
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Toggle key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let capturing = shared.capture() == 1;
                if capture_field(ui, &input::key_label_vk(shared.hotkey()), capturing).clicked() {
                    shared.set_capture(if capturing { 0 } else { 1 });
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Chat guard");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle(ui, shared.chat_guard()).clicked() {
                    shared.set_chat_guard(!shared.chat_guard());
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Start minimized");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle(ui, shared.start_minimized()).clicked() {
                    shared.set_start_minimized(!shared.start_minimized());
                }
            });
        });
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            row_label(ui, "Start with Windows");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle(ui, self.autostart).clicked() {
                    let next = !self.autostart;
                    if autostart::set_enabled(next) {
                        self.autostart = next;
                    }
                }
            });
        });
    }

    fn footer(&mut self, ui: &mut Ui) {
        let shared = self.shared.clone();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("v{APP_VERSION}"))
                    .font(theme::mono(8.5))
                    .color(MUTED),
            );
            ui.label(
                RichText::new("· MIT")
                    .font(theme::mono(8.5))
                    .color(MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "RESET", MUTED).clicked() {
                    shared.set_interval_ms(crate::state::DEFAULT_INTERVAL_MS);
                    shared.set_fps(60);
                    shared.set_key_style(KeyStyle::Pulse);
                    shared.set_trigger(TriggerMode::Auto);
                    shared.set_jump_key(0x20);
                    shared.set_hotkey(0x75);
                    shared.set_chat_guard(true);
                    shared.set_start_minimized(false);
                    shared.set_capture(0);
                }
                ui.label(
                    RichText::new("F6 TOGGLE")
                        .font(theme::mono(8.5))
                        .color(MUTED),
                );
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let roblox = input::roblox_foreground(&mut self.fg_cache);
        let jumping = self.shared.enabled() && !self.shared.paused() && roblox;
        let now = self.shared.now_ms();
        let rail_active = self
            .rail
            .iter()
            .any(|t| *t != 0 && now.saturating_sub(*t) < RAIL_WINDOW_MS + 100);
        let repaint = if self.hidden {
            150
        } else if jumping || rail_active {
            16
        } else {
            150
        };
        ctx.request_repaint_after(Duration::from_millis(repaint));

        if !self.window_styled {
            self.window_styled = true;
            round_window_corners();
        }

        if !self.startup_done {
            self.startup_done = true;
            if self.shared.start_minimized() {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.hidden = true;
            }
        }

        let mut tray_events = Vec::new();
        if let Some(tray) = &mut self.tray {
            tray_events = tray.poll();
            tray.sync_toggle(self.shared.enabled());
            tray.sync_tooltip(&tooltip(&self.shared, roblox));
        }
        for event in tray_events {
            match event {
                TrayEvent::Open => {
                    // Visible(true) alone does not restore a minimized window.
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.hidden = false;
                }
                TrayEvent::Toggle(enabled) => self.shared.set_enabled(enabled),
                TrayEvent::Quit => self.quit(ctx),
            }
        }

        if !self.hidden && !self.quitting && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.shared.set_capture(0);
            self.hidden = true;
        }

        let count = self.shared.jump_count();
        if count != self.seen_jumps {
            self.rail[(count % RAIL_SLOTS as u64) as usize] = self.shared.now_ms();
            self.seen_jumps = count;
        }

        self.persist_if_changed();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let roblox = input::roblox_foreground(&mut self.fg_cache);
        let shared = self.shared.clone();

        egui::Frame::NONE
            .fill(BG)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                self.title_band(ui);
                ui.add_space(10.0);
                face(&shared, &self.rail, roblox, ui);
                ui.add_space(8.0);
                rule(ui);
                ui.add_space(10.0);
                self.settings_grid(ui);
                ui.add_space(8.0);
                self.footer(ui);
            });
    }
}

fn snapshot(shared: &Shared) -> Snapshot {
    (
        shared.interval_ms(),
        shared.fps(),
        shared.key_style().as_u64(),
        shared.trigger().as_u64(),
        shared.jump_key(),
        shared.hotkey(),
        shared.chat_guard(),
        shared.start_minimized(),
        shared.enabled(),
    )
}

fn style_index(style: KeyStyle) -> usize {
    match style {
        KeyStyle::Tap => 0,
        KeyStyle::Pulse => 1,
        KeyStyle::Latch => 2,
    }
}

fn trigger_index(mode: TriggerMode) -> usize {
    match mode {
        TriggerMode::Auto => 0,
        TriggerMode::Bhop => 1,
    }
}

fn tooltip(shared: &Shared, roblox: bool) -> String {
    let state = if !shared.enabled() {
        "Off"
    } else if shared.paused() {
        "Paused (chat)"
    } else if roblox {
        "Jumping"
    } else {
        "Waiting for Roblox"
    };
    format!("Hopwire · {state}")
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

fn rate_text(shared: &Shared) -> String {
    let rate = 1000.0 / shared.effective_period_ms().max(1) as f32;
    if rate >= 100.0 {
        format!("{rate:.0}")
    } else {
        format!("{rate:.1}")
    }
}

fn speed_warning(shared: &Shared) -> Option<(Color32, String)> {
    let recommended = Shared::recommended_ms(shared.fps());
    let interval = shared.interval_ms();

    if shared.cpu_permille() > 50 {
        return Some((
            WARN,
            format!("CPU {:.1}% - lower the rate", shared.cpu_permille() as f32 / 10.0),
        ));
    }
    if interval < 10 {
        return Some((WARN, "EXTREME RATE - far below a game frame".to_owned()));
    }
    if interval * 2 < recommended {
        return Some((WARN, format!("TOO FAST FOR {} FPS", shared.fps())));
    }
    if interval < recommended {
        return Some((AMBER, format!("FAST FOR {} FPS", shared.fps())));
    }
    None
}

fn face(shared: &Shared, rail: &[u64; RAIL_SLOTS], roblox: bool, ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, FACE_HEIGHT), Sense::hover());
    let painter = ui.painter();

    let (word, color) = if !shared.enabled() {
        ("OFF", LED_OFF)
    } else if shared.paused() {
        ("PAUSED", BLUE)
    } else if roblox {
        ("JUMPING", AMBER)
    } else {
        ("WAITING", WAITING)
    };

    let led = pos2(rect.left() + 3.0, rect.top() + 6.0);
    painter.circle_filled(led, 3.0, color);
    painter.text(
        pos2(rect.left() + 14.0, rect.top()),
        Align2::LEFT_TOP,
        word,
        theme::mono(9.5),
        color,
    );

    let rate = rate_text(shared);
    let big = painter.layout_no_wrap(rate, theme::mono_semi(34.0), TEXT);
    let unit = painter.layout_no_wrap("jumps/s".to_owned(), theme::mono(10.5), MUTED);
    let big_pos = pos2(rect.left(), rect.top() + 18.0);
    let unit_pos = pos2(
        big_pos.x + big.size().x + 8.0,
        big_pos.y + big.size().y - unit.size().y - 3.0,
    );
    painter.galley(big_pos, big, TEXT);
    painter.galley(unit_pos, unit, MUTED);

    // The rail is a decaying shift-register of recent jumps: motion here
    // always means jumps are really being sent.
    let rail_top = rect.top() + FACE_HEIGHT - 20.0;
    let gap = 4.0;
    let slot_w = ((rect.width() - gap * (RAIL_SLOTS as f32 - 1.0)) / RAIL_SLOTS as f32).max(1.0);
    let now = shared.now_ms();
    let base = if shared.paused() { BLUE } else { AMBER };
    for (index, slot) in rail.iter().enumerate() {
        let x = rect.left() + index as f32 * (slot_w + gap);
        let slot_rect = Rect::from_min_size(pos2(x, rail_top), vec2(slot_w, 3.0));
        let age = if *slot == 0 {
            u64::MAX
        } else {
            now.saturating_sub(*slot)
        };
        let alpha = if age < RAIL_WINDOW_MS {
            1.0 - age as f32 / RAIL_WINDOW_MS as f32
        } else {
            0.0
        };
        painter.rect_filled(
            slot_rect,
            CornerRadius::same(1),
            base.gamma_multiply(0.14 + 0.86 * alpha),
        );
    }

    let right = rect.right();
    let detail = if !shared.enabled() {
        format!("{} to start", input::key_label_vk(shared.hotkey()))
    } else if shared.paused() {
        "chat guard - enter to resume".to_owned()
    } else if roblox && shared.trigger() == TriggerMode::Bhop {
        if shared.physical_held() {
            "hopping - release to stop".to_owned()
        } else {
            format!("hold {} to hop", input::key_label_vk(shared.jump_key()))
        }
    } else if roblox {
        "roblox focused".to_owned()
    } else {
        "roblox not focused".to_owned()
    };
    painter.text(
        pos2(right, rect.top()),
        Align2::RIGHT_TOP,
        detail,
        theme::mono(10.0),
        TEXT2,
    );

    let telemetry = format!(
        "CPU {:.1}% · RAM {} MB · {}/s",
        shared.cpu_permille() as f32 / 10.0,
        shared.ram_mb(),
        shared.input_per_sec()
    );
    painter.text(
        pos2(right, rect.top() + 20.0),
        Align2::RIGHT_TOP,
        telemetry,
        theme::mono(9.5),
        MUTED,
    );

    if let Some((warn_color, text)) = speed_warning(shared) {
        painter.text(
            pos2(right, rect.top() + 36.0),
            Align2::RIGHT_TOP,
            text,
            theme::mono(9.5),
            warn_color,
        );
    }
}

fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let ppp = ui.ctx().pixels_per_point();
    let y = (rect.center().y * ppp).round() / ppp;
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0, BORDER));
}

fn section_header(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::sans(10.0)).color(MUTED));
    ui.add_space(8.0);
}

fn row_label(ui: &mut Ui, text: &str) -> Response {
    ui.label(RichText::new(text).font(theme::sans(11.5)).color(TEXT2))
}

fn number_field(ui: &mut Ui, text: &mut String, width: f32, suffix: &str) -> Response {
    egui::Frame::NONE
        .fill(INSET)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(4)
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(
                    TextEdit::singleline(text)
                        .frame(egui::Frame::NONE)
                        .font(theme::mono_semi(11.5))
                        .text_color(TEXT)
                        .desired_width(width)
                        .margin(Margin::ZERO),
                );
                ui.label(RichText::new(suffix).font(theme::mono(8.5)).color(MUTED));
                response
            })
            .inner
        })
        .inner
}

fn capture_field(ui: &mut Ui, label: &str, capturing: bool) -> Response {
    let text = if capturing {
        "PRESS A KEY · ESC".to_owned()
    } else {
        label.to_owned()
    };
    let color = if capturing { AMBER } else { TEXT };
    let galley = ui
        .painter()
        .layout_no_wrap(text, theme::mono_semi(9.5), color);
    let size = galley.size() + vec2(16.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size.max(vec2(64.0, 22.0)), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let stroke = if capturing {
        Stroke::new(1.0, AMBER)
    } else if response.hovered() {
        Stroke::new(1.0, TEXT2)
    } else {
        Stroke::new(1.0, BORDER)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), INSET);
    painter.rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() * 0.5, galley, color);

    response
}

fn toggle(ui: &mut Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(response.id, on, 0.14);

    let track = lerp_color(BORDER, AMBER, t);
    let knob = lerp_color(TEXT2, BG, t);
    let knob_x = egui::lerp((rect.left() + 9.0)..=(rect.right() - 9.0), t);

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(9), track);
    painter.circle_filled(pos2(knob_x, rect.center().y), 6.0, knob);

    response
}

fn segmented(ui: &mut Ui, options: &[&str], selected: usize) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::NONE
        .fill(INSET)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(4)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (index, option) in options.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(44.0, 18.0), Sense::click());
                    let response = response.on_hover_cursor(CursorIcon::PointingHand);
                    let t = ui
                        .ctx()
                        .animate_bool_with_time(response.id, index == selected, 0.12);
                    let bg = lerp_color(Color32::TRANSPARENT, AMBER, t);
                    let fg = lerp_color(MUTED, BG, t);
                    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        option,
                        theme::mono_semi(8.5),
                        fg,
                    );
                    if response.clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

fn link(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let response = ui.add(
        egui::Label::new(RichText::new(text).font(theme::mono_semi(9.0)).color(color))
            .sense(Sense::click()),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() {
        let rect = response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, color.gamma_multiply(0.6)),
        );
    }
    response
}

fn power_button(ui: &mut Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if on { "Macro is ON - click to stop (F6)" } else { "Macro is OFF - click to start (F6)" });

    let hovered = response.hovered();
    let color = if on { AMBER } else { MUTED };
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), HOVER);
    }

    let painter = ui.painter();
    let center = rect.center();
    let radius = 5.0;
    let stroke = Stroke::new(1.4, color);

    // Standard power glyph: a ring with a gap at the top plus a stem.
    let gap = 1.2_f32;
    let start = -std::f32::consts::FRAC_PI_2 + gap / 2.0;
    let points: Vec<egui::Pos2> = (0..=24)
        .map(|index| {
            let t = index as f32 / 24.0;
            let angle = start + t * (std::f32::consts::TAU - gap);
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
    painter.line_segment(
        [
            pos2(center.x, center.y - radius - 2.0),
            pos2(center.x, center.y),
        ],
        stroke,
    );

    response
}

enum WindowAction {
    Minimize,
    Close,
}

fn window_button(ui: &mut Ui, action: WindowAction) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let color = if hovered { TEXT } else { TEXT2 };

    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), HOVER);
    }

    let center = rect.center();
    match action {
        WindowAction::Minimize => {
            ui.painter().line_segment(
                [
                    pos2(center.x - 4.0, center.y + 0.5),
                    pos2(center.x + 4.0, center.y + 0.5),
                ],
                Stroke::new(1.2, color),
            );
        }
        WindowAction::Close => {
            ui.painter().line_segment(
                [center + vec2(-3.5, -3.5), center + vec2(3.5, 3.5)],
                Stroke::new(1.2, color),
            );
            ui.painter().line_segment(
                [center + vec2(3.5, -3.5), center + vec2(-3.5, 3.5)],
                Stroke::new(1.2, color),
            );
        }
    }

    response
}

fn draw_logo(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::same(4), AMBER);

    let center = rect.center();
    let s = rect.width() * 0.27;
    let stroke = Stroke::new(1.7, BG);

    painter.line_segment(
        [center + vec2(-s, s * 0.15), center + vec2(0.0, -s * 0.65)],
        stroke,
    );
    painter.line_segment(
        [center + vec2(s, s * 0.15), center + vec2(0.0, -s * 0.65)],
        stroke,
    );
    painter.line_segment(
        [center + vec2(0.0, -s * 0.2), center + vec2(0.0, s * 0.8)],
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

#[allow(dead_code)]
fn interval_bounds() -> (u64, u64) {
    (MIN_INTERVAL_MS, MAX_INTERVAL_MS)
}

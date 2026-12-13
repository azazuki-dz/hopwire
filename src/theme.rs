use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

// Palette: warm graphite + sodium amber. One saturated hue at a time.
pub const BG: Color32 = Color32::from_rgb(0x0E, 0x0F, 0x11);
pub const INSET: Color32 = Color32::from_rgb(0x16, 0x18, 0x1B);
pub const HOVER: Color32 = Color32::from_rgb(0x1F, 0x22, 0x26);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x33);
pub const TEXT: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xE1);
pub const TEXT2: Color32 = Color32::from_rgb(0x9A, 0x9C, 0x9F);
pub const MUTED: Color32 = Color32::from_rgb(0x6B, 0x6F, 0x74);
pub const AMBER: Color32 = Color32::from_rgb(0xFF, 0xB4, 0x54);
pub const BLUE: Color32 = Color32::from_rgb(0x7A, 0xA2, 0xF7);
pub const WAITING: Color32 = Color32::from_rgb(0x8A, 0x8F, 0x96);
pub const WARN: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
pub const LED_OFF: Color32 = Color32::from_rgb(0x3A, 0x3E, 0x43);

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semi".into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn mono_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("MonoSemi".into()))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "plex".to_owned(),
        FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Regular.otf")).into(),
    );
    fonts.font_data.insert(
        "plex-semi".to_owned(),
        FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.otf")).into(),
    );
    fonts.font_data.insert(
        "mono".to_owned(),
        FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "mono-semi".to_owned(),
        FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf")).into(),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "plex".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "mono".to_owned());
    fonts.families.insert(
        FontFamily::Name("Semi".into()),
        vec!["plex-semi".to_owned(), "plex".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("MonoSemi".into()),
        vec!["mono-semi".to_owned(), "mono".to_owned()],
    );

    ctx.set_fonts(fonts);
    ctx.set_theme(egui::ThemePreference::Dark);

    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = INSET;
    visuals.faint_bg_color = INSET;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = AMBER;
    visuals.selection.stroke = Stroke::new(1.0, BG);
    visuals.widgets.noninteractive.bg_fill = INSET;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT2);
    visuals.widgets.inactive.bg_fill = INSET;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = HOVER;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals = visuals;

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.text_styles = [
        (TextStyle::Body, sans(12.5)),
        (TextStyle::Button, sans(12.0)),
        (TextStyle::Small, sans(10.5)),
        (TextStyle::Heading, semi(18.0)),
        (TextStyle::Monospace, mono(11.0)),
    ]
    .into();

    ctx.set_style_of(egui::Theme::Dark, style);
}

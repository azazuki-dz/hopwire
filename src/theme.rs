use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

pub const BG: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0E);
pub const SURFACE: Color32 = Color32::from_rgb(0x12, 0x14, 0x17);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x22);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x27, 0x2D);
pub const TEXT: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
pub const MUTED: Color32 = Color32::from_rgb(0x8C, 0x93, 0x9B);
pub const DIM: Color32 = Color32::from_rgb(0x57, 0x5E, 0x66);
pub const ACCENT: Color32 = Color32::from_rgb(0xC8, 0xF2, 0x57);
pub const AMBER: Color32 = Color32::from_rgb(0xF2, 0xB8, 0x4B);
pub const OFF: Color32 = Color32::from_rgb(0x55, 0x5B, 0x63);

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
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, BG);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.bg_fill = SURFACE_2;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = BORDER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = BORDER;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals = visuals;

    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.text_styles = [
        (TextStyle::Body, sans(13.0)),
        (TextStyle::Button, sans(12.5)),
        (TextStyle::Small, sans(11.0)),
        (TextStyle::Heading, semi(20.0)),
        (TextStyle::Monospace, mono(11.5)),
    ]
    .into();

    ctx.set_style_of(egui::Theme::Dark, style);
}

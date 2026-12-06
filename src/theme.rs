use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};

/// How the console looks: picked in Setup, Themes. New ones go here.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Original,
    /// Square corners, hard 2 px borders and no shadows: a plain, old-desktop look.
    Brutal,
}

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Original, Theme::Brutal];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Original => "Original",
            Theme::Brutal => "Brutal",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Theme::Original => "Rounded corners, thin lines and the console's own type.",
            Theme::Brutal => "Square corners, hard 2 px borders and no shadows, like an old desktop. Black and yellow stay.",
        }
    }
}

static BRUTAL: AtomicBool = AtomicBool::new(false);

pub fn brutal() -> bool {
    BRUTAL.load(Ordering::Relaxed)
}

/// A corner radius as the theme draws it: square in Brutal.
pub fn round(radius: f32) -> f32 {
    if brutal() { 0.0 } else { radius }
}

pub fn round_u8(radius: u8) -> u8 {
    if brutal() { 0 } else { radius }
}

/// Widths of the lines around things: heavier in Brutal.
pub fn line(width: f32) -> f32 {
    if brutal() { width.max(2.0) } else { width }
}

/// Switches the look of the whole console.
pub fn use_theme(ctx: &egui::Context, theme: Theme, night: bool) {
    BRUTAL.store(theme == Theme::Brutal, Ordering::Relaxed);
    NIGHT.store(night, Ordering::Relaxed);
    apply(ctx);
    if theme == Theme::Brutal {
        let mut visuals = ctx.global_style().visuals.clone();
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        visuals.window_stroke = Stroke::new(2.0, ACCENT);
        for (widget, stroke) in [
            (&mut visuals.widgets.noninteractive, LINE()),
            (&mut visuals.widgets.inactive, pick(Color32::from_rgb(110, 110, 110), Color32::from_rgb(90, 90, 86))),
            (&mut visuals.widgets.hovered, ACCENT),
            (&mut visuals.widgets.active, ACCENT),
            (&mut visuals.widgets.open, ACCENT),
        ] {
            widget.corner_radius = CornerRadius::ZERO;
            widget.bg_stroke = Stroke::new(2.0, stroke);
            widget.expansion = 0.0;
        }
        ctx.set_visuals(visuals);
    }
}

static NIGHT: AtomicBool = AtomicBool::new(true);

/// Night mode (the default): dark panels. Off, the panels turn light for daylight.
pub fn night() -> bool {
    NIGHT.load(Ordering::Relaxed)
}

/// A color of the panels: the first at night, the second by day.
fn pick(night: Color32, day: Color32) -> Color32 {
    if self::night() { night } else { day }
}

// The panel colors follow night mode, so they are functions.
#[allow(non_snake_case)]
pub fn BG() -> Color32 {
    pick(Color32::from_rgb(10, 10, 10), Color32::from_rgb(226, 226, 220))
}
#[allow(non_snake_case)]
pub fn PANEL() -> Color32 {
    pick(Color32::from_rgb(21, 21, 21), Color32::from_rgb(240, 240, 235))
}
#[allow(non_snake_case)]
pub fn PANEL2() -> Color32 {
    pick(Color32::from_rgb(30, 30, 30), Color32::from_rgb(214, 214, 207))
}
#[allow(non_snake_case)]
pub fn PANEL3() -> Color32 {
    pick(Color32::from_rgb(38, 38, 38), Color32::from_rgb(198, 198, 190))
}
#[allow(non_snake_case)]
pub fn LINE() -> Color32 {
    pick(Color32::from_rgb(48, 48, 48), Color32::from_rgb(150, 150, 142))
}
#[allow(non_snake_case)]
pub fn TEXT() -> Color32 {
    pick(Color32::from_rgb(242, 242, 242), Color32::from_rgb(18, 18, 18))
}
#[allow(non_snake_case)]
pub fn DIM() -> Color32 {
    pick(Color32::from_rgb(140, 140, 140), Color32::from_rgb(88, 88, 84))
}
/// Text on yellow and other light fills: black in both modes.
pub const INK: Color32 = Color32::from_rgb(10, 10, 10);
pub const ACCENT: Color32 = Color32::from_rgb(255, 176, 0);
pub const ERROR: Color32 = Color32::from_rgb(255, 128, 128);
pub const GREEN: Color32 = Color32::from_rgb(64, 204, 112);
pub const PINK: Color32 = Color32::from_rgb(255, 105, 190);
pub const RED: Color32 = Color32::from_rgb(206, 52, 52);

pub fn apply(ctx: &egui::Context) {
    // PNG and SVG pictures of the Icons pool.
    egui_extras::install_image_loaders(ctx);
    let mut visuals = if night() { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = BG();
    visuals.window_fill = PANEL();
    visuals.window_stroke = Stroke::new(1.5, ACCENT);
    visuals.extreme_bg_color = BG();
    visuals.faint_bg_color = pick(Color32::from_rgb(17, 17, 17), Color32::from_rgb(232, 232, 226));
    visuals.override_text_color = Some(TEXT());
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 176, 0, 40);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    let radius = CornerRadius::same(4);
    for (widget, fill, stroke) in [
        (&mut visuals.widgets.noninteractive, PANEL(), LINE()),
        (&mut visuals.widgets.inactive, PANEL2(), LINE()),
        (&mut visuals.widgets.hovered, PANEL3(), DIM()),
        (&mut visuals.widgets.active, PANEL3(), ACCENT),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, stroke);
        widget.corner_radius = radius;
    }
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.spacing.interact_size = egui::vec2(48.0, 36.0);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.scroll = egui::style::ScrollStyle { bar_width: 16.0, ..egui::style::ScrollStyle::solid() };
        style.interaction.selectable_labels = false;
    });
    ctx.options_mut(|options| options.input_options.max_click_dist = 14.0);
}

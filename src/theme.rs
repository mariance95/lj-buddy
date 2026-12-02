use egui::{Color32, CornerRadius, Stroke};

pub const BG: Color32 = Color32::from_rgb(10, 10, 10);
pub const PANEL: Color32 = Color32::from_rgb(21, 21, 21);
pub const PANEL2: Color32 = Color32::from_rgb(30, 30, 30);
pub const PANEL3: Color32 = Color32::from_rgb(38, 38, 38);
pub const LINE: Color32 = Color32::from_rgb(48, 48, 48);
pub const TEXT: Color32 = Color32::from_rgb(242, 242, 242);
pub const DIM: Color32 = Color32::from_rgb(140, 140, 140);
pub const ACCENT: Color32 = Color32::from_rgb(255, 176, 0);
pub const ERROR: Color32 = Color32::from_rgb(255, 128, 128);
pub const GREEN: Color32 = Color32::from_rgb(64, 204, 112);
pub const PINK: Color32 = Color32::from_rgb(255, 105, 190);
pub const RED: Color32 = Color32::from_rgb(206, 52, 52);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.5, ACCENT);
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = Color32::from_rgb(17, 17, 17);
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 176, 0, 40);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    let radius = CornerRadius::same(4);
    for (widget, fill, stroke) in [
        (&mut visuals.widgets.noninteractive, PANEL, LINE),
        (&mut visuals.widgets.inactive, PANEL2, LINE),
        (&mut visuals.widgets.hovered, PANEL3, DIM),
        (&mut visuals.widgets.active, PANEL3, ACCENT),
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

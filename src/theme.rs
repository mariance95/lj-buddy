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

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0, LINE);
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
}

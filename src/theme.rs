use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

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

pub fn section<R>(ui: &mut Ui, title: &str, info: &str, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).monospace().size(11.0).color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(info).monospace().size(11.0).color(ACCENT));
                });
            });
            ui.add_space(4.0);
            add_contents(ui)
        })
        .inner
}

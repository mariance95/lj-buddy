use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::Console;
use crate::screens::View;
use crate::theme::ACCENT;

pub(super) const CLOCK_FORMATS: [&str; 3] = ["YYYY/MM/DD - HH:MM:SS", "HH:MM:SS", "HH:MM:SS.MS"];

pub(super) fn clock_text(option: usize, now: chrono::DateTime<chrono::Local>) -> String {
    match option {
        0 => now.format("%Y/%m/%d - %H:%M:%S").to_string(),
        2 => format!("{}.{:03}", now.format("%H:%M:%S"), now.timestamp_subsec_millis()),
        _ => now.format("%H:%M:%S").to_string(),
    }
}

const SEGMENTS: [[bool; 7]; 10] = [
    [true, true, true, true, true, true, false],
    [false, true, true, false, false, false, false],
    [true, true, false, true, true, false, true],
    [true, true, true, true, false, false, true],
    [false, true, true, false, false, true, true],
    [true, false, true, true, false, true, true],
    [true, false, true, true, true, true, true],
    [true, true, true, false, false, false, false],
    [true, true, true, true, true, true, true],
    [true, true, true, true, false, true, true],
];

fn width_of(c: char) -> f32 {
    match c {
        '0'..='9' => 0.62,
        ' ' => 0.25,
        ':' | '.' => 0.22,
        _ => 0.42,
    }
}

fn draw_digit(painter: &egui::Painter, cell: Rect, segments: [bool; 7], colour: Color32) {
    let w = cell.width() * 0.82;
    let h = cell.height();
    let t = (w * 0.16).min(h * 0.12).max(2.0);
    let origin = cell.left_top() + vec2((cell.width() - w) / 2.0, 0.0);
    let p = |x: f32, y: f32| origin + vec2(x, y);
    let horizontal = |y: f32| [p(t * 0.6, y), p(w - t * 0.6, y)];
    let lines: [[Pos2; 2]; 7] = [
        horizontal(t / 2.0),
        [p(w - t / 2.0, t * 0.6), p(w - t / 2.0, h / 2.0 - t * 0.3)],
        [p(w - t / 2.0, h / 2.0 + t * 0.3), p(w - t / 2.0, h - t * 0.6)],
        horizontal(h - t / 2.0),
        [p(t / 2.0, h / 2.0 + t * 0.3), p(t / 2.0, h - t * 0.6)],
        [p(t / 2.0, t * 0.6), p(t / 2.0, h / 2.0 - t * 0.3)],
        horizontal(h / 2.0),
    ];
    for (on, line) in segments.iter().zip(lines) {
        let colour = if *on { colour } else { colour.gamma_multiply(0.08) };
        painter.line_segment(line, Stroke::new(t, colour));
    }
}

/// Draws the digits stretched to fill `area`, across and down.
pub(super) fn draw_digital(painter: &egui::Painter, area: Rect, text: &str, colour: Color32) {
    let units: f32 = text.chars().map(width_of).sum();
    let unit = area.width() / units.max(1.0);
    let height = area.height();
    let mut x = area.left();
    let top = area.top();
    for c in text.chars() {
        let cell = Rect::from_min_size(pos2(x, top), vec2(width_of(c) * unit, height));
        match c {
            '0'..='9' => draw_digit(painter, cell, SEGMENTS[c as usize - '0' as usize], colour),
            ':' => {
                for y in [0.33, 0.67] {
                    painter.circle_filled(pos2(cell.center().x, top + y * height), height.min(unit * 1.6) * 0.055, colour);
                }
            }
            '.' => {
                painter.circle_filled(pos2(cell.center().x, top + height * 0.92), height.min(unit * 1.6) * 0.055, colour);
            }
            '-' => {
                painter.line_segment([pos2(cell.left() + 2.0, cell.center().y), pos2(cell.right() - 2.0, cell.center().y)], Stroke::new(height.min(unit * 1.6) * 0.08, colour));
            }
            '/' => {
                painter.add(Shape::line_segment([pos2(cell.right() - 2.0, top + 2.0), pos2(cell.left() + 2.0, top + height - 2.0)], Stroke::new(height.min(unit * 1.6) * 0.07, colour)));
            }
            _ => {}
        }
        x += cell.width();
    }
}

impl Console {
    pub(super) fn clock(&mut self, ui: &mut Ui, option: u16) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "System time"));
        let text = clock_text(option as usize, chrono::Local::now());
        draw_digital(&ui.painter().with_clip_rect(rect), rect.shrink(6.0), &text, ACCENT);
    }

    pub(super) fn window_options(&mut self, index: usize, view: View, _anchor: Rect) {
        let _ = view;
        self.window_options = Some(index);
    }

    pub(super) fn window_options_dialog(&mut self, ctx: &egui::Context) {
        let Some(index) = self.window_options else { return };
        let Some(panel) = self.screens[self.current].panels.get(index).cloned() else {
            self.window_options = None;
            return;
        };
        let options = self.sheet_options(panel.view);
        let mut close = false;
        let mut remove_window = false;
        let mut chosen = None;
        let mut defaults = None;
        let mut open_entry = None;
        let title = format!("{} Options", panel.view.name());
        let bar = |ui: &mut egui::Ui| {
            close = super::close_x(ui);
            let remove = ui.add(egui::Button::new(egui::RichText::new("Close window").size(14.0).color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(120.0, 44.0)));
            if remove.clicked() {
                remove_window = true;
            }
            if ui.add(egui::Button::new(egui::RichText::new("Load from Default").size(14.0)).min_size(vec2(140.0, 44.0))).clicked() {
                defaults = Some(false);
            }
            if ui.add(egui::Button::new(egui::RichText::new("Save to Default").size(14.0)).min_size(vec2(130.0, 44.0))).clicked() {
                defaults = Some(true);
            }
        };
        let modal = super::options_modal(ctx, "window-options", &title, 680.0, bar, |ui| {
                if panel.view == View::Fixtures {
                    let option = panel.option;
                    for (bit, name) in [(0, "Real value"), (super::sheets::SHEET_DMX, "DMX value")] {
                        let on = option & super::sheets::SHEET_DMX == bit;
                        if super::option_button(ui, on, name, vec2(360.0, 46.0)).clicked() {
                            chosen = Some(((option & !super::sheets::SHEET_DMX) | bit) as usize);
                        }
                    }
                    let patch = option & super::sheets::SHEET_PATCH != 0;
                    if super::option_button(ui, patch, "Show Patch Address", vec2(360.0, 46.0)).clicked() {
                        chosen = Some((option ^ super::sheets::SHEET_PATCH) as usize);
                    }
                    return;
                }
                if panel.view == View::DmxSheet {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Columns").size(15.0));
                        let columns = super::sheets::dmx_columns(panel.columns);
                        if super::setup::value_button(ui, columns.to_string(), "Columns".into(), vec2(100.0, 44.0)).clicked() {
                            open_entry = Some(super::setup::Entry::numbers(super::setup::Field::PanelColumns(index), "Columns (1 to 64)", columns.to_string()));
                        }
                    });
                    ui.add_space(6.0);
                }
                if panel.view == View::Stage {
                    self.view2d_options(ui);
                    return;
                }
                if matches!(panel.view, View::PlaybackFaders | View::PlaybackButtons) {
                    let mut percent = (super::banks::playback_scale(panel.columns) * 100.0).round();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Scale").size(15.0));
                        ui.spacing_mut().slider_width = 420.0;
                        if ui.add(egui::Slider::new(&mut percent, 30.0..=200.0).suffix("%").step_by(5.0)).changed() {
                            self.screens[self.current].panels[index].columns = percent as u16;
                        }
                    });
                    if ui.add(egui::Button::new(egui::RichText::new("100%").size(14.0)).min_size(vec2(90.0, 40.0))).clicked() {
                        self.screens[self.current].panels[index].columns = 0;
                    }
                    return;
                }
                if options.is_empty() && panel.view != View::Stage3d {
                    ui.label(egui::RichText::new("No options for this window yet").color(crate::theme::DIM()));
                }
                if panel.view == View::Stage3d {
                    self.view3d_options(ui);
                    return;
                }
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (position, option) in options.iter().enumerate() {
                        let response = super::option_button(ui, panel.option as usize == position, option, vec2(360.0, 46.0));
                        if response.clicked() {
                            chosen = Some(position);
                        }
                    }
                });
        });
        if let Some(position) = chosen {
            self.screens[self.current].panels[index].option = position as u16;
        }
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        }
        if panel.view == View::Stage
            && let Some(choice) = defaults
            && let Some(number) = self.current_view()
        {
            // A 2D view keeps its options with the show: Save makes them the start of new views.
            if choice {
                self.show.layout_default = self.show.views[&number].options.clone();
            } else if let Some(view) = self.show.views.get_mut(&number) {
                view.options = self.show.layout_default.clone();
            }
        }
        match defaults {
            Some(true) => {
                self.show.window_defaults.insert(panel.view.name().to_string(), (panel.option, panel.columns));
                self.message = Ok(format!("These options are the default for new {} windows", panel.view.name()));
            }
            Some(false) => {
                let (option, columns) = self.show.window_defaults.get(panel.view.name()).copied().unwrap_or_default();
                let target = &mut self.screens[self.current].panels[index];
                target.option = option;
                target.columns = columns;
                self.message = Ok(format!("Default options loaded for {}", panel.view.name()));
            }
            None => {}
        }
        if remove_window && self.refuse(self.screen_locked(self.current), format!("Screen {}.{}", self.page, self.current + 1)) {
            return;
        }
        if remove_window {
            self.checkpoint();
            self.screens[self.current].panels.remove(index);
            self.window_options = None;
            self.message = Ok(format!("{} closed", panel.view.name()));
            return;
        }
        if close || modal.should_close() {
            self.window_options = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn clock_formats() {
        let time = chrono::Local.with_ymd_and_hms(2026, 12, 1, 9, 5, 7).unwrap();
        assert_eq!(clock_text(0, time), "2026/12/01 - 09:05:07");
        assert_eq!(clock_text(1, time), "09:05:07");
        assert_eq!(clock_text(2, time), "09:05:07.000");
    }
}

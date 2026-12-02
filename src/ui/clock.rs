use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::{Console, Menu, Target};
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
    let t = (w * 0.16).max(2.0);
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

pub(super) fn draw_digital(painter: &egui::Painter, area: Rect, text: &str, colour: Color32) {
    let units: f32 = text.chars().map(width_of).sum();
    let height = (area.width() / units.max(1.0)).min(area.height());
    let mut x = area.center().x - units * height / 2.0;
    let top = area.center().y - height / 2.0;
    for c in text.chars() {
        let cell = Rect::from_min_size(pos2(x, top), vec2(width_of(c) * height, height));
        match c {
            '0'..='9' => draw_digit(painter, cell, SEGMENTS[c as usize - '0' as usize], colour),
            ':' => {
                for y in [0.33, 0.67] {
                    painter.circle_filled(pos2(cell.center().x, top + y * height), height * 0.055, colour);
                }
            }
            '.' => {
                painter.circle_filled(pos2(cell.center().x, top + height * 0.92), height * 0.055, colour);
            }
            '-' => {
                painter.line_segment([pos2(cell.left() + 2.0, cell.center().y), pos2(cell.right() - 2.0, cell.center().y)], Stroke::new(height * 0.08, colour));
            }
            '/' => {
                painter.add(Shape::line_segment([pos2(cell.right() - 2.0, top + 2.0), pos2(cell.left() + 2.0, top + height - 2.0)], Stroke::new(height * 0.07, colour)));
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

    pub(super) fn window_options(&mut self, index: usize, view: View, anchor: Rect) {
        if !self.sheet_options(view).is_empty() {
            self.menu = Some(Menu { target: Target::Sheet(index), anchor });
        } else if view == View::Stage {
            self.stage_setup = true;
        } else {
            self.menu = Some(Menu { target: Target::Panel(index), anchor });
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

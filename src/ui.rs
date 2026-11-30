use egui::{Align, Color32, CornerRadius, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use egui_extras::{Column, TableBuilder};

use crate::command;
use crate::show::{Kind, Show, TRUSSES};
use crate::theme::{self, ACCENT, BG, DIM, ERROR, LINE, PANEL2, TEXT};

pub struct Console {
    show: Show,
    line: String,
    message: Result<String, String>,
    focus_line: bool,
}

const KEYS: [[&str; 5]; 4] = [
    ["7", "8", "9", "Thru", "+"],
    ["4", "5", "6", "At", "-"],
    ["1", "2", "3", "Full", "Clear"],
    ["0", ".", "Fixture", "Out", "Enter"],
];

impl Console {
    pub fn new() -> Self {
        Self { show: Show::demo(), line: String::new(), message: Ok("Ready".into()), focus_line: true }
    }

    fn run(&mut self) {
        let input = std::mem::take(&mut self.line);
        self.message = match command::parse(&input) {
            Ok(parsed) => {
                let mut parts = Vec::new();
                if let Some(ids) = &parsed.selection {
                    parts.push(format!("{} selected", self.show.select(ids)));
                }
                if let Some(level) = parsed.level {
                    let changed = self.show.set_dimmer(level);
                    parts.push(format!("{changed} at {:.0}%", level * 100.0));
                }
                Ok(format!("{input}  →  {}", parts.join(", ")))
            }
            Err(error) => {
                self.line = input;
                Err(error.to_string())
            }
        };
    }

    fn press(&mut self, key: &str) {
        match key {
            "Enter" => self.run(),
            "Clear" if self.line.is_empty() => {
                self.show.selection.clear();
                self.message = Ok("Selection cleared".into());
            }
            "Clear" => self.line.clear(),
            "Full" | "Out" => {
                command::append(&mut self.line, key);
                self.run();
            }
            _ => command::append(&mut self.line, key),
        }
        self.focus_line = true;
    }

    fn top_bar(&self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("LJ").strong().size(18.0).color(ACCENT));
            ui.add_space(-6.0);
            ui.label(RichText::new("Buddy").strong().size(18.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("Show: {}", self.show.name)).monospace().color(DIM));
            });
        });
    }

    fn fixtures(&mut self, ui: &mut Ui) {
        let selected = self.show.selection.len();
        theme::section(ui, "FIXTURES", &format!("{selected} selected"), |ui| {
            let mut clicked = None;
            TableBuilder::new(ui)
                .striped(true)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(36.0))
                .column(Column::initial(110.0).at_least(80.0))
                .column(Column::initial(110.0).at_least(80.0))
                .column(Column::initial(130.0).at_least(110.0))
                .column(Column::exact(50.0))
                .column(Column::exact(50.0))
                .column(Column::remainder().at_least(80.0))
                .header(20.0, |mut header| {
                    for title in ["ID", "NAME", "TYPE", "DIM", "PAN", "TILT", "COLOUR"] {
                        header.col(|ui| {
                            ui.label(RichText::new(title).monospace().size(10.0).color(DIM));
                        });
                    }
                })
                .body(|body| {
                    body.rows(24.0, self.show.fixtures.len(), |mut row| {
                        let fixture = &self.show.fixtures[row.index()];
                        row.set_selected(self.show.is_selected(fixture.id));
                        row.col(|ui| {
                            ui.label(RichText::new(fixture.id.to_string()).monospace());
                        });
                        row.col(|ui| {
                            ui.label(&fixture.name);
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(fixture.kind.label()).color(DIM));
                        });
                        row.col(|ui| {
                            level_bar(ui, fixture.dimmer);
                            ui.label(RichText::new(format!("{:.0}%", fixture.dimmer * 100.0)).monospace());
                        });
                        for value in [fixture.pan, fixture.tilt] {
                            row.col(|ui| {
                                let text = if fixture.kind == Kind::Spot { format!("{:.0}%", value * 100.0) } else { "—".into() };
                                ui.label(RichText::new(text).monospace().color(DIM));
                            });
                        }
                        row.col(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, fixture.colour.rgb);
                            ui.label(fixture.colour.name);
                        });
                        if row.response().clicked() {
                            clicked = Some(fixture.id);
                        }
                    });
                });
            if let Some(id) = clicked {
                self.show.toggle(id);
            }
        });
    }

    fn stage(&mut self, ui: &mut Ui) {
        theme::section(ui, "STAGE VIEW", "top", |ui| {
            let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
            let area = response.rect;
            painter.rect(area, 4.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let at = |p: Pos2| pos2(area.left() + p.x * area.width(), area.top() + p.y * area.height());

            for (label, y) in TRUSSES {
                let left = at(pos2(0.08, y));
                let right = at(pos2(0.92, y));
                let mut x = left.x;
                while x < right.x {
                    painter.rect_filled(Rect::from_min_max(pos2(x, left.y - 3.0), pos2((x + 8.0).min(right.x), left.y + 3.0)), 1.0, Color32::from_gray(58));
                    x += 12.0;
                }
                painter.text(pos2(area.left() + 8.0, left.y - 14.0), egui::Align2::LEFT_CENTER, label, egui::FontId::monospace(9.0), DIM);
            }

            let mut nearest: Option<(u32, f32)> = None;
            let pointer = response.interact_pointer_pos();
            for fixture in &self.show.fixtures {
                let center = at(fixture.stage);
                let lit = fixture.colour.rgb.gamma_multiply(0.15 + fixture.dimmer * 0.85);
                if fixture.dimmer > 0.0 {
                    painter.circle_filled(center, 10.0 + fixture.dimmer * 14.0, fixture.colour.rgb.gamma_multiply(0.12 * fixture.dimmer));
                }
                let shape = if fixture.kind == Kind::Blinder {
                    Rect::from_center_size(center, vec2(34.0, 16.0))
                } else {
                    Rect::from_center_size(center, vec2(18.0, 18.0))
                };
                let radius = if fixture.kind == Kind::Blinder { CornerRadius::same(3) } else { CornerRadius::same(9) };
                painter.rect(shape, radius, lit, Stroke::new(2.0, Color32::BLACK), StrokeKind::Outside);
                if self.show.is_selected(fixture.id) {
                    painter.rect_stroke(shape.expand(4.0), radius, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
                }
                if let Some(pointer) = pointer {
                    let distance = shape.distance_to_pos(pointer);
                    if distance < 8.0 && nearest.is_none_or(|(_, best)| distance < best) {
                        nearest = Some((fixture.id, distance));
                    }
                }
            }
            if response.clicked()
                && let Some((id, _)) = nearest
            {
                self.show.toggle(id);
            }
        });
    }

    fn programmer(&mut self, ui: &mut Ui) {
        let info = format!("{} fixtures", self.show.selection.len());
        theme::section(ui, "PROGRAMMER", &info, |ui| {
            let width = (ui.available_width() - 4.0 * 5.0) / 5.0;
            let mut pressed = None;
            egui::Grid::new("keys").spacing(vec2(5.0, 5.0)).show(ui, |ui| {
                for row in KEYS {
                    for key in row {
                        let mut button = egui::Button::new(RichText::new(key).monospace().size(12.0));
                        if key == "Enter" {
                            button = button.fill(ACCENT.gamma_multiply(0.85));
                        } else if key == "Clear" {
                            button = button.fill(ERROR.gamma_multiply(0.6));
                        }
                        if ui.add_sized([width, 32.0], button).clicked() {
                            pressed = Some(key);
                        }
                    }
                    ui.end_row();
                }
            });
            if let Some(key) = pressed {
                self.press(key);
            }

            ui.add_space(14.0);
            ui.label(RichText::new("DIMMER").monospace().size(10.0).color(DIM));
            match self.show.selected_dimmer() {
                Some(level) => {
                    let mut percent = level * 100.0;
                    ui.spacing_mut().slider_width = ui.available_width() - 60.0;
                    if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix("%").fixed_decimals(0)).changed() {
                        self.show.set_dimmer(percent / 100.0);
                    }
                }
                None => {
                    ui.label(RichText::new("Select fixtures to change their level").color(DIM));
                }
            }
        });
    }

    fn command_line(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("[Fixture]>").monospace().color(DIM));
            let edit = egui::TextEdit::singleline(&mut self.line)
                .font(egui::TextStyle::Monospace)
                .frame(egui::Frame::NONE)
                .desired_width(ui.available_width() * 0.55)
                .hint_text("Fixture 1 Thru 8 At 80");
            let response = ui.add(edit);
            if self.focus_line {
                response.request_focus();
                self.focus_line = false;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.run();
                self.focus_line = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let total = self.show.fixtures.len();
                ui.label(RichText::new(format!("{total} fixtures · DMX out: off")).monospace().color(DIM));
                ui.add_space(16.0);
                let (text, colour) = match &self.message {
                    Ok(text) => (text.as_str(), TEXT),
                    Err(text) => (text.as_str(), ERROR),
                };
                ui.add(egui::Label::new(RichText::new(text).monospace().color(colour)).truncate());
            });
        });
    }
}

fn level_bar(ui: &mut Ui, level: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 6.0), Sense::hover());
    ui.painter().rect(rect, 3.0, Color32::BLACK, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let filled = Rect::from_min_size(rect.min, vec2(rect.width() * level, rect.height()));
    ui.painter().rect_filled(filled, 3.0, ACCENT);
}

impl eframe::App for Console {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let gap = egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(8));
        egui::Panel::top("bar").exact_size(40.0).frame(gap.inner_margin(egui::Margin::symmetric(12, 4))).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("command")
            .exact_size(38.0)
            .frame(egui::Frame::new().fill(PANEL2).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.command_line(ui));
        egui::Panel::right("programmer").exact_size(320.0).frame(gap).show(ui, |ui| self.programmer(ui));
        egui::CentralPanel::default().frame(gap).show(ui, |ui| {
            let height = ui.available_height();
            ui.allocate_ui(vec2(ui.available_width(), height * 0.55), |ui| self.fixtures(ui));
            ui.add_space(8.0);
            ui.allocate_ui(ui.available_size(), |ui| self.stage(ui));
        });
    }
}

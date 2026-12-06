use egui::{Color32, Id, Key, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use crate::theme::{ACCENT, BG, DIM, ERROR, PANEL, TEXT};

const LOG_LIMIT: usize = 1000;

#[derive(Clone, PartialEq, Debug)]
pub(super) struct LogLine {
    pub time: String,
    pub text: String,
    pub error: bool,
}

impl Console {
    pub(super) fn log_line(&mut self, text: String, error: bool) {
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        self.log.push(LogLine { time, text, error });
        if self.log.len() > LOG_LIMIT {
            self.log.remove(0);
        }
    }

    pub(super) fn log_messages(&mut self, ctx: &egui::Context) {
        if self.logged.as_ref() != Some(&self.message) {
            self.logged = Some(self.message.clone());
            let (text, error) = match &self.message {
                Ok(text) => (text.clone(), false),
                Err(text) => (text.clone(), true),
            };
            if !text.is_empty() {
                self.log_line(text, error);
            }
        }
        let tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
        if tab {
            if self.now - self.tab_at < 0.6 {
                self.console_open = !self.console_open;
                self.tab_at = 0.0;
            } else {
                self.tab_at = self.now;
            }
        }
        if self.console_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.console_open = false;
        }
    }

    pub(super) fn console_button(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Console"));
        self.console_button = rect;
        let painter = ui.painter();
        painter.rect(rect, crate::theme::round(4.0), ACCENT, Stroke::NONE, StrokeKind::Inside);
        if self.console_open {
            let c = rect.center();
            painter.add(egui::Shape::convex_polygon(vec![c + vec2(-6.0, -3.0), c + vec2(6.0, -3.0), c + vec2(0.0, 4.0)], BG(), Stroke::NONE));
        }
        if response.clicked() {
            self.console_open = !self.console_open;
        }
    }

    pub(super) fn console(&mut self, ctx: &egui::Context) {
        if !self.console_open {
            return;
        }
        let screen = ctx.content_rect();
        let bottom = self.console_button.top() - 6.0;
        let area = Rect::from_min_max(pos2(screen.left() + 8.0, bottom - screen.height() / 2.0), pos2(screen.right() - 8.0, bottom));
        let mut picked = None;
        let shown = egui::Area::new(Id::unique("console")).order(egui::Order::Foreground).fixed_pos(area.min).show(ctx, |ui| {
            egui::Frame::new().fill(PANEL().gamma_multiply(0.97)).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_min_size(area.size() - vec2(20.0, 20.0));
                ui.set_max_size(area.size() - vec2(20.0, 20.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CONSOLE").monospace().color(ACCENT));
                    ui.label(RichText::new(format!("{} lines · Tab Tab or Esc closes · tap a command to reuse it", self.log.len())).color(DIM()));
                });
                ui.separator();
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 1.0);
                    ui.spacing_mut().interact_size.y = 16.0;
                    for line in &self.log {
                        let command = line.text.strip_prefix("> ");
                        let colour = if command.is_some() {
                            Color32::from_rgb(0, 220, 255)
                        } else if line.error {
                            ERROR
                        } else {
                            TEXT()
                        };
                        let response = ui
                            .horizontal(|ui| {
                                ui.label(RichText::new(&line.time).monospace().size(11.0).color(DIM()));
                                let mut job = egui::text::LayoutJob::default();
                                for piece in line.text.split_inclusive(' ') {
                                    let word = piece.trim_end().trim_end_matches([',', '.', ':', ';']);
                                    let ink = if command.is_some() && crate::command::is_keyword(word) { ACCENT } else { colour };
                                    job.append(piece, 0.0, egui::TextFormat { font_id: egui::FontId::monospace(12.0), color: ink, ..Default::default() });
                                }
                                ui.label(job);
                            })
                            .response
                            .interact(Sense::click());
                        if let Some(command) = command
                            && response.clicked()
                        {
                            picked = Some(command.to_string());
                        }
                    }
                });
            });
        });
        if let Some(command) = picked {
            self.line = command;
            self.focus_line = true;
        }
        let outside = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !shown.response.rect.contains(p) && !self.console_button.contains(p)));
        if outside {
            self.console_open = false;
        }
    }
}

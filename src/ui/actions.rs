use egui::{Id, Layout, RichText, vec2};

use super::Console;
use crate::theme::{ACCENT, DIM, PANEL2, RED, TEXT};

impl Console {
    pub(super) fn run_action_macro(&mut self, number: u16) {
        let Some(action) = self.show.actions.get(&number).cloned() else { return };
        if action.lines.is_empty() {
            self.message = Err(format!("{} has no commands yet: right click to edit it", action.name));
            return;
        }
        let mut failed = None;
        for (index, line) in action.lines.iter().enumerate() {
            self.line = line.clone();
            self.run();
            if let Err(error) = &self.message {
                failed = Some(format!("{} stopped at line {}: {error}", action.name, index + 1));
                break;
            }
        }
        self.line.clear();
        self.message = match failed {
            Some(error) => Err(error),
            None => Ok(format!("{} ran {} commands", action.name, action.lines.len())),
        };
    }

    pub(super) fn action_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(number) = self.action_editor else { return };
        let Some(mut action) = self.show.actions.get(&number).cloned() else {
            self.action_editor = None;
            return;
        };
        let mut close = false;
        let mut run = false;
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let modal = egui::Modal::new(Id::unique("action-editor")).show(ctx, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Action {number}")).size(18.0).strong());
                ui.label(RichText::new(&action.name).size(16.0).color(ACCENT));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    close = super::close_x(ui);
                    if ui.add(egui::Button::new(RichText::new("Run").size(15.0).color(TEXT())).fill(RED).min_size(vec2(90.0, 44.0))).clicked() {
                        run = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            let mut remove = None;
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                if action.lines.is_empty() {
                    ui.label(RichText::new("No commands yet. Type one below and press Add, one line at a time.").color(DIM()));
                }
                for (index, line) in action.lines.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:>2}", index + 1)).monospace().color(DIM()));
                        ui.label(RichText::new(line).monospace().size(15.0));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let response = ui.add(egui::Button::new(RichText::new("Remove").size(13.0)).fill(PANEL2()).min_size(vec2(80.0, 32.0)));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Remove line {}", index + 1)));
                            if response.clicked() {
                                remove = Some(index);
                            }
                        });
                    });
                }
            });
            if let Some(index) = remove {
                action.lines.remove(index);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut self.action_line).font(egui::TextStyle::Monospace).hint_text("Fixture 1 Thru 4 At 50").desired_width(470.0));
                edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Action line"));
                let add = ui.add(egui::Button::new(RichText::new("Add").size(15.0)).min_size(vec2(90.0, 40.0)));
                if (add.clicked() || (enter && edit.lost_focus())) && !self.action_line.trim().is_empty() {
                    action.lines.push(self.action_line.trim().to_string());
                    self.action_line.clear();
                    edit.request_focus();
                }
            });
        });
        self.show.actions.insert(number, action);
        if run {
            self.run_action_macro(number);
        }
        if close || modal.should_close() {
            self.action_editor = None;
        }
    }
}

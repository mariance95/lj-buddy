use egui::{Align2, Color32, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::setup::big_button;
use super::{Console, Main, Menu, Target};
use crate::screens::{FaderScreen, first_index};
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL, PANEL2, PANEL3, TEXT};

const BANK_BUTTON: egui::Vec2 = vec2(96.0, 56.0);
const GAP: f32 = 10.0;

impl Console {
    fn bank_label(&self, index: u32) -> String {
        format!("{}.{index}", self.page)
    }

    pub(super) fn bank_buttons(&mut self, ui: &mut Ui) {
        for screen in 0..self.fader_screens.len() {
            let bank = self.fader_screens[screen];
            let (rect, response) = ui.allocate_exact_size(BANK_BUTTON, Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Fader screen {}", screen + 1)));
            if self.long_press(ui, &response, Target::Bank(screen)) || response.secondary_clicked() {
                self.menu = Some(Menu { target: Target::Bank(screen), anchor: rect });
            }
            if response.clicked() {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if let Some(source) = self.bank_moving.take() {
                    self.fader_screens.swap(source, screen);
                    self.main = Main::Bank(screen);
                } else {
                    self.main = Main::Bank(screen);
                    self.setup_open = false;
                }
            }
            let active = self.main == Main::Bank(screen) && !self.setup_open;
            let painter = ui.painter();
            let border = if self.bank_moving == Some(screen) {
                Stroke::new(2.0, crate::theme::ERROR)
            } else if active {
                Stroke::new(2.0, ACCENT)
            } else {
                Stroke::new(1.0, LINE)
            };
            painter.rect(rect, 6.0, if active { PANEL3 } else { PANEL2 }, border, StrokeKind::Inside);
            painter.text(rect.left_top() + vec2(7.0, 6.0), Align2::LEFT_TOP, bank.name(), FontId::proportional(14.0), if active { ACCENT } else { TEXT });
            let first = first_index(&self.fader_screens, screen);
            let range = format!("{}–{}", self.bank_label(first), first + bank.count() - 1);
            painter.text(rect.left_bottom() + vec2(7.0, -6.0), Align2::LEFT_BOTTOM, range, FontId::monospace(10.0), DIM);
        }
        let (rect, response) = ui.allocate_exact_size(vec2(44.0, BANK_BUTTON.y), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add fader screen"));
        ui.painter().rect(rect, 6.0, if response.hovered() { PANEL3 } else { BG }, Stroke::new(1.0, LINE), StrokeKind::Inside);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(24.0), DIM);
        if response.clicked() {
            self.menu = Some(Menu { target: Target::AddBank, anchor: rect });
        }
    }

    pub(super) fn bank_action(&mut self, screen: usize, action: &str) {
        match action {
            "Faders" => {
                self.fader_screens.push(FaderScreen::faders());
                self.main = Main::Bank(self.fader_screens.len() - 1);
            }
            "Buttons" => {
                self.fader_screens.push(FaderScreen::buttons());
                self.main = Main::Bank(self.fader_screens.len() - 1);
            }
            "Edit" => self.bank_editor = Some(screen),
            "Copy" => {
                let copy = self.fader_screens[screen];
                self.fader_screens.insert(screen + 1, copy);
            }
            "Move" => {
                self.bank_moving = Some(screen);
                self.message = Ok("Tap the fader screen to swap with".into());
            }
            "Delete" => {
                self.fader_screens.remove(screen);
                self.main = Main::Grid;
            }
            _ => {}
        }
        self.setup_open = false;
    }

    pub(super) fn bank_view(&mut self, ui: &mut Ui, screen: usize) {
        let Some(&bank) = self.fader_screens.get(screen) else {
            self.main = Main::Grid;
            return;
        };
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        ui.painter().rect_filled(area, 6.0, BG);
        let first = first_index(&self.fader_screens, screen);
        match bank {
            FaderScreen::Faders { count } => self.faders(ui, area, first, count),
            FaderScreen::Buttons { groups, per_group } => self.button_groups(ui, area, first, groups, per_group),
        }
    }

    fn faders(&mut self, ui: &mut Ui, area: Rect, first: u32, count: u8) {
        let group = FaderScreen::FADER_GROUP as usize;
        let groups = (count as usize).div_ceil(group);
        let width = (area.width() - GAP * (groups as f32 + 1.0)) / groups as f32;
        for g in 0..groups {
            let frame = Rect::from_min_size(pos2(area.left() + GAP + g as f32 * (width + GAP), area.top() + GAP), vec2(width, area.height() - 2.0 * GAP));
            ui.painter().rect(frame, 6.0, PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let column = (frame.width() - 8.0) / group as f32;
            for f in 0..group {
                let offset = g * group + f;
                if offset >= count as usize {
                    break;
                }
                let index = first + offset as u32;
                let lane = Rect::from_min_size(pos2(frame.left() + 4.0 + f as f32 * column, frame.top() + 4.0), vec2(column, frame.height() - 8.0)).shrink2(vec2(4.0, 0.0));
                self.fader(ui, lane, index);
            }
        }
    }

    fn fader(&mut self, ui: &mut Ui, lane: Rect, index: u32) {
        let label = self.bank_label(index);
        let button = 44.0;
        let mut y = lane.top();
        for b in 0..3 {
            let rect = Rect::from_min_size(pos2(lane.left(), y), vec2(lane.width(), button));
            self.bank_key(ui, rect, format!("Fader {label} key {}", b + 1), &label);
            y += button + 4.0;
        }
        let bottom = lane.bottom() - 2.0 * (button + 4.0);
        let track = Rect::from_min_max(pos2(lane.left(), y + 32.0), pos2(lane.right(), bottom - 42.0));
        let response = ui.interact(track, Id::unique(("fader", index)), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::slider(true, 0.0, format!("Fader {label}")));
        let level = self.pages.get(&self.page).and_then(|p| p.levels.get(&index)).copied().unwrap_or(0.0);
        let mut new_level = level;
        if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            new_level = ((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0);
        }
        if new_level != level
            && let Some(page) = self.pages.get_mut(&self.page)
        {
            page.levels.insert(index, new_level);
        }
        let painter = ui.painter();
        painter.text(pos2(lane.center().x, y + 2.0), Align2::CENTER_TOP, &label, FontId::monospace(12.0), TEXT);
        let slot = Rect::from_center_size(track.center(), vec2(8.0, track.height()));
        painter.rect_filled(slot, 4.0, Color32::from_gray(20));
        let filled = Rect::from_min_max(pos2(slot.left(), track.bottom() - new_level * track.height()), slot.max);
        painter.rect_filled(filled, 4.0, ACCENT.gamma_multiply(0.7));
        let knob = Rect::from_center_size(pos2(track.center().x, track.bottom() - new_level * track.height()), vec2(lane.width().min(64.0), 26.0));
        painter.rect(knob, 4.0, PANEL3, Stroke::new(1.0, if response.dragged() { ACCENT } else { DIM }), StrokeKind::Inside);
        painter.text(pos2(lane.center().x, bottom - 8.0), Align2::CENTER_BOTTOM, format!("{:.0}%", new_level * 100.0), FontId::monospace(12.0), DIM);
        let mut y = bottom;
        for b in 0..2 {
            let rect = Rect::from_min_size(pos2(lane.left(), y), vec2(lane.width(), button));
            self.bank_key(ui, rect, format!("Fader {label} key {}", b + 4), &label);
            y += button + 4.0;
        }
    }

    fn bank_key(&mut self, ui: &mut Ui, rect: Rect, accessible: String, text: &str) {
        let response = ui.interact(rect, Id::unique(("bank-key", accessible.as_str())), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone()));
        let down = response.is_pointer_button_down_on();
        let painter = ui.painter();
        painter.rect(rect, 4.0, if down { ACCENT.gamma_multiply(0.5) } else { PANEL2 }, Stroke::new(1.0, if down { ACCENT } else { LINE }), StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::monospace(11.0), DIM);
    }

    fn button_groups(&mut self, ui: &mut Ui, area: Rect, first: u32, groups: u8, per_group: u8) {
        let groups = groups as usize;
        let per_row = match groups {
            0..=3 => groups.max(1),
            4 => 2,
            5..=6 => 3,
            7..=8 => 4,
            _ => 4,
        };
        let rows = groups.div_ceil(per_row);
        let size = vec2((area.width() - GAP * (per_row as f32 + 1.0)) / per_row as f32, (area.height() - GAP * (rows as f32 + 1.0)) / rows as f32);
        let (columns, lines) = match per_group {
            4 => (2, 2),
            8 => (4, 2),
            16 => (4, 4),
            _ => (8, 4),
        };
        for g in 0..groups {
            let frame = Rect::from_min_size(area.min + vec2(GAP + (g % per_row) as f32 * (size.x + GAP), GAP + (g / per_row) as f32 * (size.y + GAP)), size);
            ui.painter().rect(frame, 6.0, PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let inner = frame.shrink(6.0);
            let cell = vec2(inner.width() / columns as f32, inner.height() / lines as f32);
            for b in 0..per_group as usize {
                let index = first + (g * per_group as usize + b) as u32;
                let rect = Rect::from_min_size(inner.min + vec2((b % columns) as f32 * cell.x, (b / columns) as f32 * cell.y), cell).shrink(3.0);
                let label = self.bank_label(index);
                self.bank_key(ui, rect, format!("Button {label}"), &label);
            }
        }
    }

    pub(super) fn bank_editor(&mut self, ctx: &egui::Context) {
        let Some(screen) = self.bank_editor else { return };
        let Some(mut bank) = self.fader_screens.get(screen).copied() else {
            self.bank_editor = None;
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("bank-editor")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Fader screen {}", screen + 1)).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0)).min_size(vec2(48.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                    close = response.clicked();
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (kind, name) in [(FaderScreen::faders(), "Faders"), (FaderScreen::buttons(), "Buttons")] {
                    let selected = std::mem::discriminant(&bank) == std::mem::discriminant(&kind);
                    if ui.add(egui::Button::selectable(selected, RichText::new(name).size(15.0)).min_size(vec2(140.0, 48.0))).clicked() && !selected {
                        bank = kind;
                    }
                }
            });
            ui.add_space(6.0);
            let combo = |ui: &mut Ui, label: &str, value: &mut u8, options: &[u8]| {
                egui::ComboBox::from_label(RichText::new(label).size(15.0)).selected_text(RichText::new(value.to_string()).size(15.0)).width(120.0).show_ui(ui, |ui| {
                    for option in options {
                        ui.add_sized(vec2(120.0, 40.0), egui::Button::selectable(*value == *option, RichText::new(option.to_string()).size(15.0))).clicked().then(|| *value = *option);
                    }
                });
            };
            match &mut bank {
                FaderScreen::Faders { count } => combo(ui, "Faders", count, &FaderScreen::FADER_COUNTS),
                FaderScreen::Buttons { groups, per_group } => {
                    combo(ui, "Groups", groups, &FaderScreen::GROUP_COUNTS);
                    combo(ui, "Buttons per group", per_group, &FaderScreen::BUTTON_COUNTS);
                }
            }
            ui.add_space(8.0);
            if big_button(ui, "Done", vec2(140.0, 48.0)).clicked() {
                close = true;
            }
        });
        self.fader_screens[screen] = bank;
        if close || modal.should_close() {
            self.bank_editor = None;
        }
    }
}

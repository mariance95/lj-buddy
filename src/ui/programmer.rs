use egui::{Align, Align2, CornerRadius, Id, Layout, RichText, Stroke, Ui, pos2, vec2};

use super::Console;
use super::setup::{Entry, Field};
use crate::command;
use crate::effects::Channel;
use crate::show::Attribute;
use crate::theme::{ACCENT, BG, DIM, ERROR, PANEL, PANEL2, PANEL3, TEXT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Function {
    Store,
    Move,
    Copy,
    Delete,
    Label,
}

impl Function {
    pub(super) fn name(self) -> &'static str {
        match self {
            Function::Store => "Store",
            Function::Move => "Move",
            Function::Copy => "Copy",
            Function::Delete => "Delete",
            Function::Label => "Label",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Function::Store => "Store: tap a preset to store the selected fixtures there",
            Function::Move => "Move: tap the preset to move, then the place where it goes",
            Function::Copy => "Copy: tap the preset to copy, then the place for the copy (or tap an effect)",
            Function::Delete => "Delete: tap a preset or an effect to delete it",
            Function::Label => "Label: tap a preset or an effect to name it",
        }
    }
}

pub(super) const FUNCTION_KEYS: [&str; 12] = ["Store", "Highlight", "Blind", "Move", "Copy", "Delete", "Assign", "Label", "Set", "Attribute", "Fixture", "Group"];

const KEYS: [&[&str]; 4] = [&["7", "8", "9", "Thru", "+"], &["4", "5", "6", "At", "-"], &["1", "2", "3", "Full", "Clear"], &["0", ".", "Out", "Enter"]];

const KEY_HEIGHT: f32 = 44.0;
const GAP: f32 = 5.0;
pub(super) const DRAWER_WIDTH: f32 = 430.0;

impl Console {
    pub(super) fn run(&mut self) {
        let input = std::mem::take(&mut self.line);
        let show = &self.show;
        let parsed = command::parse(&input, &|group| show.group_members(group));
        self.message = match parsed {
            Ok(parsed) => {
                let mut parts = Vec::new();
                if let Some(ids) = &parsed.selection {
                    parts.push(format!("{} selected", self.show.select(ids)));
                }
                if let Some(level) = parsed.level {
                    let changed = self.show.set_channel(self.channel, level);
                    parts.push(format!("{changed} {} at {:.0}%", self.channel.name(), level * 100.0));
                }
                Ok(format!("{input}  →  {}", parts.join(", ")))
            }
            Err(error) => {
                self.line = input;
                Err(error.to_string())
            }
        };
    }

    pub(super) fn press(&mut self, key: &str) {
        match key {
            "Enter" => self.run(),
            "Clear" if self.function.is_some() => {
                self.disarm();
                self.message = Ok("Function cancelled".into());
            }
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

    fn disarm(&mut self) {
        self.function = None;
        self.function_source = None;
    }

    fn arm(&mut self, function: Function) {
        if self.function == Some(function) {
            self.disarm();
            self.message = Ok(format!("{} cancelled", function.name()));
        } else {
            self.function = Some(function);
            self.function_source = None;
            self.message = Ok(function.hint().into());
        }
    }

    fn function_key(&mut self, key: &str) {
        match key {
            "Store" => self.arm(Function::Store),
            "Move" => self.arm(Function::Move),
            "Copy" => self.arm(Function::Copy),
            "Delete" => self.arm(Function::Delete),
            "Label" => self.arm(Function::Label),
            "Highlight" => {
                self.show.highlight = !self.show.highlight;
                self.message = Ok(if self.show.highlight { "Highlight on: selected fixtures at full white" } else { "Highlight off" }.into());
            }
            "Blind" => {
                let on = self.show.blind.is_none();
                self.show.set_blind(on);
                self.message = Ok(if on { "Blind on: changes stay off stage until Blind is off" } else { "Blind off: changes are live" }.into());
            }
            "Attribute" => self.attribute_bank = !self.attribute_bank,
            "Fixture" | "Group" => command::append(&mut self.line, key),
            _ => self.message = Ok(format!("{key} is not defined yet")),
        }
        self.focus_line = true;
    }

    fn key_lit(&self, key: &str) -> bool {
        match key {
            "Highlight" => self.show.highlight,
            "Blind" => self.show.blind.is_some(),
            "Attribute" => self.attribute_bank,
            _ => self.function.is_some_and(|f| f.name() == key),
        }
    }

    pub(super) fn pool_function(&mut self, attribute: Attribute, number: u16) {
        let Some(function) = self.function else { return };
        let name = format!("{} {number}", attribute.name());
        let exists = self.show.pool(attribute).presets.contains_key(&number);
        match function {
            Function::Store => {
                if self.show.store(attribute, number) {
                    self.message = Ok(format!("Stored {name}"));
                    self.disarm();
                } else {
                    self.message = Err("Select fixtures to store".into());
                }
            }
            _ if !exists && self.function_source.is_none() => self.message = Err(format!("{name} is empty")),
            Function::Delete => {
                self.show.delete_preset(attribute, number);
                self.message = Ok(format!("{name} deleted"));
                self.disarm();
            }
            Function::Label => {
                let current = self.show.pool(attribute).presets[&number].name.clone();
                self.entry = Some(Entry::letters(Field::PresetName(attribute, number), format!("Name for {name}"), current));
                self.disarm();
            }
            Function::Move | Function::Copy => match self.function_source {
                None => {
                    self.function_source = Some((attribute, number));
                    self.message = Ok(format!("{} {name}: now tap where it goes", function.name()));
                }
                Some((from_attribute, _)) if from_attribute != attribute => {
                    self.message = Err(format!("Pick a place in the {} pool", from_attribute.name()));
                }
                Some((_, from)) if from == number => self.message = Err("Pick a different place".into()),
                Some((_, from)) => {
                    if function == Function::Move {
                        self.show.move_preset(attribute, from, number);
                    } else {
                        self.show.copy_preset(attribute, from, number);
                    }
                    let verb = if function == Function::Move { "moved" } else { "copied" };
                    self.message = Ok(format!("{} {from} {verb} to {number}", attribute.name()));
                    self.disarm();
                }
            },
        }
    }

    pub(super) fn programmer(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().id_salt("programmer").show(ui, |ui| self.programmer_keys(ui));
    }

    fn programmer_keys(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let full = ui.available_width();
        let mut pressed: Option<&str> = None;

        let wide = ((full - 3.0 * GAP) / 4.0).max(20.0);
        for row in FUNCTION_KEYS.chunks(4) {
            ui.horizontal(|ui| {
                for &key in row {
                    let pending = matches!(key, "Assign" | "Set");
                    let (fill, ink) = if self.key_lit(key) {
                        (ACCENT, BG)
                    } else if pending {
                        (PANEL2, DIM)
                    } else {
                        (PANEL3, TEXT)
                    };
                    let button = egui::Button::new(RichText::new(key).size(14.0).color(ink)).fill(fill);
                    if ui.add_sized([wide, KEY_HEIGHT], button).clicked() {
                        pressed = Some(key);
                    }
                }
            });
        }
        if self.attribute_bank {
            let third = ((full - 2.0 * GAP) / 3.0).max(20.0);
            ui.horizontal(|ui| {
                for channel in Channel::ALL {
                    let button = egui::Button::selectable(self.channel == channel, RichText::new(channel.name()).size(14.0));
                    let response = ui.add_sized([third, 40.0], button);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Attribute {}", channel.name())));
                    if response.clicked() {
                        self.channel = channel;
                        self.message = Ok(format!("At and the fader now change {}", channel.name()));
                    }
                }
            });
        }
        ui.add_space(4.0);

        let narrow = ((full - 4.0 * GAP) / 5.0).max(20.0);
        for row in KEYS {
            ui.horizontal(|ui| {
                for &key in row {
                    let mut button = egui::Button::new(RichText::new(key).monospace().size(14.0));
                    if key == "Enter" {
                        button = button.fill(ACCENT.gamma_multiply(0.85));
                    } else if key == "Clear" {
                        button = button.fill(ERROR.gamma_multiply(0.6));
                    }
                    let width = if key == "Enter" { narrow * 2.0 + GAP } else { narrow };
                    if ui.add_sized([width, KEY_HEIGHT], button).clicked() {
                        pressed = Some(key);
                    }
                }
            });
        }
        match pressed {
            Some(key) if FUNCTION_KEYS.contains(&key) => self.function_key(key),
            Some(key) => self.press(key),
            None => {}
        }

        ui.add_space(6.0);
        let channel = self.channel;
        match self.show.selected_value(channel) {
            Some(level) => {
                let mut percent = level * 100.0;
                ui.spacing_mut().slider_width = (full - 110.0).max(40.0);
                if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix("%").fixed_decimals(0).text(channel.name())).changed() {
                    self.show.set_channel(channel, percent / 100.0);
                }
            }
            None => {
                ui.label(RichText::new(format!("Select fixtures with {} to change it", channel.name())).color(DIM));
            }
        }
    }

    pub(super) fn command_drawer(&mut self, ctx: &egui::Context) {
        if !self.programmer_open {
            return;
        }
        let anchor = self.command_button;
        let frame = egui::Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, ACCENT))
            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 })
            .inner_margin(egui::Margin::same(12));
        egui::Area::new(Id::unique("command-drawer"))
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos2(anchor.left() - 6.0, anchor.bottom()))
            .constrain(true)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(DRAWER_WIDTH);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("PROGRAMMER").monospace().color(DIM));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("{} selected", self.show.selection.len())).monospace().color(ACCENT));
                        });
                    });
                    self.programmer_keys(ui);
                });
            });
        let tab = egui::Rect::from_min_max(pos2(anchor.left() - 7.0, anchor.top() + 8.0), pos2(anchor.left(), anchor.bottom()));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("command-tab"))).rect_filled(tab, 0.0, ACCENT);
    }
}

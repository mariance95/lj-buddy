use egui::{Align2, Color32, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use crate::command::{self, Level};
use crate::effects::Channel;
use crate::show::Attribute;
use crate::theme::{ACCENT, BG, DIM, ERROR, PANEL, PANEL2, PANEL3, RED, TEXT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Function {
    Store,
    Move,
    Copy,
    Delete,
    Label,
    Assign,
    Edit,
    Style,
    DeleteStyle,
    On,
    Off,
    Lock,
    Unlock,
    LockPass,
}

impl Function {
    pub(super) fn name(self) -> &'static str {
        match self {
            Function::Store => "Store",
            Function::Move => "Move",
            Function::Copy => "Copy",
            Function::Delete => "Delete",
            Function::Label => "Label",
            Function::Assign => "Assign",
            Function::Edit => "Edit",
            Function::Style => "Style",
            Function::DeleteStyle => "Delete Style",
            Function::On => "On",
            Function::Off => "Off",
            Function::Lock => "Lock",
            Function::Unlock => "Unlock",
            Function::LockPass => "LockPass",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Function::Store => "Store: tap a pool place to store there",
            Function::Move => "Move: tap the pool item to move, then the place where it goes",
            Function::Copy => "Copy: tap the pool item to copy, then the place for the copy",
            Function::Delete => "Delete: tap a pool item to delete it",
            Function::Label => "Label: tap a pool item to name it",
            Function::Assign => "Assign: tap a group, effect, sequence or preset, then the executor",
            Function::Edit => "Edit: tap an executor to edit it, or type Exec 1.1 Enter",
            Function::Style => "Style: tap a pool item to draw its picture",
            Function::DeleteStyle => "Delete Style: tap a pool item to remove its picture",
            Function::On => "On: tap an effect or an executor",
            Function::Off => "Off: tap an effect or an executor",
            Function::Lock => "Lock: tap a pool item, window, screen or executor, or type what to lock (press again for Unlock)",
            Function::Unlock => "Unlock: tap or type what to unlock (press again for LockPass)",
            Function::LockPass => "LockPass: tap or type what to lock with a password",
        }
    }
}

const EDITING: [&str; 5] = ["Delete", "Move", "Copy", "On", "Off"];
const OBJECTS: [&str; 5] = ["Group", "Fixture", "Attribute", "Preset", "Effect"];
const COLUMNS: [&[&str]; 4] = [&["Store", "Back!", "Edit"], &["Highlight", "Park", "Lock"], &["Exec", "Cue", "Assign", "Label", "Style"], &["Blind", "BlackOut", "Page"]];
const ROWS: usize = 5;
const MASTER_WIDTH: f32 = 64.0;

fn function_key(key: &str) -> bool {
    EDITING.contains(&key) || OBJECTS.contains(&key) || COLUMNS.iter().any(|column| column.contains(&key))
}

const KEYS: [[&str; 5]; 4] = [["7", "8", "9", "Thru", "+"], ["4", "5", "6", "At", "-"], ["1", "2", "3", "Full", "Clear"], ["0", ".", "Preset", "Out", "Enter"]];

fn last_word(line: &str) -> Option<&str> {
    line.split_whitespace().last()
}

fn replace_last_word(line: &mut String, word: Option<&str>) {
    let trimmed = line.trim_end();
    let keep = trimmed.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    line.truncate(keep);
    match word {
        Some(word) => line.push_str(word),
        None => *line = line.trim_end().to_string(),
    }
}

const KEY_HEIGHT: f32 = 44.0;
const GAP: f32 = 5.0;
pub(super) const DRAWER_WIDTH: f32 = 500.0;

impl Console {
    pub(super) fn run(&mut self) {
        let mut input = std::mem::take(&mut self.line);
        if let Some(function) = self.function
            && matches!(function, Function::Delete | Function::Copy | Function::Move | Function::Label | Function::Style | Function::Assign | Function::Edit | Function::On | Function::Off | Function::Lock | Function::Unlock | Function::LockPass)
            && !input.trim().to_ascii_lowercase().starts_with(&function.name().to_ascii_lowercase())
            && !input.trim().is_empty()
        {
            input = format!("{} {}", function.name(), input.trim());
        }
        let typed = input.clone();
        self.log_line(format!("> {input}"), false);
        if self.global_locked() && !input.split_whitespace().map(str::to_ascii_lowercase).eq(["unlock", "global"]) {
            self.message = Err("Everything is locked: only Unlock Global works".into());
            return;
        }
        let show = &self.show;
        let fixtures: Vec<u32> = show.fixtures.iter().filter(|f| f.typed.as_ref().is_none_or(|t| t.parent.is_none())).map(|f| f.id).collect();
        let parsed = command::parse_full(&input, &|group| show.group_members(group), &fixtures, &show.selection);
        self.message = match parsed {
            Ok(parsed) => {
                let mut parts = Vec::new();
                if let Some(ids) = &parsed.selection {
                    parts.push(format!("{} selected", self.show.select(ids)));
                }
                if let Some(action) = parsed.action {
                    self.disarm();
                    match self.run_action(action) {
                        Ok(text) => parts.push(text),
                        Err(error) => {
                            self.message = Err(error);
                            self.record(&typed);
                            return;
                        }
                    }
                }
                match parsed.level {
                    Some(Level::Value(level)) => {
                        let changed = self.show.set_channel(self.channel, level);
                        parts.push(format!("{changed} {} at {}", self.channel.name(), crate::show::value_text(level)));
                    }
                    Some(Level::Preset(kind, number)) => {
                        let Some(attribute) = Attribute::from_index(kind) else {
                            self.line = input;
                            self.message = Err(format!("There is no preset type {kind}"));
                            return;
                        };
                        let preset = self.show.pool(attribute).presets.get(&number);
                        if preset.is_some_and(|p| !p.universal() && !self.show.selection.iter().any(|id| p.fixtures.contains(id))) {
                            self.line = input;
                            self.message = Err(format!("Preset {kind}.{number} does not belong to the selection"));
                            return;
                        }
                        match self.show.apply(attribute, number) {
                            Some(changed) => parts.push(format!("Preset {kind}.{number} ({}) on {changed}", self.show.pool(attribute).presets[&number].name)),
                            None => {
                                self.line = input;
                                self.message = Err(format!("Preset {kind}.{number} is empty"));
                                return;
                            }
                        }
                    }
                    None => {}
                }
                if let Some(edit) = parsed.edit {
                    let page = edit.page.unwrap_or(self.page);
                    self.function = None;
                    self.open_exec_editor(page, edit.exec, edit.cue);
                    parts.push(format!("editing Exec {page}.{}", edit.exec));
                }
                if let Some(store) = parsed.store {
                    match store {
                        command::StoreTarget::Pending => {
                            self.function = Some(Function::Store);
                            self.function_source = None;
                            parts.push("Store: tap a group, pool place or executor".into());
                        }
                        command::StoreTarget::Group(number) => {
                            self.checkpoint();
                            if self.show.store_group(number, self.show.selection.clone()) {
                                parts.push(format!("stored in Group {number}"));
                            } else {
                                parts.push("nothing selected to store".into());
                            }
                            self.function = None;
                        }
                        command::StoreTarget::Exec(page, exec) => {
                            let current = self.page;
                            if let Some(page) = page {
                                self.page = page;
                            }
                            self.function = Some(Function::Store);
                            self.exec_function(exec);
                            self.page = current;
                            parts.push(format!("stored in Exec {}.{exec}", page.unwrap_or(current)));
                        }
                    }
                }
                if let Some(page) = parsed.page {
                    self.go_page(page);
                    parts.push(format!("page {page}"));
                }
                Ok(format!("{input}  →  {}", parts.join(", ")))
            }
            Err(error) => {
                self.line = input;
                Err(error.to_string())
            }
        };
        self.record(&typed);
    }

    pub(super) fn press(&mut self, key: &str) {
        match key {
            "Enter" => self.run(),
            "Clear" if !self.line.trim().is_empty() && !["Store", "Edit"].contains(&self.line.trim()) => self.line.clear(),
            "Clear" => {
                self.disarm();
                self.line.clear();
                let now = self.now;
                self.clear_taps.retain(|t| now - t < 0.6);
                self.clear_taps.push(now);
                self.show.selection.clear();
                self.message = Ok("Selection cleared".into());
                if self.clear_taps.len() >= 2 {
                    self.show.clear_programmer();
                    self.effect_edit = self.effect_edit.filter(|id| *id != crate::show::DRAFT);
                    self.message = Ok("Selection and programmer cleared".into());
                }
                if self.clear_taps.len() >= 3 {
                    self.close_windows();
                    self.clear_taps.clear();
                    self.message = Ok("Selection, programmer and windows cleared".into());
                }
            }
            "Full" | "Out" => {
                command::append(&mut self.line, key);
                self.run();
            }
            _ => command::append(&mut self.line, key),
        }
        self.focus_line = true;
    }

    pub(super) fn close_windows(&mut self) {
        self.programmer_open = false;
        self.open_effects(false);
        self.pages_open = false;
        self.wheels_open = false;
        self.menu = None;
        self.entry = None;
        self.exec_editor = None;
        self.style_editor = None;
        self.picker = None;
        self.save_menu = false;
        self.attribute_picker = false;
        self.stage_setup = false;
        self.stage_edit = false;
        self.setup_open = false;
    }

    fn disarm(&mut self) {
        self.function = None;
        self.function_source = None;
    }

    fn arm(&mut self, function: Function) {
        let word = if function == Function::DeleteStyle { "Style" } else { function.name() };
        if self.function == Some(function) {
            self.disarm();
            if self.line.trim_end().ends_with(word) {
                let keep = self.line.trim_end().len() - word.len();
                self.line.truncate(keep);
                self.line = self.line.trim_end().to_string();
            }
            self.message = Ok(format!("{} cancelled", function.name()));
        } else {
            self.function = Some(function);
            self.function_source = None;
            self.copy_source = None;
            if function != Function::Store && !self.line.trim_end().ends_with(word) {
                command::append(&mut self.line, word);
            }
            self.armed_line = true;
            self.message = Ok(function.hint().into());
        }
    }

    fn function_key(&mut self, key: &str) {
        match key {
            "Store" => {
                self.arm(Function::Store);
                if self.function == Some(Function::Store) && self.line.trim().is_empty() {
                    self.line = "Store".into();
                } else if self.function.is_none() && self.line.starts_with("Store") {
                    self.line.clear();
                }
            }
            "Move" => self.arm(Function::Move),
            "Copy" => self.arm(Function::Copy),
            "On" => self.arm(Function::On),
            "Off" => self.arm(Function::Off),
            "Delete" => self.arm(Function::Delete),
            "Label" => self.arm(Function::Label),
            "Style" if self.function == Some(Function::Delete) => self.arm(Function::DeleteStyle),
            "Style" => self.arm(Function::Style),
            "Back!" => self.back(),
            "BlackOut" => {
                self.blackout = !self.blackout;
                self.message = Ok(if self.blackout { "BlackOut: every dimmer at 0" } else { "BlackOut off" }.into());
            }
            "Assign" => self.arm(Function::Assign),
            "Edit" => {
                if self.line.trim().is_empty() {
                    self.arm(Function::Edit);
                } else {
                    command::append(&mut self.line, key);
                }
            }
            "Exec" | "Cue" => command::append(&mut self.line, key),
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
            "Fixture" if last_word(&self.line) == Some("Fixture") => replace_last_word(&mut self.line, Some("Selection")),
            "Park" => match last_word(&self.line) {
                Some("Park") => replace_last_word(&mut self.line, Some("Unpark")),
                Some("Unpark") => replace_last_word(&mut self.line, None),
                _ => command::append(&mut self.line, "Park"),
            },
            "Lock" => {
                let next = match self.function {
                    Some(Function::Lock) => Some(Function::Unlock),
                    Some(Function::Unlock) => Some(Function::LockPass),
                    Some(Function::LockPass) => None,
                    _ => {
                        self.arm(Function::Lock);
                        return;
                    }
                };
                let word = next.map(Function::name);
                replace_last_word(&mut self.line, word);
                self.function = next;
                self.message = Ok(next.map_or("Lock cancelled", |f| f.hint()).into());
            }
            "Fixture" | "Group" | "Page" | "Preset" => command::append(&mut self.line, key),
            "Effect" => command::append(&mut self.line, "Fx"),
            _ => self.message = Ok(format!("{key} is not defined yet")),
        }
        self.focus_line = true;
    }

    fn key_label(&self, key: &'static str) -> &'static str {
        match key {
            "Lock" => self.function.filter(|f| matches!(f, Function::Unlock | Function::LockPass)).map_or("Lock", Function::name),
            "Park" if last_word(&self.line) == Some("Unpark") => "Unpark",
            _ => key,
        }
    }

    fn key_lit(&self, key: &str) -> bool {
        match key {
            "Lock" => matches!(self.function, Some(Function::Lock | Function::Unlock | Function::LockPass)),
            "Park" => matches!(last_word(&self.line), Some("Park" | "Unpark")),
            "Highlight" => self.show.highlight,
            "Blind" => self.show.blind.is_some(),
            "Attribute" => self.attribute_bank,
            "BlackOut" => self.blackout,
            "Style" => matches!(self.function, Some(Function::Style | Function::DeleteStyle)),
            _ => self.function.is_some_and(|f| f.name() == key),
        }
    }

    pub(super) fn programmer_keys(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let full = ui.available_width();
        let mut pressed: Option<&str> = None;

        let key_button = |this: &Self, ui: &mut Ui, key: &'static str, width: f32| -> bool {
            let (fill, ink) = if key == "Store" {
                (if this.key_lit(key) { RED.gamma_multiply(1.3) } else { RED }, TEXT)
            } else if key == "BlackOut" && this.blackout {
                (ERROR, BG)
            } else if this.key_lit(key) {
                (ACCENT, BG)
            } else {
                (PANEL3, TEXT)
            };
            let response = ui.add_sized([width, KEY_HEIGHT], egui::Button::new(RichText::new(this.key_label(key)).size(14.0).color(ink)).fill(fill));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, key));
            response.clicked()
        };
        let fifth = ((full - 4.0 * GAP) / 5.0).max(20.0);
        ui.horizontal(|ui| {
            for key in EDITING {
                if key_button(self, ui, key, fifth) {
                    pressed = Some(key);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for key in OBJECTS {
                if key_button(self, ui, key, fifth) {
                    pressed = Some(key);
                }
            }
        });
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(2.0);
        let spread = 3.0 * GAP;
        let wide = ((full - MASTER_WIDTH - 4.0 * spread) / 4.0).max(20.0);
        ui.horizontal_top(|ui| {
            egui::Grid::new("function-keys").spacing(vec2(spread, GAP)).show(ui, |ui| {
                for row in 0..ROWS {
                    for column in COLUMNS {
                        let slot = ROWS - 1 - row;
                        let Some(&key) = column.get(slot) else {
                            ui.allocate_exact_size(vec2(wide, KEY_HEIGHT), Sense::hover());
                            continue;
                        };
                        if key_button(self, ui, key, wide) {
                            pressed = Some(key);
                        }
                    }
                    ui.end_row();
                }
            });
            self.master_fader(ui, vec2(MASTER_WIDTH, ROWS as f32 * (KEY_HEIGHT + GAP) - GAP));
        });
        if self.attribute_bank {
            let third = ((full - 2.0 * GAP) / 3.0).max(20.0);
            ui.horizontal(|ui| {
                for channel in Channel::PROGRAMMER {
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
                for key in row {
                    let mut button = egui::Button::new(RichText::new(key).monospace().size(14.0));
                    if key == "Enter" {
                        button = button.fill(ACCENT.gamma_multiply(0.85));
                    } else if key == "Clear" {
                        button = button.fill(ERROR.gamma_multiply(0.6));
                    }
                    if ui.add_sized([narrow, KEY_HEIGHT], button).clicked() {
                        pressed = Some(key);
                    }
                }
            });
        }
        match pressed {
            Some(key) if function_key(key) => self.function_key(key),
            Some(key) => self.press(key),
            None => {}
        }

    }

    fn master_fader(&mut self, ui: &mut Ui, size: egui::Vec2) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::slider(true, self.master as f64, "Master"));
        let track = Rect::from_min_max(rect.min + vec2(0.0, 34.0), rect.max - vec2(0.0, 30.0));
        if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.master = ((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0);
        }
        let painter = ui.painter();
        painter.rect(rect, 6.0, PANEL2, Stroke::new(1.0, if self.blackout { ERROR } else { Color32::from_gray(60) }), StrokeKind::Inside);
        painter.text(rect.center_top() + vec2(0.0, 4.0), Align2::CENTER_TOP, "MASTER", FontId::monospace(10.0), DIM);
        let slot = Rect::from_center_size(track.center(), vec2(8.0, track.height()));
        painter.rect_filled(slot, 4.0, Color32::from_gray(20));
        let top = track.bottom() - self.master * track.height();
        painter.rect_filled(Rect::from_min_max(pos2(slot.left(), top), slot.max), 4.0, ACCENT.gamma_multiply(0.8));
        painter.rect(Rect::from_center_size(pos2(track.center().x, top), vec2(rect.width() - 12.0, 20.0)), 4.0, PANEL3, Stroke::new(1.0, DIM), StrokeKind::Inside);
        painter.text(rect.center_bottom() - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, format!("{:.0}%", self.master * 100.0), FontId::monospace(12.0), TEXT);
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
        let pivot = pos2(anchor.left() - 6.0, self.drawer_bottom(anchor));
        let shown = Self::drawer_area(ctx, "command-drawer", pivot)
            .show(ctx, |ui| {
                super::unclip(ui);
                frame.show(ui, |ui| super::steady(ui, "command", |ui| {
                    ui.set_width(DRAWER_WIDTH);
                    self.programmer_keys(ui);
                }));
            });
        Self::fit_drawer(ctx, &shown.response, pivot);
        let tab = egui::Rect::from_min_max(pos2(anchor.left() - 7.0, anchor.top() + 8.0), pos2(anchor.left(), anchor.bottom()));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("command-tab"))).rect_filled(tab, 0.0, ACCENT);
    }
}

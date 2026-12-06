//! Masters: the speed masters under the Display button. Effects pick one with M. Speed in the
//! effect editor and an executor runs one with Assign MSpeed n At Exec p.e.

use egui::{Align2, FontId, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use super::setup::{Entry, Field};
use crate::show::{DEFAULT_BPM, MASTER_BPM, MasterSpeed};
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL, PANEL2, PANEL3, TEXT};

const COLUMN: f32 = 72.0;
const FADER: f32 = 210.0;
const VISIBLE: f32 = 8.0;
pub(super) const MASTERS_MAX: usize = 32;

impl Console {
    pub(super) fn masters_button(&mut self, ui: &mut Ui, width: f32) {
        let on = self.masters_open;
        let (fill, ink) = if on { (ACCENT, BG()) } else { (PANEL2(), TEXT()) };
        ui.add_space(4.0);
        let response = ui.add(egui::Button::new(RichText::new("M. Speed").strong().size(14.0).color(ink)).fill(fill).min_size(vec2(width, width)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "M. Speed"));
        self.masters_button = response.rect;
        if response.clicked() {
            self.masters_open = !on;
            if self.masters_open {
                self.displays_open = false;
                self.groups_open = false;
            }
        }
    }

    /// Taps a tempo on master `number` (1 is the first).
    fn master_learn(&mut self, number: u8, now: f64) {
        let taps = self.master_taps.entry(number).or_default();
        taps.retain(|t| now - t < 3.0);
        taps.push(now);
        if taps.len() < 2 {
            self.message = Ok(format!("MSpeed {number}: keep tapping the tempo"));
            return;
        }
        let average = taps.windows(2).map(|w| w[1] - w[0]).sum::<f64>() / (taps.len() - 1) as f64;
        let bpm = (60.0 / average) as f32;
        self.set_master_bpm(number, bpm.round());
        self.message = Ok(format!("MSpeed {number} at {bpm:.0} BPM"));
    }

    /// The faders of the speed masters, beside the Masters button.
    pub(super) fn masters_panel(&mut self, ctx: &egui::Context) {
        if !self.masters_open {
            return;
        }
        let anchor = self.masters_button;
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(8));
        let gap = 6.0;
        let now = ctx.input(|i| i.time);
        let mut learn = None;
        let mut reset = None;
        let mut level = None;
        let mut rename = None;
        let mut add = false;
        egui::Area::new(Id::unique("masters-panel")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(pos2(anchor.left() - 6.0, anchor.top())).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("M. SPEED").monospace().color(DIM()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::close_x(ui) {
                            self.masters_open = false;
                        }
                    });
                });
                let count = self.show.masters.len() as f32 + 1.0;
                let width = count.min(VISIBLE) * (COLUMN + gap) - gap;
                ui.set_min_width(width);
                egui::ScrollArea::horizontal().id_salt("master-faders").max_width(width).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        for (index, master) in self.show.masters.iter().enumerate() {
                            let number = index as u8 + 1;
                            ui.vertical(|ui| {
                                ui.set_width(COLUMN);
                                let name = ui.add(egui::Button::new(RichText::new(&master.name).size(12.0)).min_size(vec2(COLUMN, 30.0)).truncate());
                                name.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("MSpeed {number} name")));
                                if name.clicked() {
                                    rename = Some((number, master.name.clone()));
                                }
                                ui.add_sized(vec2(COLUMN, 18.0), egui::Label::new(RichText::new(format!("{:.0} BPM", master.bpm)).monospace().size(11.0).color(ACCENT)));
                                if let Some(value) = fader(ui, number, master) {
                                    level = Some((number, value));
                                }
                                let tap = ui.add(egui::Button::new(RichText::new("Learn").size(12.0)).min_size(vec2(COLUMN, 30.0)));
                                tap.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("MSpeed {number} learn")));
                                if tap.clicked() {
                                    learn = Some(number);
                                }
                                let rate = ui.add(egui::Button::new(RichText::new("Rate 1").size(12.0)).min_size(vec2(COLUMN, 30.0)));
                                rate.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("MSpeed {number} rate 1")));
                                if rate.clicked() {
                                    reset = Some(number);
                                }
                                ui.label(RichText::new(format!("MS {number}")).monospace().size(10.0).color(DIM()));
                            });
                        }
                        if self.show.masters.len() < MASTERS_MAX {
                            let (rect, response) = ui.allocate_exact_size(vec2(COLUMN, FADER + 136.0), Sense::click());
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add master"));
                            let painter = ui.painter();
                            painter.rect(rect, crate::theme::round(6.0), if response.hovered() { PANEL3() } else { PANEL2() }, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
                            painter.text(rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(28.0), ACCENT);
                            add = response.clicked();
                        }
                    });
                });
                ui.label(RichText::new("Effects pick a master with M. Speed. On an executor: Assign MSpeed 1 At Exec 1.1").size(11.0).color(DIM()));
            });
        });
        if let Some((number, value)) = level {
            self.set_master_bpm(number, (value * MASTER_BPM).round());
        }
        if let Some(number) = learn {
            self.master_learn(number, now);
        }
        if let Some(number) = reset {
            self.set_master_bpm(number, DEFAULT_BPM);
            self.message = Ok(format!("MSpeed {number} back to {DEFAULT_BPM:.0} BPM"));
        }
        if let Some((number, name)) = rename {
            self.entry = Some(Entry::letters(Field::MasterName(number), format!("Name for MSpeed {number}"), name));
        }
        if add {
            let number = self.show.masters.len() + 1;
            self.show.masters.push(MasterSpeed { name: format!("Speed {number}"), bpm: DEFAULT_BPM });
            self.message = Ok(format!("MSpeed {number} added"));
        }
    }
}

impl Console {
    pub(super) fn groups_button(&mut self, ui: &mut Ui, width: f32) {
        let on = self.groups_open;
        let (fill, ink) = if on { (ACCENT, BG()) } else { (PANEL2(), TEXT()) };
        ui.add_space(4.0);
        let response = ui.add(egui::Button::new(RichText::new("M. Groups").strong().size(14.0).color(ink)).fill(fill).min_size(vec2(width, width)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "M. Groups"));
        self.groups_button = response.rect;
        if response.clicked() {
            self.groups_open = !on;
            if self.groups_open {
                self.displays_open = false;
                self.masters_open = false;
            }
        }
    }

    /// One intensity master per pool group, beside the M. Groups button. They need no executor;
    /// a group assigned to an executor moves the same master.
    pub(super) fn groups_panel(&mut self, ctx: &egui::Context) {
        if !self.groups_open {
            return;
        }
        use crate::playback::Hold;
        let anchor = self.groups_button;
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(8));
        let gap = 6.0;
        let groups: Vec<(u32, String)> = self.show.pool_groups.iter().map(|(id, g)| (*id, g.name.clone())).collect();
        let room = ((anchor.left() - 30.0) / (COLUMN + gap)).floor().max(1.0);
        let mut level = None;
        let mut holds: Vec<(u32, Option<Hold>)> = Vec::new();
        egui::Area::new(Id::unique("groups-panel")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(pos2(anchor.left() - 6.0, anchor.top().min(ctx.content_rect().bottom() - FADER - 200.0).max(0.0))).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("M. GROUPS").monospace().color(DIM()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::close_x(ui) {
                            self.groups_open = false;
                        }
                    });
                });
                if groups.is_empty() {
                    ui.label(RichText::new("No groups yet: store one in the Groups pool and its master shows here").color(DIM()));
                    return;
                }
                let count = (groups.len() as f32).min(10.0).min(room);
                let width = count * (COLUMN + gap) - gap;
                ui.set_min_width(width);
                egui::ScrollArea::horizontal().id_salt("group-faders").max_width(width).min_scrolled_width(width).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        for (group, name) in &groups {
                            let group = *group;
                            let current = self.group_level(group);
                            ui.vertical(|ui| {
                                ui.set_width(COLUMN);
                                ui.add_sized(vec2(COLUMN, 30.0), egui::Label::new(RichText::new(name).size(12.0)).truncate());
                                ui.add_sized(vec2(COLUMN, 18.0), egui::Label::new(RichText::new(format!("{:.0}%", current * 100.0)).monospace().size(11.0).color(ACCENT)));
                                if let Some(value) = level_fader(ui, &format!("Group {group} master"), current) {
                                    level = Some((group, value));
                                }
                                for (text, hold) in [("Full", Hold::Full), ("Flash", Hold::Flash), ("Black", Hold::Black)] {
                                    let key = ui.add(egui::Button::new(RichText::new(text).size(12.0)).min_size(vec2(COLUMN, 30.0)).sense(Sense::click_and_drag()));
                                    key.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Group {group} {}", text.to_lowercase())));
                                    if key.is_pointer_button_down_on() {
                                        if self.group_holds.get(&group) != Some(&hold) {
                                            holds.push((group, Some(hold)));
                                        }
                                    } else if hold != Hold::Full && self.group_holds.get(&group) == Some(&hold) {
                                        holds.push((group, None));
                                    }
                                }
                                ui.label(RichText::new(format!("G {group}")).monospace().size(10.0).color(DIM()));
                            });
                        }
                    });
                });
            });
        });
        if let Some((group, value)) = level {
            self.set_group_level(group, value);
        }
        for (group, hold) in holds {
            self.group_hold(group, hold);
        }
    }
}

/// A vertical fader for a level from 0 to 1: returns the new level when it moves.
fn level_fader(ui: &mut Ui, label: &str, value: f32) -> Option<f32> {
    let (rect, response) = ui.allocate_exact_size(vec2(COLUMN, FADER), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, value as f64, label));
    let painter = ui.painter();
    let track = egui::Rect::from_center_size(rect.center(), vec2(14.0, rect.height() - 24.0));
    painter.rect(rect, crate::theme::round(6.0), PANEL2(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    painter.rect_filled(track, crate::theme::round(4.0), egui::Color32::from_gray(20));
    let fill = egui::Rect::from_min_max(pos2(track.left(), track.bottom() - track.height() * value), track.max);
    painter.rect_filled(fill, crate::theme::round(4.0), ACCENT.gamma_multiply(0.7));
    let knob = egui::Rect::from_center_size(pos2(track.center().x, track.bottom() - track.height() * value), vec2(COLUMN - 16.0, 14.0));
    painter.rect(knob, crate::theme::round(3.0), egui::Color32::from_gray(200), Stroke::new(1.0, BG()), StrokeKind::Inside);
    let mut changed = None;
    if let Some(pos) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        changed = Some(((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0));
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            changed = Some((value + scroll / 2000.0).clamp(0.0, 1.0));
        }
    }
    changed
}

/// A vertical fader for a master speed: returns the new level (0 to 1) when it moves.
fn fader(ui: &mut Ui, number: u8, master: &MasterSpeed) -> Option<f32> {
    level_fader(ui, &format!("MSpeed {number}"), (master.bpm / MASTER_BPM).clamp(0.0, 1.0))
}

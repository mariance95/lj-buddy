use egui::{Align2, Id, Rect, RichText, vec2};

use super::Console;
use super::controls::Feature;
use super::pools::pool_name;
use crate::effects::Channel;
use crate::playback::Values;
use crate::screens::PoolKind;
use crate::show::{Attribute, PoolGroup};
use crate::theme::{DIM, PANEL, PANEL2, RED, TEXT, INK};

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Editing {
    pub kind: PoolKind,
    pub number: u16,
    pub draft: Option<Values>,
    pub confirm: bool,
}

fn feature_of(attribute: Attribute) -> Option<Feature> {
    match attribute {
        Attribute::Dimmer => Some(Feature::Dimmer),
        Attribute::Position => Some(Feature::Position),
        Attribute::Colour => Some(Feature::Colour),
        Attribute::Gobo => Some(Feature::Gobo),
        Attribute::Beam => Some(Feature::Beam),
        Attribute::Focus => Some(Feature::Focus),
        Attribute::Control => Some(Feature::Control),
        _ => None,
    }
}

impl Console {
    pub(super) fn draft(&self) -> Option<&Values> {
        self.editing.as_ref().and_then(|e| e.draft.as_ref())
    }

    pub(super) fn control_value(&self, channel: Channel) -> Option<f32> {
        match self.draft() {
            Some(draft) => draft.get(channel),
            None if self.show.selection.is_empty() => self.show.universal.get(channel),
            None => self.show.selected_value(channel),
        }
    }

    /// With no fixture selected the value waits in the programmer as a universal value.
    pub(super) fn set_control(&mut self, channel: Channel, level: f32) {
        if let Some(draft) = self.editing.as_mut().and_then(|e| e.draft.as_mut()) {
            draft.set(channel, level);
        } else if self.show.selection.is_empty() {
            self.show.universal.set(channel, level.clamp(0.0, 1.0));
        } else {
            self.show.set_channel(channel, level);
        }
    }

    pub(super) fn nudge_control(&mut self, channel: Channel, delta: f32) {
        if self.draft().is_none() && self.show.selection.is_empty() {
            let from = self.show.universal.get(channel).unwrap_or(0.0);
            self.set_control(channel, from + delta);
        } else if let Some(draft) = self.editing.as_mut().and_then(|e| e.draft.as_mut()) {
            let from = draft.get(channel).unwrap_or(0.0);
            draft.set(channel, (from + delta).clamp(0.0, 1.0));
        } else {
            self.show.nudge_channel(channel, delta);
        }
    }

    pub(super) fn can_control(&self) -> bool {
        true
    }

    fn open_feature(&mut self, attribute: Attribute) {
        match feature_of(attribute) {
            Some(feature) => {
                self.attributes_open = true;
                self.controls_open = Some(feature);
                self.programmer_open = false;
                self.pages_open = false;
                self.open_effects(false);
            }
            None => self.attributes_open = true,
        }
    }

    pub(super) fn slot_edit(&mut self, kind: PoolKind, number: u16) {
        let exists = self.slot(kind, number).is_some();
        let name = format!("{} {number}", pool_name(kind));
        if !matches!(kind, PoolKind::Pages | PoolKind::Sequences) && self.refuse(self.slot_locked(kind, number), name.clone()) {
            return;
        }
        match kind {
            PoolKind::Icons => self.icon_picker = Some(number),
            PoolKind::Timers | PoolKind::Agenda | PoolKind::Profiles | PoolKind::Images | PoolKind::Gels | PoolKind::Timecode => self.extra_create(kind, number),
            PoolKind::Preset(attribute) => {
                let draft = match self.show.pool(attribute).presets.get(&number) {
                    Some(preset) if preset.universal() => Some(preset.common.clone().unwrap_or_default()),
                    Some(preset) => {
                        let fixtures = preset.fixtures.clone();
                        self.show.select(&fixtures);
                        self.show.apply(attribute, number);
                        None
                    }
                    None if self.show.selection.is_empty() => Some(Values::default()),
                    None => None,
                };
                let universal = draft.is_some();
                self.editing = Some(Editing { kind, number, draft, confirm: false });
                self.open_feature(attribute);
                let what = if universal { "universal" } else { "selective" };
                self.message = Ok(format!("Editing {name} ({what}): set the values and press Update"));
            }
            PoolKind::Groups => {
                if exists {
                    let members = self.show.group_members(number as u32);
                    self.show.select(&members);
                } else {
                    self.checkpoint();
                    self.show.pool_groups.insert(number as u32, PoolGroup { name: format!("Group {number}"), fixtures: Vec::new() });
                }
                self.editing = Some(Editing { kind, number, draft: None, confirm: false });
                self.message = Ok(format!("Editing {name}: select its fixtures and press Update"));
            }
            PoolKind::Effects => {
                self.open_effects(true);
                if exists {
                    self.open_effect(number as u32);
                    self.editing = Some(Editing { kind, number, draft: None, confirm: false });
                } else {
                    self.effect_edit = None;
                    self.effect_slot = Some(number as u32);
                    self.message = Ok(format!("Pick an attribute for the new effect in {name}"));
                }
            }
            PoolKind::Views if exists => {
                self.camera = self.show.views[&number].camera;
                self.current_view = Some(number);
                self.stage_edit = true;
                self.message = Ok(format!("Editing {name} on the stage view"));
            }
            PoolKind::Views => {
                self.checkpoint();
                self.store_view(number);
            }
            PoolKind::Stages => {
                self.checkpoint();
                if !exists {
                    let ids = self.show.selection.clone();
                    self.show.store_stage_of(number, &ids, false);
                }
                self.show.recall_stage(number);
                self.world_edit = true;
                self.stage_edit = false;
                self.wheels_open = true;
                self.message = Ok(format!("Editing {name}: place the fixtures and press Update to keep them"));
            }
            PoolKind::Pages => self.go_page(number),
            PoolKind::Sequences => {}
            PoolKind::Filters => {
                if !exists {
                    self.checkpoint();
                    self.show.filters.insert(number, crate::show::Filter { name: format!("Filter {number}"), attributes: crate::show::Attribute::ALL.into_iter().skip(1).collect() });
                }
                self.filter_editor = Some(number);
            }
            PoolKind::Tricks => {
                if !exists {
                    self.checkpoint();
                    self.show.tricks.insert(number, crate::show::LjTrick { name: format!("LJTrick {number}"), trick: Default::default() });
                }
                self.trick_editor = Some(number);
            }
            PoolKind::Worlds if exists => {
                let members = self.show.worlds[&number].fixtures.clone();
                self.show.select(&members);
                self.message = Ok(format!("{name}: its fixtures are selected. Store on it to Merge, Overwrite or Remove"));
            }
            PoolKind::Worlds => {
                let ids = self.show.selection.clone();
                if ids.is_empty() {
                    self.message = Err("Select fixtures, then store them as a World".into());
                } else {
                    self.checkpoint();
                    self.show.worlds.insert(number, crate::show::World { name: format!("World {number}"), fixtures: ids });
                    self.message = Ok(format!("Stored {name}"));
                }
            }
            PoolKind::Actions => {
                if !exists {
                    self.checkpoint();
                    self.show.actions.insert(number, crate::show::ActionMacro { name: format!("Action {number}"), lines: Vec::new() });
                }
                self.action_editor = Some(number);
            }
        }
    }

    pub(super) fn finish_edit(&mut self, update: bool) {
        let Some(editing) = self.editing.take() else { return };
        let name = format!("{} {}", pool_name(editing.kind), editing.number);
        if !update {
            if editing.kind == PoolKind::Effects
                && let Some(original) = self.effect_original.clone()
                && let Some(effect) = self.show.effect_mut(editing.number as u32)
            {
                *effect = original;
            }
            self.message = Ok(format!("{name} left as it was"));
            self.controls_open = None;
            return;
        }
        self.checkpoint();
        let done = match editing.kind {
            PoolKind::Preset(attribute) => match &editing.draft {
                Some(draft) => self.show.store_universal(attribute, editing.number, draft),
                None => self.show.store(attribute, editing.number),
            },
            PoolKind::Groups => {
                let fixtures = self.show.selection.clone();
                if let Some(group) = self.show.pool_groups.get_mut(&(editing.number as u32)) {
                    group.fixtures = fixtures;
                }
                true
            }
            PoolKind::Effects => {
                self.effect_original = self.show.effect(editing.number as u32).cloned();
                true
            }
            _ => false,
        };
        self.controls_open = None;
        self.message = if done { Ok(format!("{name} updated")) } else { Err(format!("Nothing to store in {name}: set some values first")) };
    }

    pub(super) fn edit_bar(&mut self, ctx: &egui::Context) {
        let Some(editing) = self.editing.clone() else {
            self.edit_bar_rect = Rect::NOTHING;
            return;
        };
        let name = format!("{} {}", pool_name(editing.kind), editing.number);
        let mut update = false;
        let mut cancel = false;
        let bar = egui::Area::new(Id::unique("edit-bar")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -50.0)).show(ctx, |ui| {
            egui::Frame::new().fill(PANEL()).stroke(egui::Stroke::new(2.0, RED)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("EDIT").strong().size(16.0).color(RED));
                    let kind = match (&editing.kind, &editing.draft) {
                        (PoolKind::Preset(_), Some(_)) => " · universal",
                        (PoolKind::Preset(_), None) => " · selective",
                        _ => "",
                    };
                    ui.label(RichText::new(format!("{name}{kind}")).size(15.0).color(TEXT()));
                    if ui.add(egui::Button::new(RichText::new("Update").size(15.0).strong().color(TEXT())).fill(RED).min_size(vec2(100.0, 40.0))).clicked() {
                        update = true;
                    }
                    if ui.add(egui::Button::new(RichText::new("Cancel").size(15.0)).fill(PANEL2()).min_size(vec2(90.0, 40.0))).clicked() {
                        cancel = true;
                    }
                });
            });
        });
        self.edit_bar_rect = bar.response.rect;
        if update && let Some(editing) = &mut self.editing {
            editing.confirm = true;
        }
        if cancel {
            self.finish_edit(false);
        }
        if !self.editing.as_ref().is_some_and(|e| e.confirm) {
            return;
        }
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("edit-confirm")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(format!("Update {name}?")).size(18.0).strong());
            ui.label(RichText::new("The changes you made replace what it had.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Update").size(16.0).color(TEXT())).fill(RED).min_size(vec2(130.0, 50.0))).clicked() {
                    choice = Some(true);
                }
                if ui.add(egui::Button::new(RichText::new("Keep editing").size(16.0).color(INK)).fill(DIM()).min_size(vec2(150.0, 50.0))).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice.or(modal.should_close().then_some(false)) {
            Some(true) => self.finish_edit(true),
            Some(false) => {
                if let Some(editing) = &mut self.editing {
                    editing.confirm = false;
                }
            }
            None => {}
        }
    }
}

use egui::{Align2, Color32, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use super::programmer::Function;
use super::setup::{Entry, Field};
use super::{Action, Console};
use crate::screens::{self, PoolKind};
use crate::show::{DRAFT, POOL_SIZE, Value};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT};

pub(super) fn pool_tint(kind: PoolKind) -> Color32 {
    match kind {
        PoolKind::Preset(attribute) => attribute.tint(),
        PoolKind::Groups => Color32::from_rgb(90, 150, 210),
        PoolKind::Effects | PoolKind::Sequences => GREEN,
        PoolKind::Pages => Color32::from_rgb(170, 160, 110),
        PoolKind::Views => Color32::from_rgb(70, 110, 160),
    }
}

pub(super) fn pool_name(kind: PoolKind) -> &'static str {
    match kind {
        PoolKind::Preset(attribute) => attribute.name(),
        PoolKind::Groups => "Group",
        PoolKind::Effects => "Effect",
        PoolKind::Pages => "Page",
        PoolKind::Sequences => "Sequence",
        PoolKind::Views => "View",
    }
}

struct Slot {
    name: String,
    swatch: Option<Color32>,
    lit: bool,
}

impl Console {
    fn slot(&self, kind: PoolKind, number: u16) -> Option<Slot> {
        match kind {
            PoolKind::Preset(attribute) => self.show.pool(attribute).presets.get(&number).map(|preset| Slot {
                name: preset.name.clone(),
                swatch: match &preset.value {
                    Value::Colour(colour) => Some(colour.rgb),
                    Value::All { colour, .. } => Some(colour.rgb),
                    _ => None,
                },
                lit: false,
            }),
            PoolKind::Groups => self.show.groups.iter().find(|g| g.id == number as u32).map(|g| Slot { name: g.name.clone(), swatch: None, lit: false }),
            PoolKind::Effects => self.show.effect(number as u32).map(|e| Slot { name: e.name.clone(), swatch: None, lit: e.running() }),
            PoolKind::Views => self.show.views.get(&number).map(|v| Slot { name: v.name.clone(), swatch: None, lit: v.camera == self.camera }),
            PoolKind::Pages => self.pages.get(&number).map(|p| Slot { name: p.name.clone(), swatch: None, lit: number == self.page }),
            PoolKind::Sequences => self.show.sequences.get(&(number as u32)).map(|s| Slot {
                name: s.name.clone(),
                swatch: None,
                lit: self.pages.iter().any(|(page, p)| {
                    p.executors.iter().any(|(index, e)| e.assignment == crate::playback::Assignment::Sequence(number as u32) && self.exec_state(*page, *index).shown())
                }),
            }),
        }
    }

    pub(super) fn pool_count(&self, kind: PoolKind) -> usize {
        match kind {
            PoolKind::Preset(attribute) => self.show.pool(attribute).presets.len(),
            PoolKind::Groups => self.show.groups.len(),
            PoolKind::Effects => self.show.effects.iter().filter(|e| e.id != DRAFT).count(),
            PoolKind::Views => self.show.views.len(),
            PoolKind::Pages => self.pages.len(),
            PoolKind::Sequences => self.show.sequences.len(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn pool(&self, ui: &mut Ui, id: Id, rect: Rect, cell: Vec2, panel: &screens::Panel, kind: PoolKind, actions: &mut Vec<Action>) -> Response {
        let body = ui.interact(rect, id.with("scroll"), Sense::drag());
        let a = panel.area;
        let tint = pool_tint(kind);
        let painter = ui.painter();
        painter.rect(rect, 6.0, PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let first = panel.scroll as u32 * a.w as u32;
        let visible = a.w as u32 * a.h as u32;
        for k in 0..visible {
            let slot = Rect::from_min_size(rect.min + vec2((k % a.w as u32) as f32 * cell.x, (k / a.w as u32) as f32 * cell.y), cell).shrink(3.0);
            let compact = slot.height() < 46.0;
            if k == 0 {
                painter.rect_filled(slot, 4.0, tint);
                let title = match kind {
                    PoolKind::Preset(attribute) => attribute.name(),
                    PoolKind::Groups => "Groups",
                    PoolKind::Effects => "Effects",
                    PoolKind::Pages => "Pages",
                    PoolKind::Sequences => "Sequences",
                    PoolKind::Views => "Views",
                };
                painter.text(slot.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, title, FontId::proportional(if compact { 11.0 } else { 13.0 }), Color32::BLACK);
                let last = (first + visible - 1).min(POOL_SIZE as u32);
                painter.text(slot.left_bottom() + vec2(6.0, -4.0), Align2::LEFT_BOTTOM, format!("{}–{last}", first + 1), FontId::monospace(9.0), Color32::from_black_alpha(170));
                if !compact {
                    painter.text(slot.right_top() + vec2(-6.0, 5.0), Align2::RIGHT_TOP, self.pool_count(kind).to_string(), FontId::monospace(10.0), Color32::from_black_alpha(170));
                }
                continue;
            }
            let number = first + k;
            if number > POOL_SIZE as u32 {
                continue;
            }
            let number = number as u16;
            let response = ui.interact(slot, id.with(("slot", number)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {number}", pool_name(kind))));
            let pressed = response.hovered() || response.is_pointer_button_down_on() || self.function_source == Some((kind, number));
            match self.slot(kind, number) {
                Some(content) => {
                    let fill = if content.lit { tint.gamma_multiply(0.35) } else if pressed { PANEL3 } else { PANEL2 };
                    let stroke = if content.lit { Stroke::new(2.0, tint) } else { Stroke::new(1.0, if pressed { ACCENT } else { LINE }) };
                    painter.rect(slot, 4.0, fill, stroke, StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM);
                    match content.swatch {
                        Some(colour) if !compact => {
                            let swatch = Rect::from_min_max(slot.left_top() + vec2(6.0, 17.0), slot.right_bottom() - vec2(6.0, 22.0));
                            if swatch.height() > 4.0 {
                                painter.rect(swatch, 3.0, colour, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                            }
                        }
                        Some(colour) => {
                            let dot = Rect::from_min_size(slot.right_top() + vec2(-14.0, 4.0), vec2(10.0, 10.0));
                            painter.rect(dot, 5.0, colour, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                        }
                        None => {
                            painter.rect_filled(Rect::from_min_size(slot.min, vec2(slot.width(), 3.0)), CornerRadius::same(2), tint);
                        }
                    }
                    let name_size = if compact { 11.0 } else { 12.0 };
                    painter.text(slot.left_bottom() + vec2(5.0, -4.0), Align2::LEFT_BOTTOM, &content.name, FontId::proportional(name_size), TEXT);
                }
                None => {
                    let stroke = Stroke::new(1.0, if pressed { ACCENT } else { Color32::from_gray(40) });
                    painter.rect(slot, 4.0, if pressed { PANEL2 } else { BG }, stroke, StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM.gamma_multiply(0.6));
                }
            }
            if response.clicked() {
                actions.push(Action::PoolTap(kind, number));
            }
        }
        body
    }

    fn name_entry(&mut self, field: Field, what: String, generic: String) {
        self.entry = Some(Entry::name(field, format!("Name for {what}"), generic));
    }

    pub(super) fn pool_tap(&mut self, kind: PoolKind, number: u16, now: f64) {
        if self.function.is_some() {
            self.pool_function(kind, number);
            return;
        }
        let exists = self.slot(kind, number).is_some();
        let name = format!("{} {number}", pool_name(kind));
        match kind {
            PoolKind::Preset(attribute) if exists => {
                let preset = self.show.pool(attribute).presets[&number].name.clone();
                let changed = self.show.apply(attribute, number).unwrap_or(0);
                self.message = if changed > 0 {
                    Ok(format!("{name} \"{preset}\" → {changed} fixtures"))
                } else {
                    Err(format!("Select fixtures before using {name}"))
                };
            }
            PoolKind::Preset(attribute) => self.store_preset(attribute, number),
            PoolKind::Groups if exists => {
                let ids = self.show.group_members(number as u32);
                let count = self.show.select(&ids);
                self.message = Ok(format!("{name}: {count} selected"));
            }
            PoolKind::Groups => self.message = Err("Groups are created in Setup → Fixtures".into()),
            PoolKind::Effects if exists && self.effects_open => {
                self.effect_edit = Some(number as u32);
                self.effect_slot = None;
                self.effect_layer = 0;
            }
            PoolKind::Effects if exists => self.message = self.show.toggle_effect(number as u32, now),
            PoolKind::Effects => {
                self.show.discard_draft();
                self.effect_edit = None;
                self.effect_slot = Some(number as u32);
                self.open_effects(true);
                self.message = Ok(format!("Pick an attribute for the new effect in {name}"));
            }
            PoolKind::Views if exists => {
                self.camera = self.show.views[&number].camera;
                self.message = Ok(format!("{name} on the stage view"));
            }
            PoolKind::Views => self.store_view(number),
            PoolKind::Pages => self.go_page(number),
            PoolKind::Sequences if exists => {
                let sequence = &self.show.sequences[&(number as u32)];
                self.message = Ok(format!("{} has {} cues. Use Assign to put it on an executor.", sequence.name, sequence.cues.len()));
            }
            PoolKind::Sequences => self.message = Err("Store cues on an executor to make a sequence".into()),
        }
    }

    fn store_preset(&mut self, attribute: crate::show::Attribute, number: u16) {
        if self.show.store(attribute, number) {
            self.message = Ok(format!("Stored {} {number}", attribute.name()));
            self.name_entry(Field::PresetName(attribute, number), format!("{} {number}", attribute.name()), format!("{} {number}", attribute.name()));
        } else {
            self.message = Err("Select fixtures, then store".into());
        }
    }

    fn store_view(&mut self, number: u16) {
        self.show.store_view(number, self.camera);
        self.message = Ok(format!("Stored View {number}"));
        self.name_entry(Field::ViewName(number), format!("View {number}"), format!("View {number}"));
    }

    pub(super) fn store_effect_into(&mut self, slot: u32) {
        let Some(from) = self.effect_edit else {
            self.message = Err("Open an effect in Effects before storing it".into());
            return;
        };
        if self.show.store_effect(from, slot) {
            self.effect_edit = Some(slot);
            self.effect_slot = None;
            self.message = Ok(format!("Stored Effect {slot}"));
            self.name_entry(Field::EffectName(slot), format!("Effect {slot}"), format!("Effect {slot}"));
        }
    }

    fn pool_function(&mut self, kind: PoolKind, number: u16) {
        let Some(function) = self.function else { return };
        let name = format!("{} {number}", pool_name(kind));
        let exists = self.slot(kind, number).is_some();
        let done = match (function, kind) {
            (Function::Assign, _) if exists => {
                self.function_source = Some((kind, number));
                self.message = Ok(format!("Assign {name}: now tap the executor"));
                false
            }
            (Function::Assign | Function::Edit, _) => {
                self.message = Err(format!("{} works with executors: tap a pool item, then the executor", function.name()));
                false
            }
            (Function::Store, PoolKind::Preset(attribute)) => {
                self.store_preset(attribute, number);
                self.entry.is_some()
            }
            (Function::Store, PoolKind::Effects) => {
                self.store_effect_into(number as u32);
                self.entry.is_some()
            }
            (Function::Store, PoolKind::Views) => {
                self.store_view(number);
                true
            }
            (Function::Store | Function::Move | Function::Copy, PoolKind::Sequences) | (Function::Store, PoolKind::Pages) | (Function::Store | Function::Delete | Function::Move | Function::Copy, PoolKind::Groups) => {
                self.message = Err(format!("{} does not work on {}s yet", function.name(), pool_name(kind)));
                false
            }
            _ if !exists && self.function_source.is_none() => {
                self.message = Err(format!("{name} is empty"));
                false
            }
            (Function::Delete, _) => {
                match kind {
                    PoolKind::Preset(attribute) => {
                        self.show.delete_preset(attribute, number);
                    }
                    PoolKind::Effects => {
                        self.show.remove_effect(number as u32);
                        if self.effect_edit == Some(number as u32) {
                            self.effect_edit = None;
                        }
                    }
                    PoolKind::Views => {
                        self.show.views.remove(&number);
                    }
                    PoolKind::Sequences => {
                        self.show.sequences.remove(&(number as u32));
                    }
                    PoolKind::Pages => {
                        if let Err(error) = self.remove_page(number) {
                            self.message = Err(error);
                            return;
                        }
                    }
                    _ => {}
                }
                self.message = Ok(format!("{name} deleted"));
                true
            }
            (Function::Label, _) => {
                let current = self.slot(kind, number).map(|s| s.name).unwrap_or_default();
                let field = match kind {
                    PoolKind::Preset(attribute) => Field::PresetName(attribute, number),
                    PoolKind::Effects => Field::EffectName(number as u32),
                    PoolKind::Views => Field::ViewName(number),
                    PoolKind::Pages => Field::PageName(number),
                    PoolKind::Sequences => Field::SequenceName(number as u32),
                    _ => Field::GroupName(number as u32),
                };
                self.entry = Some(Entry::letters(field, format!("Name for {name}"), current));
                true
            }
            (Function::Move | Function::Copy, _) => match self.function_source {
                None => {
                    self.function_source = Some((kind, number));
                    self.message = Ok(format!("{} {name}: now tap where it goes", function.name()));
                    false
                }
                Some((from_kind, _)) if from_kind != kind => {
                    self.message = Err(format!("Pick a place in the same {} pool", pool_name(from_kind)));
                    false
                }
                Some((_, from)) if from == number => {
                    self.message = Err("Pick a different place".into());
                    false
                }
                Some((_, from)) => {
                    let moving = function == Function::Move;
                    match kind {
                        PoolKind::Preset(attribute) if moving => self.show.move_preset(attribute, from, number),
                        PoolKind::Preset(attribute) => self.show.copy_preset(attribute, from, number),
                        PoolKind::Effects if moving => self.show.move_effect(from as u32, number as u32),
                        PoolKind::Effects => self.show.copy_effect(from as u32, number as u32),
                        PoolKind::Pages => {
                            self.copy_page(from, number, moving);
                            true
                        }
                        PoolKind::Views => {
                            let view = self.show.views.remove(&from).unwrap();
                            if let Some(previous) = self.show.views.insert(number, view.clone())
                                && moving
                            {
                                self.show.views.insert(from, previous);
                            }
                            if !moving {
                                self.show.views.insert(from, view);
                            }
                            true
                        }
                        _ => false,
                    };
                    let verb = if moving { "moved" } else { "copied" };
                    self.message = Ok(format!("{} {from} {verb} to {number}", pool_name(kind)));
                    true
                }
            },
        };
        if done {
            self.function = None;
            self.function_source = None;
        }
    }
}

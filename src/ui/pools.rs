use egui::{Align2, Color32, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use super::programmer::Function;
use super::setup::{Entry, Field};
use super::{Action, Console, Menu, Target};
use crate::screens::{self, PoolKind};
use crate::show::{Attribute, Drawing, POOL_SIZE, Value};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL2, PANEL3, TEXT};

pub(super) fn pool_title(kind: PoolKind) -> &'static str {
    match kind {
        PoolKind::Preset(attribute) => attribute.name(),
        PoolKind::Groups => "Groups",
        PoolKind::Effects => "Effects",
        PoolKind::Pages => "Pages",
        PoolKind::Sequences => "Sequences",
        PoolKind::Views => "Views",
    }
}

fn colour_field(ui: &mut Ui, colour: Color32) -> Color32 {
    use egui::ecolor::Hsva;
    let mut hsva = Hsva::from(colour);
    let mut touched = false;
    let (square, response) = ui.allocate_exact_size(vec2(330.0, 220.0), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Colour field"));
    let mut mesh = egui::Mesh::default();
    let steps = 24;
    for i in 0..=steps {
        for j in 0..=steps {
            let (s, v) = (i as f32 / steps as f32, 1.0 - j as f32 / steps as f32);
            let at = square.min + vec2(s * square.width(), (1.0 - v) * square.height());
            mesh.colored_vertex(at, Hsva::new(hsva.h, s, v, 1.0).into());
        }
    }
    for i in 0..steps {
        for j in 0..steps {
            let a = (i * (steps + 1) + j) as u32;
            let b = a + steps as u32 + 1;
            mesh.add_triangle(a, b, a + 1);
            mesh.add_triangle(b, b + 1, a + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if let Some(pos) = response.interact_pointer_pos() {
        touched = true;
        hsva.s = ((pos.x - square.left()) / square.width()).clamp(0.0, 1.0);
        hsva.v = 1.0 - ((pos.y - square.top()) / square.height()).clamp(0.0, 1.0);
    }
    let mark = square.min + vec2(hsva.s * square.width(), (1.0 - hsva.v) * square.height());
    ui.painter().circle_stroke(mark, 7.0, Stroke::new(2.0, Color32::WHITE));

    let (bar, response) = ui.allocate_exact_size(vec2(330.0, 30.0), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Hue"));
    let segments = 36;
    for i in 0..segments {
        let x = bar.left() + i as f32 / segments as f32 * bar.width();
        let part = Rect::from_min_size(egui::pos2(x, bar.top()), vec2(bar.width() / segments as f32 + 1.0, bar.height()));
        ui.painter().rect_filled(part, 0.0, Color32::from(Hsva::new(i as f32 / segments as f32, 1.0, 1.0, 1.0)));
    }
    if let Some(pos) = response.interact_pointer_pos() {
        touched = true;
        hsva.h = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 0.999);
    }
    let x = bar.left() + hsva.h * bar.width();
    ui.painter().rect_stroke(Rect::from_center_size(egui::pos2(x, bar.center().y), vec2(6.0, bar.height() + 4.0)), 2.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
    if touched { hsva.into() } else { colour }
}

pub(super) fn ink_for(colour: Color32) -> Color32 {
    let light = 0.299 * colour.r() as f32 + 0.587 * colour.g() as f32 + 0.114 * colour.b() as f32;
    if light > 140.0 { Color32::BLACK } else { Color32::WHITE }
}

pub(super) fn style_key(kind: PoolKind, number: u16) -> String {
    format!("{} {number}", pool_name(kind))
}

pub(super) fn draw_style(painter: &egui::Painter, rect: Rect, drawing: &Drawing) {
    for line in &drawing.lines {
        let points: Vec<egui::Pos2> = line.points.iter().map(|&(x, y)| rect.min + vec2(x * rect.width(), y * rect.height())).collect();
        let colour = Color32::from_rgb(line.colour[0], line.colour[1], line.colour[2]);
        let width = line.width * rect.width() / 100.0;
        if points.len() == 1 {
            painter.circle_filled(points[0], width / 2.0, colour);
        } else {
            painter.add(egui::Shape::line(points, Stroke::new(width.max(1.0), colour)));
        }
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
    pub(super) fn pool_colour(&self, kind: PoolKind) -> Color32 {
        self.show.pool_colours.get(pool_title(kind)).map_or(ACCENT, |c| Color32::from_rgb(c[0], c[1], c[2]))
    }

    pub(super) fn pool_colour_dialog(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.colour_picker else { return };
        let mut colour = self.pool_colour(kind);
        let before = colour;
        let mut close = false;
        let mut reset = false;
        let modal = egui::Modal::new(Id::unique("pool-colour")).show(ctx, |ui| {
            super::steady(ui, "pool-colour", |ui| {
                ui.set_width(360.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{} colour", pool_title(kind))).size(18.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let response = ui.add(egui::Button::new(egui::RichText::new("X").size(18.0)).min_size(vec2(48.0, 44.0)));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                        close = response.clicked();
                    });
                });
                colour = colour_field(ui, colour);
                ui.horizontal_wrapped(|ui| {
                    for (index, preset) in super::history::PALETTE.iter().enumerate() {
                        let swatch = Color32::from_rgb(preset[0], preset[1], preset[2]);
                        let (rect, response) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Swatch {}", index + 1)));
                        ui.painter().rect(rect, 4.0, swatch, Stroke::new(1.0, LINE), StrokeKind::Inside);
                        if response.clicked() {
                            colour = swatch;
                        }
                    }
                });
                if ui.add(egui::Button::new(egui::RichText::new("LJ Buddy yellow").size(15.0)).min_size(vec2(180.0, 44.0))).clicked() {
                    reset = true;
                }
            })
        });
        let key = pool_title(kind).to_string();
        if reset {
            self.show.pool_colours.remove(&key);
        } else if colour != before {
            self.show.pool_colours.insert(key, [colour.r(), colour.g(), colour.b()]);
        }
        if close || modal.should_close() {
            self.colour_picker = None;
        }
    }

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
            PoolKind::Groups => self.show.pool_groups.get(&(number as u32)).map(|g| {
                let members = self.show.group_members(number as u32);
                Slot { name: g.name.clone(), swatch: None, lit: !members.is_empty() && members.iter().all(|id| self.show.is_selected(*id)) }
            }),
            PoolKind::Effects => self.show.effect(number as u32).map(|e| Slot { name: e.name.clone(), swatch: None, lit: e.running() }),
            PoolKind::Views => self.show.views.get(&number).map(|v| Slot { name: v.name.clone(), swatch: None, lit: self.current_view == Some(number) }),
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn pool(&mut self, ui: &mut Ui, id: Id, rect: Rect, cell: Vec2, panel: &screens::Panel, kind: PoolKind, actions: &mut Vec<Action>) -> Response {
        let body = ui.interact(rect, id.with("scroll"), Sense::drag());
        let a = panel.area;
        let tint = self.pool_colour(kind);
        let grid = self.grid();
        let pictures = (cell.x / cell.y - 1.0).abs() < 0.25 || grid.rows as u16 * grid.columns as u16 <= 128;
        let painter = ui.painter().clone();
        painter.rect(rect, 6.0, tint.gamma_multiply(0.28), Stroke::new(2.0, tint), StrokeKind::Inside);
        let first = panel.scroll as u32 * a.w as u32;
        let visible = a.w as u32 * a.h as u32;
        for k in 0..visible {
            let slot = Rect::from_min_size(rect.min + vec2((k % a.w as u32) as f32 * cell.x, (k / a.w as u32) as f32 * cell.y), cell).shrink(3.0);
            let compact = slot.height() < 46.0;
            if k == 0 {
                painter.rect_filled(slot, 4.0, tint);
                painter.text(slot.center(), Align2::CENTER_CENTER, pool_title(kind), FontId::proportional(if compact { 12.0 } else { 14.0 }), ink_for(tint));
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
                    let lit_colour = if kind == PoolKind::Groups { GREEN } else { tint };
                    let fill = if content.lit { lit_colour.gamma_multiply(0.35) } else if pressed { PANEL3 } else { PANEL2 };
                    let stroke = if content.lit { Stroke::new(2.0, lit_colour) } else { Stroke::new(1.0, if pressed { ACCENT } else { LINE }) };
                    painter.rect(slot, 4.0, fill, stroke, StrokeKind::Inside);
                    let style = pictures.then(|| self.show.styles.get(&style_key(kind, number))).flatten();
                    if let Some(drawing) = style {
                        draw_style(&painter.with_clip_rect(slot.shrink(2.0)), slot.shrink(2.0), drawing);
                    }
                    painter.text(slot.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM);
                    match content.swatch {
                        _ if style.is_some() => {}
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
            let target = Target::Slot(kind, number);
            if self.long_press(ui, &response, target) {
                self.slot_hold = Some(target);
            }
            if self.slot_hold == Some(target) {
                if ui.input(|i| i.pointer.any_down()) {
                    let moved = ui.input(|i| match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                        (Some(from), Some(to)) => from.distance(to) > 12.0,
                        _ => false,
                    });
                    if moved {
                        self.slot_hold = None;
                        actions.push(Action::SlotMenu(kind, number, slot));
                    }
                } else {
                    self.slot_hold = None;
                    actions.push(Action::SlotHold(kind, number));
                }
            }
            if response.clicked() {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if response.double_clicked() {
                    actions.push(Action::SlotDouble(kind, number));
                } else {
                    actions.push(Action::PoolTap(kind, number));
                }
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
            PoolKind::Preset(attribute) => {
                self.checkpoint();
                self.store_preset(attribute, number);
            }
            PoolKind::Groups if exists => {
                let mut ids = self.show.selection.clone();
                for id in self.show.group_members(number as u32) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                let count = self.show.select(&ids);
                self.message = Ok(format!("{name} added: {count} selected"));
            }
            PoolKind::Groups => self.message = Err("Select fixtures, press Store and tap here to make a group".into()),
            PoolKind::Effects if exists && self.effects_open => self.open_effect(number as u32),
            PoolKind::Effects if exists => self.message = self.show.toggle_effect(number as u32, now),
            PoolKind::Effects => {
                self.effect_edit = None;
                self.effect_slot = Some(number as u32);
                self.open_effects(true);
                self.message = Ok(format!("Pick an attribute for the new effect in {name}"));
            }
            PoolKind::Views if exists => {
                self.camera = self.show.views[&number].camera;
                self.current_view = Some(number);
                self.stage_edit = false;
                self.message = Ok(format!("{name} on the stage view"));
            }
            PoolKind::Views => {
                self.checkpoint();
                self.store_view(number);
            }
            PoolKind::Pages => self.go_page(number),
            PoolKind::Sequences if exists => {
                let sequence = &self.show.sequences[&(number as u32)];
                self.message = Ok(format!("{} has {} cues. Use Assign to put it on an executor.", sequence.name, sequence.cues.len()));
            }
            PoolKind::Sequences => self.message = Err("Store cues on an executor to make a sequence".into()),
        }
    }

    pub(super) fn slot_hold(&mut self, kind: PoolKind, number: u16) {
        if kind == PoolKind::Groups && self.slot(kind, number).is_some() {
            let members = self.show.group_members(number as u32);
            let rest: Vec<u32> = self.show.selection.iter().copied().filter(|id| !members.contains(id)).collect();
            let count = self.show.select(&rest);
            self.message = Ok(format!("Group {number} left out: {count} selected"));
        }
    }

    pub(super) fn slot_double(&mut self, kind: PoolKind, number: u16) {
        if kind == PoolKind::Groups && self.slot(kind, number).is_some() {
            let count = self.show.select(&self.show.group_members(number as u32));
            self.message = Ok(format!("Only Group {number}: {count} selected"));
        }
    }

    pub(super) fn slot_menu(&mut self, kind: PoolKind, number: u16, anchor: Rect) {
        if self.slot(kind, number).is_none() {
            return;
        }
        if kind == PoolKind::Effects {
            self.open_effects(true);
            self.open_effect(number as u32);
        } else {
            self.menu = Some(Menu { target: Target::Slot(kind, number), anchor });
        }
    }

    pub(super) fn slot_menu_action(&mut self, kind: PoolKind, number: u16, action: &str) {
        let function = match action {
            "Label" => Function::Label,
            "Style" => Function::Style,
            "Delete style" => Function::DeleteStyle,
            _ => Function::Delete,
        };
        self.function = Some(function);
        self.function_source = None;
        self.pool_function(kind, number);
    }

    fn store_preset(&mut self, attribute: Attribute, number: u16) {
        if self.show.store(attribute, number) {
            self.message = Ok(format!("Stored {} {number}", attribute.name()));
            self.name_entry(Field::PresetName(attribute, number), format!("{} {number}", attribute.name()), format!("{} {number}", attribute.name()));
        } else {
            self.message = Err("Select fixtures, then store".into());
        }
    }

    fn store_view(&mut self, number: u16) {
        let new = !self.show.views.contains_key(&number);
        self.show.store_view(number, self.camera);
        self.current_view = Some(number);
        if !new {
            self.message = Ok(format!("{} fixtures added to View {number}", self.show.selection.len()));
            return;
        }
        self.message = Ok(format!("Stored View {number}"));
        self.name_entry(Field::ViewName(number), format!("View {number}"), format!("View {number}"));
    }

    pub(super) fn store_effect_into(&mut self, slot: u32) {
        let Some(from) = self.effect_edit else {
            self.message = Err("Open an effect in Effects before storing it".into());
            return;
        };
        self.checkpoint();
        if self.show.store_effect(from, slot) {
            self.effect_edit = Some(slot);
            self.effect_original = self.show.effect(slot).cloned();
            self.effect_slot = None;
            self.message = Ok(format!("Stored Effect {slot}"));
            self.name_entry(Field::EffectName(slot), format!("Effect {slot}"), format!("Effect {slot}"));
        }
    }

    pub(super) fn pool_function(&mut self, kind: PoolKind, number: u16) {
        let Some(function) = self.function else { return };
        let name = format!("{} {number}", pool_name(kind));
        let exists = self.slot(kind, number).is_some();
        if matches!(function, Function::Store | Function::Delete | Function::Label | Function::Style | Function::DeleteStyle)
            || (matches!(function, Function::Move | Function::Copy) && self.function_source.is_some())
        {
            self.checkpoint();
        }
        let done = match (function, kind) {
            (Function::Style, _) if exists => {
                self.style_editor = Some((kind, number));
                true
            }
            (Function::DeleteStyle, _) => {
                let removed = self.show.styles.remove(&style_key(kind, number)).is_some();
                self.message = if removed { Ok(format!("Style removed from {name}")) } else { Err(format!("{name} has no style")) };
                removed
            }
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
            (Function::Store, PoolKind::Groups) => {
                let stored = self.show.store_group(number as u32, self.show.selection.clone());
                if stored {
                    self.message = Ok(format!("Stored {name} with {} fixtures", self.show.selection.len()));
                    self.name_entry(Field::PoolGroupName(number as u32), name.clone(), self.show.pool_groups[&(number as u32)].name.clone());
                } else {
                    self.message = Err("Select fixtures to store a group".into());
                }
                stored
            }
            (Function::Store | Function::Move | Function::Copy, PoolKind::Sequences) | (Function::Store, PoolKind::Pages) => {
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
                    PoolKind::Groups => {
                        self.show.pool_groups.remove(&(number as u32));
                    }
                    PoolKind::Pages => {
                        if let Err(error) = self.remove_page(number) {
                            self.message = Err(error);
                            return;
                        }
                    }
                }
                self.show.styles.remove(&style_key(kind, number));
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
                    PoolKind::Groups => Field::PoolGroupName(number as u32),
                };
                self.entry = Some(Entry::letters(field, format!("Name for {name}"), current));
                true
            }
            (Function::Style, _) => false,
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
                        PoolKind::Groups => {
                            let (from, to) = (from as u32, number as u32);
                            let group = self.show.pool_groups[&from].clone();
                            let previous = self.show.pool_groups.insert(to, group);
                            if moving {
                                match previous {
                                    Some(previous) => self.show.pool_groups.insert(from, previous),
                                    None => self.show.pool_groups.remove(&from),
                                };
                            }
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
            if self.line.starts_with("Store") {
                self.line.clear();
            }
        }
    }
}

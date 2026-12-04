use egui::{Align2, Color32, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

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
        PoolKind::Actions => "Actions",
    }
}

fn colour_field(ui: &mut Ui, colour: Color32) -> Color32 {
    colour_field_sized(ui, colour, 260.0)
}

pub(super) fn colour_field_sized(ui: &mut Ui, colour: Color32, side: f32) -> Color32 {
    use egui::ecolor::Hsva;
    let mut hsva = Hsva::from(colour);
    let mut touched = false;
    let (square, response) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Colour field"));
    let mut mesh = egui::Mesh::default();
    let steps = 24;
    for i in 0..=steps {
        for j in 0..=steps {
            let (s, v) = (i as f32 / steps as f32, 1.0 - j as f32 / steps as f32);
            mesh.colored_vertex(square.min + vec2(s * square.width(), (1.0 - v) * square.height()), Hsva::new(hsva.h, s, v, 1.0).into());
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
    ui.painter().circle_stroke(square.min + vec2(hsva.s * square.width(), (1.0 - hsva.v) * square.height()), 7.0, Stroke::new(2.0, Color32::WHITE));

    let (bar, response) = ui.allocate_exact_size(vec2(32.0, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Hue"));
    let segments = 36;
    for i in 0..segments {
        let y = bar.top() + i as f32 / segments as f32 * bar.height();
        let part = Rect::from_min_size(egui::pos2(bar.left(), y), vec2(bar.width(), bar.height() / segments as f32 + 1.0));
        ui.painter().rect_filled(part, 0.0, Color32::from(Hsva::new(i as f32 / segments as f32, 1.0, 1.0, 1.0)));
    }
    if let Some(pos) = response.interact_pointer_pos() {
        touched = true;
        hsva.h = ((pos.y - bar.top()) / bar.height()).clamp(0.0, 0.999);
    }
    let y = bar.top() + hsva.h * bar.height();
    ui.painter().rect_stroke(Rect::from_center_size(egui::pos2(bar.center().x, y), vec2(bar.width() + 4.0, 6.0)), 2.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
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
        PoolKind::Actions => "Action",
    }
}

pub(super) struct Slot {
    name: String,
    swatch: Option<Color32>,
    lit: bool,
    links: Vec<u32>,
    applied: bool,
    badge: Option<(bool, usize)>,
    relative: Option<bool>,
}

impl Slot {
    fn plain(name: String, lit: bool) -> Self {
        Self { name, swatch: None, lit, links: Vec::new(), applied: false, badge: None, relative: None }
    }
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
                ui.set_width(440.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(pool_title(kind)).size(18.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = super::close_x(ui));
                });
                ui.horizontal_top(|ui| {
                    colour = colour_field(ui, colour);
                    ui.vertical(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Default").size(14.0)).min_size(vec2(108.0, 40.0))).clicked() {
                            reset = true;
                        }
                        egui::Grid::new("pool-swatches").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                            for (index, preset) in super::history::PALETTE.iter().enumerate() {
                                let swatch = Color32::from_rgb(preset[0], preset[1], preset[2]);
                                let (rect, response) = ui.allocate_exact_size(vec2(51.0, 44.0), Sense::click());
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Swatch {}", index + 1)));
                                ui.painter().rect(rect, 4.0, swatch, Stroke::new(if swatch == colour { 2.0 } else { 1.0 }, if swatch == colour { Color32::WHITE } else { LINE }), StrokeKind::Inside);
                                if response.clicked() {
                                    colour = swatch;
                                }
                                if index % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                });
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

    pub(super) fn slot(&self, kind: PoolKind, number: u16) -> Option<Slot> {
        match kind {
            PoolKind::Preset(attribute) => self.show.pool(attribute).presets.get(&number).map(|preset| Slot {
                name: preset.name.clone(),
                swatch: match &preset.value {
                    Value::Colour(colour) => Some(colour.rgb),
                    Value::All { colour, .. } => Some(colour.rgb),
                    _ => None,
                },
                lit: false,
                links: preset.fixtures.clone(),
                applied: self.show.preset_count(attribute, number) > 0,
                badge: Some((!preset.universal(), self.show.preset_count(attribute, number))),
                relative: None,
            }),
            PoolKind::Groups => self.show.pool_groups.get(&(number as u32)).map(|g| Slot { links: g.fixtures.clone(), ..Slot::plain(g.name.clone(), false) }),
            PoolKind::Effects => self.show.effect(number as u32).map(|e| {
                let links = if e.scope == crate::effects::Scope::Selective { e.fixtures.clone() } else { Vec::new() };
                let active = e.run.as_ref().filter(|r| r.released.is_none()).map_or(0, |r| r.fixtures.len());
                Slot { links, badge: Some((e.scope == crate::effects::Scope::Selective, active)), relative: Some(e.relative), ..Slot::plain(e.name.clone(), e.running()) }
            }),
            PoolKind::Views => self.show.views.get(&number).map(|v| Slot { links: v.fixtures.keys().copied().collect(), ..Slot::plain(v.name.clone(), self.current_view == Some(number)) }),
            PoolKind::Pages => self.pages.get(&number).map(|p| Slot::plain(p.name.clone(), number == self.page)),
            PoolKind::Actions => self.show.actions.get(&number).map(|a| Slot::plain(a.name.clone(), false)),
            PoolKind::Sequences => self.show.sequences.get(&(number as u32)).map(|s| {
                let mut links: Vec<u32> = s.cues.iter().flat_map(|c| c.values.keys().copied()).collect();
                links.sort_unstable();
                links.dedup();
                let lit = self.pages.iter().any(|(page, p)| {
                    p.executors.iter().any(|(index, e)| e.assignment == crate::playback::Assignment::Sequence(number as u32) && self.exec_state(*page, *index).shown())
                });
                Slot { links, ..Slot::plain(s.name.clone(), lit) }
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
            let inner = rect.shrink(2.0);
            let size = vec2(inner.width() / a.w as f32, inner.height() / a.h as f32);
            let slot = Rect::from_min_size(inner.min + vec2((k % a.w as u32) as f32 * size.x, (k / a.w as u32) as f32 * size.y), size).shrink(2.0);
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
                    let existing: Vec<u32> = content.links.iter().copied().filter(|id| self.show.fixture(*id).is_some()).collect();
                    let orphan = !content.links.is_empty() && existing.is_empty();
                    let fill = if content.lit { tint.gamma_multiply(0.35) } else if pressed { PANEL3 } else { PANEL2 };
                    let stroke = if content.lit { Stroke::new(2.0, tint) } else { Stroke::new(1.0, if pressed { ACCENT } else { LINE }) };
                    painter.rect(slot, 4.0, if orphan { BG } else { fill }, stroke, StrokeKind::Inside);
                    if !existing.is_empty() || content.applied {
                        let selected = existing.iter().filter(|id| self.show.is_selected(**id)).count();
                        let status = if content.applied {
                            GREEN
                        } else if selected > 0 {
                            Color32::from_rgb(255, 214, 60)
                        } else {
                            Color32::from_gray(80)
                        };
                        let bar = Rect::from_min_size(slot.min + vec2(4.0, 2.0), vec2(slot.width() - 8.0, 3.0));
                        painter.rect_filled(bar, 1.0, status);
                    }
                    let dim = if orphan { 0.35 } else { 1.0 };
                    let style = pictures.then(|| self.show.styles.get(&style_key(kind, number))).flatten();
                    if let Some(drawing) = style {
                        draw_style(&painter.with_clip_rect(slot.shrink(2.0)), slot.shrink(2.0), drawing);
                    }
                    painter.text(slot.left_top() + vec2(5.0, 6.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM);
                    if self.editing.as_ref().is_some_and(|e| e.kind == kind && e.number == number) {
                        painter.text(slot.right_bottom() + vec2(-5.0, -4.0), Align2::RIGHT_BOTTOM, "Edit", FontId::proportional(12.0), crate::theme::RED);
                    }
                    if let Some((selective, active)) = content.badge {
                        let corner = slot.right_top() + vec2(-6.0, 6.0);
                        painter.text(corner, Align2::RIGHT_TOP, if selective { "S" } else { "U" }, FontId::monospace(11.0), TEXT);
                        let mut left = corner + vec2(-14.0, 0.0);
                        if let Some(relative) = content.relative {
                            painter.text(left, Align2::RIGHT_TOP, if relative { "R" } else { "A" }, FontId::monospace(11.0), ACCENT);
                            left += vec2(-12.0, 0.0);
                        }
                        if active > 0 {
                            painter.text(left, Align2::RIGHT_TOP, active.to_string(), FontId::monospace(11.0), Color32::from_rgb(0, 230, 255));
                        }
                    }
                    match content.swatch.map(|c| c.gamma_multiply(dim)) {
                        _ if style.is_some() => {}
                        Some(colour) if !compact => {
                            let swatch = Rect::from_min_max(slot.left_top() + vec2(6.0, 17.0), slot.right_bottom() - vec2(6.0, 22.0));
                            if swatch.height() > 4.0 {
                                painter.rect(swatch, 3.0, colour, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                            }
                        }
                        _ => {}
                    }
                    let name_size = if compact { 11.0 } else { 12.0 };
                    painter.text(slot.left_bottom() + vec2(5.0, -4.0), Align2::LEFT_BOTTOM, &content.name, FontId::proportional(name_size), TEXT.gamma_multiply(dim));
                }
                None => {
                    let stroke = Stroke::new(1.0, if pressed { ACCENT } else { Color32::from_gray(40) });
                    painter.rect(slot, 4.0, if pressed { PANEL2 } else { BG }, stroke, StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM.gamma_multiply(0.6));
                }
            }
            if !self.global_locked() && self.show.locks.contains_key(&format!("{}/{number}", super::locks::pool_key(kind))) {
                super::locks::lock_icon(&painter, slot.right_bottom() + vec2(-9.0, -9.0), 11.0, super::locks::LOCK);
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
            if response.secondary_clicked() {
                actions.push(Action::SlotHold(kind, number));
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

    pub(super) fn pool_tap(&mut self, kind: PoolKind, number: u16, now: f64) {
        if self.function.is_some() {
            self.pool_function(kind, number);
            return;
        }
        let exists = self.slot(kind, number).is_some();
        let name = format!("{} {number}", pool_name(kind));
        match kind {
            PoolKind::Preset(attribute) if exists => {
                let stored = &self.show.pool(attribute).presets[&number];
                let preset = stored.name.clone();
                let links: Vec<u32> = stored.fixtures.iter().copied().filter(|id| self.show.fixture(*id).is_some()).collect();
                if links.is_empty() && !stored.fixtures.is_empty() {
                    self.message = Err(format!("{name} is inactive: its fixtures are gone"));
                    return;
                }
                if links.iter().any(|id| !self.show.is_selected(*id)) {
                    self.show.reselect();
                let mut ids = self.show.selection.clone();
                    for id in links {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                    let count = self.show.select(&ids);
                    self.message = Ok(format!("{name} \"{preset}\": {count} selected. Tap again to apply"));
                    return;
                }
                let changed = self.show.apply(attribute, number).unwrap_or(0);
                self.message = if changed > 0 {
                    Ok(format!("{name} \"{preset}\" → {changed} fixtures"))
                } else {
                    Err(format!("Select fixtures before using {name}"))
                };
            }
            PoolKind::Groups if exists => {
                self.show.reselect();
                let mut ids = self.show.selection.clone();
                for id in self.show.group_members(number as u32) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                let count = self.show.select(&ids);
                self.message = Ok(format!("{name} added: {count} selected"));
            }
            PoolKind::Effects if exists => self.effect_tap(number as u32, now),
            PoolKind::Views if exists => {
                self.camera = self.show.views[&number].camera;
                self.current_view = Some(number);
                self.stage_edit = false;
                self.message = Ok(format!("{name} on the stage view"));
            }
            PoolKind::Pages if exists => self.go_page(number),
            PoolKind::Actions if exists => self.run_action_macro(number),
            PoolKind::Sequences if exists => {
                let sequence = &self.show.sequences[&(number as u32)];
                self.message = Ok(format!("{} has {} cues. Use Assign to put it on an executor.", sequence.name, sequence.cues.len()));
            }
            _ => self.message = Ok(format!("{name} is empty: right click or hold to create it")),
        }
    }

    pub(super) fn slot_hold(&mut self, kind: PoolKind, number: u16) {
        self.slot_edit(kind, number);
    }

    pub(super) fn slot_double(&mut self, kind: PoolKind, number: u16) {
        if kind == PoolKind::Groups && self.slot(kind, number).is_some() {
            let count = self.show.select(&self.show.group_members(number as u32));
            self.message = Ok(format!("Only Group {number}: {count} selected"));
        } else {
            self.pool_tap(kind, number, self.now);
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

    fn store_preset(&mut self, attribute: Attribute, number: u16) -> bool {
        let stored = self.show.store(attribute, number);
        self.message = if stored { Ok(format!("Stored {} {number}", attribute.name())) } else { Err("Select fixtures, then store".into()) };
        stored
    }

    pub(super) fn store_view(&mut self, number: u16) {
        let new = !self.show.views.contains_key(&number);
        self.show.store_view(number, self.camera);
        self.current_view = Some(number);
        let count = self.show.views[&number].fixtures.len();
        self.message = Ok(if new { format!("Stored View {number} with {count} fixtures") } else { format!("View {number} camera updated: use Assign Fixture … View {number} to add fixtures") });
    }

    pub(super) fn store_effect_into(&mut self, slot: u32) -> bool {
        let Some(from) = self.effect_edit else {
            self.message = Err("Open an effect in Effects before storing it".into());
            return false;
        };
        if from != slot && self.show.effect(slot).is_some() {
            self.effect_store_choice = Some(slot);
            return false;
        }
        self.store_effect_as(from, slot, false)
    }

    fn store_effect_as(&mut self, from: u32, slot: u32, merge: bool) -> bool {
        self.checkpoint();
        let stored = if merge { self.show.merge_effect(from, slot) } else { self.show.store_effect(from, slot) };
        if stored {
            self.effect_edit = Some(slot);
            self.effect_original = self.show.effect(slot).cloned();
            self.effect_slot = None;
            self.message = Ok(format!("{} Effect {slot}", if merge { "Merged into" } else { "Stored" }));
        }
        stored
    }

    pub(super) fn effect_overwrite_dialog(&mut self, ctx: &egui::Context) {
        let Some(slot) = self.effect_store_choice else { return };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("effect-store-choice")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Effect {slot} already exists")).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::close_x(ui) {
                        choice = Some("Cancel");
                    }
                });
            });
            ui.label(egui::RichText::new("Overwrite replaces it, Merge adds the new layers and fixtures to it.").color(DIM));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for option in ["Overwrite", "Merge", "Cancel"] {
                    let fill = if option == "Cancel" { PANEL2 } else { crate::theme::RED };
                    if ui.add(egui::Button::new(egui::RichText::new(option).size(16.0).color(TEXT)).fill(fill).min_size(vec2(126.0, 52.0))).clicked() {
                        choice = Some(option);
                    }
                }
            });
        });
        let Some(choice) = choice.or(modal.should_close().then_some("Cancel")) else { return };
        self.effect_store_choice = None;
        self.function = None;
        let Some(from) = self.effect_edit else { return };
        match choice {
            "Overwrite" => {
                self.store_effect_as(from, slot, false);
            }
            "Merge" => {
                self.store_effect_as(from, slot, true);
            }
            _ => self.message = Ok("Store cancelled".into()),
        }
    }

    pub(super) fn effect_tap(&mut self, id: u32, now: f64) {
        let Some(effect) = self.show.effect(id) else { return };
        let name = effect.name.clone();
        if effect.running() {
            self.message = Ok(format!("{name} is running: use Off to stop it"));
            return;
        }
        let targets = if effect.scope == crate::effects::Scope::Selective {
            let fixtures: Vec<u32> = effect.fixtures.iter().copied().filter(|f| self.show.fixture(*f).is_some()).collect();
            if self.show.selection.is_empty() || self.show.selection.iter().any(|f| !fixtures.contains(f)) {
                let count = self.show.select(&fixtures);
                self.message = Ok(format!("{name}: {count} fixtures selected. Tap again to run it"));
                return;
            }
            self.show.selection.clone()
        } else {
            if self.show.selection.is_empty() {
                self.message = Err(format!("Select fixtures to run {name}"));
                return;
            }
            self.show.selection.clone()
        };
        self.message = self.show.start_effect_on(id, targets, now).map(|count| format!("{name} running on {count} fixtures"));
    }

    pub(super) fn pool_function(&mut self, kind: PoolKind, number: u16) {
        let Some(function) = self.function else { return };
        let name = format!("{} {number}", pool_name(kind));
        if self.lock_function().is_some() {
            self.lock_tap(vec![format!("{}/{number}", super::locks::pool_key(kind))]);
            return;
        }
        if matches!(function, Function::Store | Function::Delete | Function::Label | Function::Style | Function::DeleteStyle | Function::Move | Function::Copy) && self.refuse(self.slot_locked(kind, number), name.clone()) {
            self.function = None;
            self.function_source = None;
            return;
        }
        let exists = self.slot(kind, number).is_some();
        if matches!(function, Function::Store | Function::Delete | Function::Label | Function::Style | Function::DeleteStyle)
            || (matches!(function, Function::Move | Function::Copy) && self.function_source.is_some())
        {
            self.checkpoint();
        }
        let done = match (function, kind) {
            (Function::Lock | Function::Unlock | Function::LockPass, _) => false,
            (Function::On | Function::Off, PoolKind::Effects) if exists => {
                let id = number as u32;
                let now = self.now;
                if function == Function::Off {
                    self.show.stop_effect(id, now);
                    self.message = Ok(format!("{name} off"));
                } else if !self.show.effect(id).is_some_and(|e| e.running()) {
                    self.effect_tap(id, now);
                }
                true
            }
            (Function::On | Function::Off, _) => {
                self.message = Err(format!("{} works on effects and executors", function.name()));
                false
            }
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
            (Function::Store, PoolKind::Preset(attribute)) => self.store_preset(attribute, number),
            (Function::Store, PoolKind::Effects) => {
                let stored = self.store_effect_into(number as u32);
                stored || self.effect_store_choice.is_some()
            }
            (Function::Store, PoolKind::Views) => {
                self.store_view(number);
                true
            }
            (Function::Store, PoolKind::Groups) => {
                let stored = self.show.store_group(number as u32, self.show.selection.clone());
                if stored {
                    self.message = Ok(format!("Stored {name} with {} fixtures", self.show.selection.len()));
                } else {
                    self.message = Err("Select fixtures to store a group".into());
                }
                stored
            }
            (Function::Store | Function::Move | Function::Copy, PoolKind::Sequences) | (Function::Store, PoolKind::Pages | PoolKind::Actions) => {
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
                    PoolKind::Actions => {
                        self.show.actions.remove(&number);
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
                self.free_executors(kind, number);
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
                    PoolKind::Actions => Field::ActionName(number),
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
                        PoolKind::Actions => {
                            let action = self.show.actions[&from].clone();
                            let previous = self.show.actions.insert(number, action);
                            if moving {
                                match previous {
                                    Some(previous) => self.show.actions.insert(from, previous),
                                    None => self.show.actions.remove(&from),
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

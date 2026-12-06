use egui::{Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::setup::{Entry, Field};
use super::{Console, Menu, Target};
use crate::effects::{CustomForm, Effect, Form, Layer, Path, Phasing, Point, Range, Scope, Target as EffectTarget, scale, unscale};
use crate::show::{Attribute, DRAFT};
use crate::theme::{BG, DIM, LINE, PANEL, PANEL2, PANEL3, PINK, RED, TEXT};

pub(super) const EFFECTS_WIDTH: f32 = 900.0;
const GRAPH_HEIGHT: f32 = 300.0;
const PARAM_WIDTH: f32 = (EFFECTS_WIDTH - 2.0 * 18.0 - 7.0 * 8.0) / 8.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum PadDrag {
    Point(usize),
    Center(egui::Vec2),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum EffectParam {
    Softness,
    Speed,
    Width,
    Size,
    Duty,
    Phase,
    High,
    Low,
    Attack,
    Release,
}

impl EffectParam {
    pub(super) fn name(self) -> &'static str {
        match self {
            EffectParam::Softness => "Softness",
            EffectParam::Speed => "Speed",
            EffectParam::Width => "Width",
            EffectParam::Size => "Size",
            EffectParam::Duty => "Duty",
            EffectParam::Phase => "Phase",
            EffectParam::High => "High",
            EffectParam::Low => "Low",
            EffectParam::Attack => "Attack",
            EffectParam::Release => "Release",
        }
    }

    fn unit(self) -> &'static str {
        match self {
            EffectParam::Speed => " BPM",
            EffectParam::Phase => "°",
            EffectParam::Attack | EffectParam::Release => " ms",
            EffectParam::Width | EffectParam::Duty | EffectParam::Size | EffectParam::Softness => "%",
            EffectParam::High | EffectParam::Low => "",
        }
    }

    fn limits(self) -> (f32, f32) {
        match self {
            EffectParam::Speed => (0.0, 600.0),
            EffectParam::Phase => (-3600.0, 3600.0),
            EffectParam::Attack | EffectParam::Release => (0.0, 60000.0),
            EffectParam::Width => (1.0, 100.0),
            EffectParam::Softness => (0.0, 100.0),
            EffectParam::Size => (0.0, 200.0),
            EffectParam::High | EffectParam::Low => (-100.0, 100.0),
            EffectParam::Duty => (1.0, 99.0),
        }
    }

    fn step(self) -> f32 {
        match self {
            EffectParam::Phase => 5.0,
            EffectParam::Attack | EffectParam::Release => 10.0,
            _ => 1.0,
        }
    }

    fn slot(self, layer: &mut Layer) -> &mut Range {
        match self {
            EffectParam::Softness => &mut layer.softness,
            EffectParam::Speed => &mut layer.speed,
            EffectParam::Width => &mut layer.width,
            EffectParam::Size => &mut layer.size,
            EffectParam::Duty => &mut layer.duty,
            EffectParam::Phase => &mut layer.phase,
            EffectParam::High => &mut layer.high,
            EffectParam::Low => &mut layer.low,
            EffectParam::Attack => &mut layer.attack,
            EffectParam::Release => &mut layer.release,
        }
    }

    fn get(self, layer: &Layer) -> Range {
        *self.slot(&mut layer.clone())
    }

    pub(super) fn set(self, layer: &mut Layer, text: &str) -> Result<(), String> {
        let range = Range::parse(text).ok_or_else(|| "Type a number, or two numbers with Thru".to_string())?;
        let (min, max) = self.limits();
        if [range.from, range.to].iter().any(|v| !(min..=max).contains(v)) {
            return Err(format!("{} goes from {min} to {max}", self.name()));
        }
        *self.slot(layer) = range;
        if self == EffectParam::Softness {
            layer.set_softness(range);
        }
        Ok(())
    }

    fn nudge(self, layer: &mut Layer, steps: f32) {
        self.shift(layer, steps * self.step());
    }

    pub(super) fn text(self, layer: &Layer) -> String {
        if self == EffectParam::Softness && layer.custom_softness {
            return "--".into();
        }
        self.get(layer).label(self.unit())
    }

    pub(super) fn shift(self, layer: &mut Layer, amount: f32) {
        let (min, max) = self.limits();
        let slot = self.slot(layer);
        *slot = slot.shift(amount, min, max);
        if self == EffectParam::Softness {
            let softness = layer.softness;
            layer.set_softness(softness);
        }
    }

    fn entry_text(self, layer: &Layer) -> String {
        let range = self.get(layer);
        if range.is_single() { format!("{}", range.from) } else { format!("{} Thru {}", range.from, range.to) }
    }
}

fn groups_for(layer: &Layer) -> Vec<Vec<EffectParam>> {
    use EffectParam::*;
    match layer.target {
        EffectTarget::Position => vec![vec![Speed, Size], vec![Phase], vec![Attack, Release]],
        EffectTarget::ColourMix => vec![vec![Speed, Width, Softness], vec![Phase], vec![Attack, Release]],
        _ if layer.form == Form::Pwm => vec![vec![Speed, Width, Duty], vec![Phase, High, Low], vec![Attack, Release]],
        _ => vec![vec![Speed, Width], vec![Phase, High, Low], vec![Attack, Release]],
    }
}

pub(super) fn graph_plot(rect: Rect) -> Rect {
    Rect::from_min_max(rect.min + vec2(44.0, 14.0), rect.max - vec2(14.0, 24.0))
}

pub(super) fn pad_rect(rect: Rect) -> Rect {
    let side = rect.height() - 20.0;
    Rect::from_center_size(rect.center(), vec2(side, side))
}

fn labeled(response: &Response, label: String) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
}

fn draw_form(painter: &Painter, rect: Rect, form: Form, duty: f32, forms: &[CustomForm], stroke: Stroke) {
    let points: Vec<Pos2> =
        (0..=48).map(|i| i as f32 / 48.0).map(|t| pos2(rect.left() + t * rect.width(), rect.center().y - form.sample(t.min(0.999), duty, forms) / 100.0 * rect.height() / 2.0)).collect();
    painter.add(Shape::line(points, stroke));
}

fn draw_path(painter: &Painter, rect: Rect, path: Path, forms: &[CustomForm], stroke: Stroke) {
    let half = rect.size().min_elem() / 2.0 - stroke.width;
    let samples: Vec<(f32, f32)> = (0..=64).map(|i| path.sample(i as f32 / 64.0, forms)).collect();
    let reach = samples.iter().map(|(x, y)| x.abs().max(y.abs())).fold(1.0, f32::max);
    let points: Vec<Pos2> = samples.iter().map(|&(x, y)| rect.center() + vec2(x, -y) / reach * half).collect();
    painter.add(Shape::line(points, stroke));
}

fn draw_ramp(painter: &Painter, rect: Rect, stops: &[crate::effects::Stop]) {
    let steps = 48;
    for i in 0..steps {
        let x = i as f32 / steps as f32;
        let c = crate::effects::ramp_colour(stops, x);
        let part = Rect::from_min_size(pos2(rect.left() + x * rect.width(), rect.top()), vec2(rect.width() / steps as f32 + 1.0, rect.height()));
        painter.rect_filled(part, crate::theme::round(0.0), Color32::from_rgb(c[0], c[1], c[2]));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum RampDrag {
    Stop(usize),
    Left(usize),
    Right(usize),
}

fn draw_phasing(painter: &Painter, rect: Rect, phasing: Phasing, colour: Color32) {
    let bars = 5;
    let width = rect.width() / bars as f32;
    for i in 0..bars {
        let height = 0.2 + 0.8 * phasing.fraction(i, bars, true);
        let bar = Rect::from_min_max(
            pos2(rect.left() + i as f32 * width + 2.0, rect.bottom() - height * rect.height()),
            pos2(rect.left() + (i + 1) as f32 * width - 2.0, rect.bottom()),
        );
        painter.rect_filled(bar, crate::theme::round(1.0), colour);
    }
}

fn wrap(text: &str, width: usize) -> String {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        if lines.last().unwrap().len() + word.len() > width {
            lines.push(String::new());
        }
        let line = lines.last_mut().unwrap();
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    lines.join("\n")
}

const PLACEHOLDER: u32 = u32::MAX;

fn section_back(ui: &Ui, slot: egui::layers::ShapeIdx, rect: Rect) {
    let shape = egui::epaint::RectShape::new(rect.expand2(vec2(8.0, 5.0)), 8.0, Color32::from_rgb(26, 21, 29), Stroke::new(1.0, PINK.gamma_multiply(0.3)), StrokeKind::Outside);
    ui.painter().set(slot, shape);
}

fn wheel_steps(ui: &Ui) -> f32 {
    ui.input(|i| i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum())
}

impl Console {
    pub(super) fn open_effects(&mut self, open: bool) {
        if open {
            self.controls_open = None;
        }
        let editing = self.editing.as_ref().is_some_and(|e| e.kind == crate::screens::PoolKind::Effects && Some(e.number as u32) == self.effect_edit);
        if !open && !editing && self.effect_edit.is_some_and(|id| id != DRAFT) {
            self.effect_edit = None;
        }
        if open && self.effect_edit.is_none() && self.show.effect(DRAFT).is_some() {
            self.effect_edit = Some(DRAFT);
        }
        self.effects_open = open;
        if open {
            self.programmer_open = false;
            self.pages_open = false;
        }
        self.form_picker = false;
    }

    fn graph_height(&self) -> f32 {
        if self.wheels_open { GRAPH_HEIGHT - 130.0 } else { GRAPH_HEIGHT }
    }

    fn fill_height(&self, ui: &Ui) -> f32 {
        if self.editor_bottom > 0.0 { (self.editor_bottom - ui.cursor().top() - 74.0).max(140.0) } else { self.graph_height() }
    }

    pub(super) fn open_effect(&mut self, id: u32) {
        if self.effect_edit.is_some_and(|current| current != id) && self.effect_dirty() {
            self.effect_switch = Some(id);
            return;
        }
        self.show_effect(id);
    }

    fn show_effect(&mut self, id: u32) {
        self.checkpoint();
        self.effect_edit = Some(id);
        self.effect_original = self.show.effect(id).cloned();
        self.effect_layer = 0;
        self.effect_slot = None;
        self.form_picker = false;
    }

    pub(super) fn effect_dirty(&self) -> bool {
        match self.effect_edit {
            Some(DRAFT) => self.show.effect(DRAFT).is_some(),
            Some(id) => match (self.show.effect(id), &self.effect_original) {
                (Some(e), Some(o)) => e.name != o.name || e.scope != o.scope || e.fixtures != o.fixtures || e.layers != o.layers,
                _ => false,
            },
            None => false,
        }
    }

    pub(super) fn effect_switch_dialog(&mut self, ctx: &egui::Context) {
        let Some(target) = self.effect_switch else { return };
        let current = self.effect_edit;
        let name = current.and_then(|id| self.show.effect(id)).map(|e| e.name.clone()).unwrap_or_default();
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("effect-switch")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Changes not stored").size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::close_x(ui) {
                        choice = Some("Cancel");
                    }
                });
            });
            ui.label(RichText::new(format!("{name} has changes that are not stored. Store them or ignore them?")).color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Store").strong().size(16.0).color(TEXT())).fill(RED).min_size(vec2(130.0, 52.0))).clicked() {
                    choice = Some("Store");
                }
                if ui.add(egui::Button::new(RichText::new("Ignore").size(16.0)).min_size(vec2(130.0, 52.0))).clicked() {
                    choice = Some("Ignore");
                }
                if ui.add(egui::Button::new(RichText::new("Cancel").size(16.0)).min_size(vec2(130.0, 52.0))).clicked() {
                    choice = Some("Cancel");
                }
            });
        });
        let choice = choice.or(modal.should_close().then_some("Cancel"));
        let Some(choice) = choice else { return };
        self.effect_switch = None;
        match (choice, current) {
            ("Store", Some(DRAFT)) => {
                let slot = self.effect_slot.unwrap_or_else(|| (1..).find(|n| self.show.effect(*n).is_none()).unwrap());
                self.store_effect_into(slot);
            }
            ("Ignore", Some(DRAFT)) => self.show.discard_draft(),
            ("Ignore", Some(id)) => {
                if let (Some(original), Some(effect)) = (self.effect_original.clone(), self.show.effect_mut(id)) {
                    effect.name = original.name;
                    effect.scope = original.scope;
                    effect.fixtures = original.fixtures;
                    effect.layers = original.layers;
                }
            }
            _ => {}
        }
        if choice != "Cancel" {
            self.show_effect(target);
        }
    }

    pub(super) fn effects_drawer(&mut self, ctx: &egui::Context) {
        if !self.effects_open {
            return;
        }
        let anchor = self.effects_button;
        let frame = egui::Frame::new()
            .fill(PANEL())
            .stroke(Stroke::new(1.0, PINK))
            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 })
            .inner_margin(egui::Margin::same(12));
        let pivot = pos2(anchor.left() - 6.0, self.drawer_bottom(anchor));
        let area = Self::drawer_area(ctx, "effects-drawer", pivot).show(ctx, |ui| {
            super::unclip(ui);
            frame.show(ui, |ui| super::steady(ui, if self.wheels_open { "effects-compact" } else { "effects" }, |ui| {
                ui.set_width(EFFECTS_WIDTH);
                ui.set_min_height((pivot.y - 104.0).max(200.0));
                self.editor_bottom = pivot.y - 14.0;
                match self.effect_edit.filter(|id| self.show.effect(*id).is_some()) {
                    Some(id) => self.effect_editor(ui, id, 11.0),
                    None => self.effect_editor(ui, PLACEHOLDER, 11.0),
                }
            }));
        });
        let tab = Rect::from_min_max(pos2(anchor.left() - 7.0, anchor.top() + 8.0), pos2(anchor.left(), anchor.bottom()));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("effects-tab"))).rect_filled(tab, crate::theme::round(0.0), PINK);
        let fitted = Self::fit_drawer(ctx, &area.response, pivot);
        self.form_menu(ctx, fitted);
        self.effect_store_dialog(ctx);
    }

    fn attribute_buttons(&self, ui: &mut Ui, used: &[EffectTarget]) -> Option<EffectTarget> {
        let available = self.show.available_targets();
        let mut chosen = None;
        for group in Attribute::ALL.into_iter().filter(|a| *a != Attribute::All) {
            let targets: Vec<EffectTarget> = available.iter().copied().filter(|t| t.group() == group).collect();
            if targets.is_empty() {
                continue;
            }
            ui.horizontal(|ui| {
                ui.add_sized(vec2(90.0, 48.0), egui::Label::new(RichText::new(group.name().to_uppercase()).monospace().color(group.tint())));
                for target in targets {
                    let taken = used.contains(&target);
                    let response = ui.add_enabled(!taken, egui::Button::new(RichText::new(target.name()).size(15.0)).fill(PANEL3()).min_size(vec2(120.0, 48.0)));
                    labeled(&response, format!("Effect {}", target.name()));
                    if response.clicked() {
                        chosen = Some(target);
                    }
                }
            });
        }
        if available.is_empty() {
            ui.label(RichText::new("Add fixtures in Setup first").color(DIM()));
        }
        chosen
    }

    pub(super) fn attribute_dialog(&mut self, ctx: &egui::Context) {
        if !self.attribute_picker {
            return;
        }
        let id = self.effect_edit.filter(|id| self.show.effect(*id).is_some());
        let used: Vec<EffectTarget> = id.and_then(|id| self.show.effect(id)).map(|e| e.layers.iter().map(|l| l.target).collect()).unwrap_or_default();
        let mut chosen = None;
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("effect-attributes")).show(ctx, |ui| super::steady(ui, "effect-attributes", |ui| {
            ui.set_width(880.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Add an attribute").size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    labeled(&response, "Close".into());
                    close = response.clicked();
                });
            });
            chosen = self.attribute_buttons(ui, &used);
        }));
        if let Some(target) = chosen {
            match id.and_then(|id| self.show.effect_mut(id)) {
                Some(effect) => {
                    effect.layers.push(Layer::new(target));
                    self.effect_layer = effect.layers.len() - 1;
                }
                None => {
                    self.show.new_draft(target);
                    self.effect_layer = 0;
                    match self.effect_slot.take() {
                        Some(slot) => {
                            self.checkpoint();
                            self.show.store_effect(DRAFT, slot);
                            self.effect_edit = Some(slot);
                            self.effect_original = self.show.effect(slot).cloned();
                        }
                        None => self.effect_edit = Some(DRAFT),
                    }
                }
            }
            self.attribute_picker = false;
        } else if close || modal.should_close() {
            self.attribute_picker = false;
        }
    }

    pub(super) fn effect_editor_window(&mut self, ui: &mut Ui) {
        self.editor_bottom = ui.max_rect().bottom();
        match self.effect_edit.filter(|id| self.show.effect(*id).is_some()) {
            Some(id) => {
                egui::ScrollArea::horizontal().id_salt("effect-editor-window").auto_shrink([false, false]).show(ui, |ui| self.effect_editor(ui, id, 0.0));
            }
            None => {
                egui::ScrollArea::horizontal().id_salt("effect-editor-window").auto_shrink([false, false]).show(ui, |ui| self.effect_editor(ui, PLACEHOLDER, 0.0));
            }
        }
        self.editor_bottom = 0.0;
    }


    fn plugin_title(&self, ui: &mut Ui) -> (egui::layers::ShapeIdx, Rect) {
        let slot = ui.painter().add(Shape::Noop);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.max_rect().width().max(ui.available_width()), 36.0), Sense::hover());
        (slot, rect)
    }

    fn finish_title(ui: &Ui, (slot, rect): (egui::layers::ShapeIdx, Rect), inert: bool, bleed: f32) {
        let rect = Rect::from_min_max(rect.min - vec2(bleed, bleed), pos2(rect.right().max(ui.min_rect().right()) + bleed, rect.bottom()));
        let painter = ui.painter();
        let mut shapes = vec![
            Shape::rect_filled(rect, CornerRadius { nw: 8, ne: 8, sw: 2, se: 2 }, Color32::from_rgb(34, 18, 30)),
            Shape::rect_filled(Rect::from_min_size(rect.left_bottom() - vec2(0.0, 2.0), vec2(rect.width(), 2.0)), crate::theme::round(0.0), PINK),
        ];
        let mut x = rect.left() + 12.0;
        for (text, colour, size) in [("FX", PINK, 20.0), ("Buddy", TEXT(), 20.0), ("  Editor", DIM(), 15.0)] {
            let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(size), colour);
            let (width, height) = (galley.size().x, galley.size().y);
            shapes.push(Shape::galley(pos2(x, rect.center().y - height / 2.0), galley, colour));
            x += width;
        }
        let note = if inert { "add an attribute to start" } else { "LJ BUDDY" };
        let colour = if inert { PINK } else { DIM() };
        let galley = painter.layout_no_wrap(note.to_string(), FontId::monospace(11.0), colour);
        let at = rect.right_center() - vec2(12.0 + galley.size().x, galley.size().y / 2.0);
        shapes.push(Shape::galley(at, galley, colour));
        painter.set(slot, Shape::Vec(shapes));
    }

    fn effect_editor(&mut self, ui: &mut Ui, id: u32, bleed: f32) {
        let now = ui.input(|i| i.time);
        let stored = self.show.effect(id).cloned();
        let original = stored.clone().unwrap_or_else(|| {
            let mut blank = Effect::new(PLACEHOLDER, EffectTarget::Channel(crate::effects::Channel::Dimmer), Vec::new());
            blank.name = "New effect".into();
            blank.layers.clear();
            blank
        });
        let inert = original.layers.is_empty();
        let title = self.plugin_title(ui);
        if stored.is_some() && self.slot_locked(crate::screens::PoolKind::Effects, id as u16) && !self.global_locked() {
            super::locks::lock_icon(ui.painter(), title.1.right_center() - vec2(110.0, 0.0), 14.0, super::locks::LOCK);
            ui.disable();
        }
        let mut effect = original.clone();
        if inert {
            effect.layers.push(Layer::new(EffectTarget::Channel(crate::effects::Channel::Dimmer)));
        }
        self.effect_layer = self.effect_layer.min(effect.layers.len() - 1);
        let selected = self.effect_layer;
        let mut open_entry = None;
        let preview = match &effect.run {
            Some(run) => run.fixtures.clone(),
            None => self.show.effect_targets(id),
        };

        ui.horizontal(|ui| {
            let name = ui.add(egui::Button::new(RichText::new(&effect.name).size(16.0).strong().color(PINK)).min_size(vec2(200.0, 44.0)));
            labeled(&name, "Effect name".into());
            if name.clicked() && stored.is_some() {
                open_entry = Some(Entry::letters(Field::EffectName(id), "Effect name", effect.name.clone()));
            }
            for (index, layer) in effect.layers.iter().enumerate().filter(|_| !inert) {
                let response = ui.add(egui::Button::selectable(index == selected, RichText::new(layer.target.name()).size(15.0)).min_size(vec2(96.0, 44.0)));
                labeled(&response, format!("Layer {}", layer.target.name()));
                if self.long_press(ui, &response, Target::Layer(index)) || response.secondary_clicked() {
                    self.menu = Some(Menu { target: Target::Layer(index), anchor: response.rect });
                }
                if response.clicked() {
                    if self.long_pressed {
                        self.long_pressed = false;
                    } else {
                        self.effect_layer = index;
                        self.form_picker = false;
                    }
                }
            }
            if ui.add(egui::Button::new(RichText::new("+ Attribute").size(15.0).color(PINK)).min_size(vec2(120.0, 44.0))).clicked() {
                self.attribute_picker = true;
            }
        });

        if inert {
            ui.disable();
        }
        ui.add_space(8.0);
        let section = ui.painter().add(Shape::Noop);
        let row = ui.horizontal(|ui| {
            ui.label(RichText::new("SELECTION").monospace().color(DIM()));
            let current = &effect.layers[selected];
            let (scope_now, relative_now, own) = (effect.scope_of(current), effect.relative_of(current), effect.fixtures_of(current).len());
            ui.label(RichText::new(current.target.name()).size(14.0).strong().color(PINK));
            for scope in Scope::ALL {
                if ui.add(egui::Button::selectable(scope_now == scope, RichText::new(scope.name()).size(15.0)).min_size(vec2(110.0, 44.0))).clicked() && scope != scope_now {
                    let take = (scope == Scope::Selective && own == 0).then(|| self.show.selection.clone());
                    effect.set_layer_mode(selected, Some(scope), None, take);
                }
            }
            ui.label(RichText::new("|").size(20.0).color(DIM()));
            for (relative, name) in [(false, "Absolute"), (true, "Relative")] {
                if ui.add(egui::Button::selectable(relative_now == relative, RichText::new(name).size(15.0)).min_size(vec2(100.0, 44.0))).clicked() && relative != relative_now {
                    effect.set_layer_mode(selected, None, Some(relative), None);
                }
            }
            if scope_now == Scope::Selective && ui.add(egui::Button::new(RichText::new("Take selection").size(15.0)).min_size(vec2(140.0, 44.0))).clicked() {
                effect.set_layer_mode(selected, None, None, Some(self.show.selection.clone()));
            }
        });
        section_back(ui, section, row.response.rect);
        ui.add_space(10.0);

        let mut layer = effect.layers[selected].clone();
        let position = layer.target == EffectTarget::Position;
        let custom = match (position, layer.form, layer.path) {
            (false, Form::Custom(form), _) | (true, _, Path::Custom(form)) => self.show.forms.iter().find(|f| f.id == form).cloned(),
            _ => None,
        };
        let mut form = custom.clone();

        let section = ui.painter().add(Shape::Noop);
        let row = ui.horizontal(|ui| {
            ui.label(RichText::new("FORM").monospace().color(DIM()));
            let (rect, response) = ui.allocate_exact_size(vec2(220.0, 44.0), Sense::click());
            labeled(&response, "Form".into());
            let painter = ui.painter();
            let open = self.form_picker;
            painter.rect(rect, crate::theme::round(4.0), if open { PANEL3() } else { PANEL2() }, Stroke::new(1.0, if open { PINK } else { LINE() }), StrokeKind::Inside);
            let thumb = Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(if position { 32.0 } else { 56.0 }, 32.0));
            let name = if layer.target == EffectTarget::ColourMix {
                draw_ramp(painter, thumb, &layer.ramp);
                layer.palette.clone()
            } else if position {
                draw_path(painter, thumb, layer.path, &self.show.forms, Stroke::new(2.0, PINK));
                layer.path.name(&self.show.forms)
            } else {
                draw_form(painter, thumb, layer.form, layer.duty.from, &self.show.forms, Stroke::new(2.0, PINK));
                layer.form.name(&self.show.forms)
            };
            painter.text(pos2(thumb.right() + 10.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(15.0), TEXT());
            super::dropdown_arrow(painter, rect, DIM());
            if response.clicked() {
                self.form_picker = !self.form_picker;
                self.form_anchor = rect;
            }
            ui.add_space(20.0);
            ui.label(RichText::new("PHASE").monospace().color(DIM()));
            for phasing in Phasing::ALL {
                let selected = layer.phasing == phasing;
                let (rect, response) = ui.allocate_exact_size(vec2(64.0, 44.0), Sense::click());
                labeled(&response, phasing.name().into());
                let painter = ui.painter();
                painter.rect(rect, crate::theme::round(4.0), if selected { PINK.gamma_multiply(0.25) } else { PANEL2() }, Stroke::new(1.0, if selected { PINK } else { LINE() }), StrokeKind::Inside);
                draw_phasing(painter, rect.shrink2(vec2(12.0, 9.0)), phasing, if selected { PINK } else { DIM() });
                if response.clicked() {
                    layer.phasing = phasing;
                }
            }
            if position {
                ui.add_space(20.0);
                ui.label(RichText::new("ANGLE").monospace().color(DIM()));
                let angle = super::setup::value_button(ui, format!("{:.0}°", layer.rotation.rem_euclid(360.0)), "Angle".into(), vec2(80.0, 44.0));
                let steps = super::setup::value_steps(ui, &angle);
                if steps != 0.0 {
                    layer.rotation = (layer.rotation + steps).rem_euclid(360.0);
                }
                if angle.clicked() {
                    open_entry = Some(Entry::numbers(Field::EffectAngle(id, selected), "Angle of the shape (0 to 360)", format!("{:.0}", layer.rotation.rem_euclid(360.0))));
                }
            }
        });
        section_back(ui, section, row.response.rect);
        ui.add_space(10.0);
        let section = ui.painter().add(Shape::Noop);
        let row = ui.horizontal(|ui| {
            for (name, groups) in [("GROUPS", true), ("BLOCKS", false)] {
                ui.label(RichText::new(name).monospace().color(DIM()));
                let value = if groups { layer.groups } else { layer.blocks };
                let field = super::setup::value_button(ui, value.max(1).to_string(), format!("Effect {}", name.to_lowercase()), vec2(64.0, 40.0));
                let steps = super::setup::value_steps(ui, &field);
                if steps != 0.0 {
                    let next = (value as f32 + steps).clamp(1.0, 999.0) as u16;
                    if groups { layer.groups = next } else { layer.blocks = next }
                }
                if field.clicked() {
                    let what = if groups { Field::EffectGroups(id, selected) } else { Field::EffectBlocks(id, selected) };
                    open_entry = Some(Entry::numbers(what, format!("{} (1 or more)", if groups { "Groups" } else { "Blocks" }), value.max(1).to_string()));
                }
                ui.add_space(14.0);
            }
            ui.label(RichText::new("DIRECTION").monospace().color(DIM()));
            for direction in crate::effects::Direction::ALL {
                if ui.add(egui::Button::selectable(layer.direction == direction, RichText::new(direction.name()).size(14.0)).min_size(vec2(90.0, 40.0))).clicked() {
                    layer.direction = direction;
                }
            }
        });
        section_back(ui, section, row.response.rect);
        ui.add_space(10.0);

        if layer.target == EffectTarget::ColourMix {
            self.ramp_editor(ui, &effect, &mut layer, &preview, now);
        } else if position {
            self.position_pad(ui, &effect, &mut layer, form.as_mut(), &preview, now);
        } else {
            self.effect_graph(ui, &effect, &layer, form.as_mut(), &preview, now);
        }

        ui.add_space(10.0);
        let section = ui.painter().add(Shape::Noop);
        let row = ui.horizontal(|ui| {
            for (number, group) in groups_for(&layer).into_iter().enumerate() {
                if number > 0 {
                    ui.separator();
                }
                for param in group {
                    if let Some(entry) = self.param_button(ui, id, selected, param, &mut layer) {
                        open_entry = Some(entry);
                    }
                }
            }
            ui.separator();
            self.mspeed_picker(ui, &mut effect);
        });
        section_back(ui, section, row.response.rect);
        effect.layers[selected] = layer;
        if self.effect_edit == Some(id)
            && !inert
            && effect != original
            && let Some(stored) = self.show.effect_mut(id)
        {
            stored.name = effect.name;
            stored.scope = effect.scope;
            stored.relative = effect.relative;
            stored.fixtures = effect.fixtures;
            stored.layers = effect.layers;
            stored.mspeed = effect.mspeed;
        }
        if form != custom
            && let Some(form) = form
            && let Some(stored) = self.show.form_mut(form.id)
        {
            *stored = form;
        }
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        }
        Self::finish_title(ui, title, inert, bleed);
    }

    /// M. Speed: the master speed that runs this effect, or None for its own speed.
    fn mspeed_picker(&self, ui: &mut Ui, effect: &mut Effect) {
        let name = |number: Option<u8>| match number {
            None => "None".to_string(),
            Some(n) => self.show.masters.get(n as usize - 1).map_or_else(|| format!("MS {n}"), |m| format!("{n} {}", m.name)),
        };
        ui.vertical(|ui| {
            ui.label(RichText::new("M. SPEED").monospace().size(10.0).color(DIM()));
            let values: Vec<Option<u8>> = std::iter::once(None).chain((1..=self.show.masters.len() as u8).map(Some)).collect();
            let choices: Vec<String> = values
                .iter()
                .map(|choice| match choice {
                    Some(n) => format!("{} · {:.0} BPM", name(*choice), self.show.masters[*n as usize - 1].bpm),
                    None => "None".into(),
                })
                .collect();
            if let Some(i) = super::hold_combo(ui, "", &choices, values.iter().position(|v| *v == effect.mspeed), 180.0) {
                effect.mspeed = values[i];
            }
        });
    }

    fn param_button(&mut self, ui: &mut Ui, id: u32, layer_index: usize, param: EffectParam, layer: &mut Layer) -> Option<Entry> {
        let (rect, response) = ui.allocate_exact_size(vec2(PARAM_WIDTH, 56.0), Sense::click_and_drag());
        labeled(&response, param.name().into());
        let painter = ui.painter();
        let fill = if response.dragged() || response.hovered() { PANEL3() } else { PANEL2() };
        painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(1.0, if response.dragged() { PINK } else { LINE() }), StrokeKind::Inside);
        painter.text(rect.left_top() + vec2(8.0, 5.0), Align2::LEFT_TOP, param.name().to_uppercase(), FontId::monospace(10.0), DIM());
        let text = param.get(layer).label(param.unit());
        let size = if text.chars().count() > 9 { 12.0 } else { 15.0 };
        painter.with_clip_rect(rect.shrink(2.0)).text(rect.left_bottom() + vec2(8.0, -7.0), Align2::LEFT_BOTTOM, text, FontId::monospace(size), TEXT());
        if response.drag_started() {
            self.value_drag = 0.0;
        }
        if response.dragged() {
            self.value_drag -= response.drag_delta().y / 6.0;
            let steps = self.value_drag.trunc();
            if steps != 0.0 {
                param.nudge(layer, steps);
                self.value_drag -= steps;
            }
        }
        if response.hovered() {
            let steps = wheel_steps(ui);
            if steps != 0.0 {
                param.nudge(layer, steps);
            }
        }
        response.clicked().then(|| {
            let (min, max) = param.limits();
            let title = format!("{} ({min} to {max}{}; Thru spreads it over the fixtures)", param.name(), param.unit());
            Entry::range(Field::EffectValue(id, layer_index, param), title, param.entry_text(layer))
        })
    }

    fn form_menu(&mut self, ctx: &egui::Context, drawer: Rect) {
        if !self.form_picker {
            return;
        }
        let Some(id) = self.effect_edit else { return };
        let Some(layer) = self.show.effect(id).and_then(|e| e.layers.get(self.effect_layer)).cloned() else { return };
        if layer.target == EffectTarget::ColourMix {
            self.palette_menu(ctx, drawer, id, &layer);
            return;
        }
        let position = layer.target == EffectTarget::Position;
        let choices: Vec<(Option<Form>, Option<Path>)> = if position {
            Path::BUILT_IN.into_iter().chain(self.show.forms.iter().filter(|f| f.path).map(|f| Path::Custom(f.id))).map(|p| (None, Some(p))).collect()
        } else {
            Form::BUILT_IN.into_iter().chain(self.show.forms.iter().filter(|f| !f.path).map(|f| Form::Custom(f.id))).map(|f| (Some(f), None)).collect()
        };
        let mut chosen = None;
        let mut add = false;
        let area = egui::Area::new(Id::unique("form-picker")).order(egui::Order::Foreground).fixed_pos(self.form_anchor.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.horizontal_wrapped(|ui| {
                    for &(form, path) in &choices {
                        let (rect, response) = ui.allocate_exact_size(vec2(124.0, 74.0), Sense::click());
                        let name = form.map(|f| f.name(&self.show.forms)).or(path.map(|p| p.name(&self.show.forms))).unwrap_or_default();
                        labeled(&response, format!("Form {name}"));
                        let painter = ui.painter();
                        let selected = form.is_some_and(|f| f == layer.form) || path.is_some_and(|p| p == layer.path);
                        painter.rect(rect, crate::theme::round(4.0), if selected { PINK.gamma_multiply(0.25) } else { PANEL2() }, Stroke::new(1.0, if selected { PINK } else { LINE() }), StrokeKind::Inside);
                        let thumb = Rect::from_min_size(rect.min + vec2(10.0, 6.0), vec2(104.0, 40.0));
                        match (form, path) {
                            (Some(form), _) => draw_form(painter, thumb, form, layer.duty.from, &self.show.forms, Stroke::new(2.0, PINK)),
                            (_, Some(path)) => draw_path(painter, thumb, path, &self.show.forms, Stroke::new(2.0, PINK)),
                            _ => {}
                        }
                        painter.text(rect.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, &name, FontId::proportional(13.0), TEXT());
                        let custom = match (form, path) {
                            (Some(Form::Custom(id)), _) | (_, Some(Path::Custom(id))) => Some(id),
                            _ => None,
                        };
                        if let Some(custom) = custom
                            && (self.long_press(ui, &response, Target::Form(custom)) || response.secondary_clicked())
                        {
                            self.menu = Some(Menu { target: Target::Form(custom), anchor: rect });
                        }
                        if response.clicked() {
                            if self.long_pressed {
                                self.long_pressed = false;
                            } else {
                                chosen = Some((form, path));
                            }
                        }
                    }
                    let (rect, response) = ui.allocate_exact_size(vec2(124.0, 74.0), Sense::click());
                    labeled(&response, "New custom form".into());
                    ui.painter().rect(rect, crate::theme::round(4.0), PANEL3(), Stroke::new(1.0, PINK), StrokeKind::Inside);
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+ Custom", FontId::proportional(15.0), PINK);
                    add = response.clicked();
                });
                ui.label(RichText::new("Hold a custom form to delete it").size(12.0).color(DIM()));
            });
        });
        if add {
            let form = self.show.add_form(position);
            chosen = Some(if position { (None, Some(Path::Custom(form))) } else { (Some(Form::Custom(form)), None) });
        }
        if let Some((form, path)) = chosen {
            let index = self.effect_layer;
            if let Some(layer) = self.show.effect_mut(id).and_then(|e| e.layers.get_mut(index)) {
                if let Some(form) = form {
                    layer.form = form;
                }
                if let Some(path) = path {
                    layer.path = path;
                }
            }
            self.form_picker = false;
        } else if self.menu.is_none()
            && ctx.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && !area.response.rect.contains(pos)
            && !self.form_anchor.contains(pos)
            && drawer.contains(pos)
        {
            self.form_picker = false;
        }
    }

    fn palette_menu(&mut self, ctx: &egui::Context, drawer: Rect, id: u32, layer: &Layer) {
        let mut chosen = None;
        let area = egui::Area::new(Id::unique("palette-picker")).order(egui::Order::Foreground).fixed_pos(self.form_anchor.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new("PALETTE").monospace().color(DIM()));
                for (index, (name, colours)) in crate::effects::PALETTES.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(vec2(320.0, 44.0), Sense::click());
                    labeled(&response, format!("Palette {name}"));
                    let selected = layer.palette == *name;
                    ui.painter().rect(rect, crate::theme::round(4.0), if selected { PINK.gamma_multiply(0.25) } else { PANEL2() }, Stroke::new(1.0, if selected { PINK } else { LINE() }), StrokeKind::Inside);
                    for (i, colour) in colours.iter().enumerate() {
                        let square = Rect::from_min_size(rect.min + vec2(8.0 + i as f32 * 22.0, 11.0), vec2(20.0, 22.0));
                        ui.painter().rect_filled(square, crate::theme::round(2.0), Color32::from_rgb(colour[0], colour[1], colour[2]));
                    }
                    ui.painter().text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, *name, FontId::proportional(14.0), TEXT());
                    if response.clicked() {
                        chosen = Some(index);
                    }
                }
            });
        });
        if let Some(index) = chosen {
            let layer_index = self.effect_layer;
            if let Some(layer) = self.show.effect_mut(id).and_then(|e| e.layers.get_mut(layer_index)) {
                layer.set_palette(index);
            }
            self.form_picker = false;
            self.ramp_stop = None;
        } else if ctx.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && !area.response.rect.contains(pos)
            && !self.form_anchor.contains(pos)
            && drawer.contains(pos)
        {
            self.form_picker = false;
        }
    }

    fn ramp_editor(&mut self, ui: &mut Ui, effect: &Effect, layer: &mut Layer, preview: &[u32], now: f64) {
        let height = self.graph_height() - 52.0;
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        labeled(&response, "Colour ramp".into());
        let painter = ui.painter_at(rect);
        painter.rect(rect, crate::theme::round(6.0), BG(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let bar = Rect::from_min_max(rect.min + vec2(24.0, 26.0), pos2(rect.right() - 24.0, rect.bottom() - 48.0));
        draw_ramp(&painter, bar, &layer.ramp);
        painter.rect_stroke(bar, crate::theme::round(2.0), Stroke::new(1.0, LINE()), StrokeKind::Outside);
        let marker_y = bar.bottom() + 20.0;
        let x_of = |at: f32| bar.left() + at * bar.width();
        let at_of = |x: f32| ((x - bar.left()) / bar.width()).clamp(0.0, 0.999);
        let count = layer.ramp.len();
        let gap = |i: usize, left: bool| {
            if count < 2 {
                return 1.0;
            }
            let here = layer.ramp[i].at;
            if left {
                if i == 0 { here + 1.0 - layer.ramp[count - 1].at } else { here - layer.ramp[i - 1].at }
            } else if i + 1 == count {
                layer.ramp[0].at + 1.0 - here
            } else {
                layer.ramp[i + 1].at - here
            }
        };
        let lefts: Vec<f32> = (0..count).map(|i| gap(i, true)).collect();
        let rights: Vec<f32> = (0..count).map(|i| gap(i, false)).collect();
        let markers: Vec<Pos2> = layer.ramp.iter().map(|s| pos2(x_of(s.at), marker_y)).collect();
        let handles: Vec<(Pos2, Pos2)> = (0..count)
            .map(|i| {
                let stop = layer.ramp[i];
                let x = x_of(stop.at);
                (pos2(x - stop.soft_left * gap(i, true) / 2.0 * bar.width(), marker_y), pos2(x + stop.soft_right * gap(i, false) / 2.0 * bar.width(), marker_y))
            })
            .collect();
        for (index, id) in preview.iter().enumerate() {
            let params = layer.params(index, preview.len());
            let x = effect.degrees(layer, &params, index, now) / 360.0 * (params.width / 100.0).max(0.01);
            let at = pos2(x_of(x.min(0.999)), bar.top() - 8.0);
            painter.circle(at, 5.0, Color32::from_rgb(92, 203, 255), Stroke::new(1.0, Color32::BLACK));
            if preview.len() <= 16 {
                painter.text(at - vec2(0.0, 7.0), Align2::CENTER_BOTTOM, id.to_string(), FontId::monospace(10.0), TEXT());
            }
        }
        for (i, stop) in layer.ramp.iter().enumerate() {
            let x = x_of(stop.at);
            let selected = self.ramp_stop == Some(i);
            painter.line_segment([pos2(x, bar.bottom()), pos2(x, marker_y - 9.0)], Stroke::new(1.0, DIM()));
            painter.circle(pos2(x, marker_y), if selected { 11.0 } else { 9.0 }, Color32::from_rgb(stop.colour[0], stop.colour[1], stop.colour[2]), Stroke::new(2.0, if selected { Color32::WHITE } else { Color32::BLACK }));
            if selected {
                for handle in [handles[i].0, handles[i].1] {
                    painter.line_segment([handle, pos2(x, marker_y)], Stroke::new(1.0, DIM()));
                    painter.circle(handle, 5.0, PANEL3(), Stroke::new(2.0, Color32::WHITE));
                }
            }
        }
        painter.text(rect.left_bottom() + vec2(10.0, -6.0), Align2::LEFT_BOTTOM, "Tap the ramp to add a colour, tap a point to pick it, drag points and their softness dots", FontId::proportional(12.0), DIM());
        let near_stop = |pos: Pos2| markers.iter().enumerate().map(|(i, m)| (i, m.distance(pos))).filter(|(_, d)| *d < 16.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let pointer = response.interact_pointer_pos().or_else(|| response.clicked().then(|| ui.input(|i| i.pointer.interact_pos())).flatten());
        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            self.ramp_drag = match self.ramp_stop {
                Some(i) if i < count && handles[i].0.distance(origin) < 12.0 => Some(RampDrag::Left(i)),
                Some(i) if i < count && handles[i].1.distance(origin) < 12.0 => Some(RampDrag::Right(i)),
                _ => near_stop(origin).map(RampDrag::Stop),
            };
            if let Some(RampDrag::Stop(i)) = self.ramp_drag {
                self.ramp_stop = Some(i);
            }
        }
        if response.dragged()
            && let Some(pos) = pointer
        {
            match self.ramp_drag {
                Some(RampDrag::Stop(i)) if i < count => {
                    let low = if i == 0 { 0.0 } else { layer.ramp[i - 1].at + 0.01 };
                    let high = if i + 1 == count { 0.999 } else { layer.ramp[i + 1].at - 0.01 };
                    layer.ramp[i].at = at_of(pos.x).clamp(low, high.max(low));
                    layer.palette = "Custom".into();
                }
                Some(RampDrag::Left(i)) if i < count => {
                    let half = lefts[i] / 2.0 * bar.width();
                    layer.ramp[i].soft_left = ((x_of(layer.ramp[i].at) - pos.x) / half.max(1.0)).clamp(0.0, 1.0);
                    layer.custom_softness = true;
                }
                Some(RampDrag::Right(i)) if i < count => {
                    let half = rights[i] / 2.0 * bar.width();
                    layer.ramp[i].soft_right = ((pos.x - x_of(layer.ramp[i].at)) / half.max(1.0)).clamp(0.0, 1.0);
                    layer.custom_softness = true;
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            self.ramp_drag = None;
        }
        if response.clicked()
            && let Some(pos) = pointer
        {
            if let Some(i) = near_stop(pos) {
                self.ramp_stop = Some(i);
            } else if bar.expand2(vec2(0.0, 8.0)).contains(pos) {
                let at = at_of(pos.x);
                let colour = crate::effects::ramp_colour(&layer.ramp, at);
                let soft = layer.softness.from / 100.0;
                let index = layer.ramp.iter().position(|s| s.at > at).unwrap_or(layer.ramp.len());
                layer.ramp.insert(index, crate::effects::Stop { at, colour, soft_left: soft, soft_right: soft });
                layer.palette = "Custom".into();
                self.ramp_stop = Some(index);
            }
        }
        ui.horizontal(|ui| {
            let Some(i) = self.ramp_stop.filter(|i| *i < layer.ramp.len()) else {
                ui.label(RichText::new("Tap a point of the ramp to change its colour").color(DIM()));
                return;
            };
            ui.label(RichText::new(format!("POINT {}", i + 1)).monospace().color(DIM()));
            for (index, colour) in super::history::PALETTE.iter().enumerate() {
                let (rect, swatch) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                labeled(&swatch, format!("Ramp colour {}", index + 1));
                let current = layer.ramp[i].colour == *colour;
                ui.painter().rect(rect, crate::theme::round(4.0), Color32::from_rgb(colour[0], colour[1], colour[2]), Stroke::new(if current { 2.0 } else { 1.0 }, if current { Color32::WHITE } else { LINE() }), StrokeKind::Inside);
                if swatch.clicked() {
                    layer.ramp[i].colour = *colour;
                    layer.palette = "Custom".into();
                }
            }
            if layer.ramp.len() > 2 && ui.add(egui::Button::new(RichText::new("Remove point").color(crate::theme::ERROR)).min_size(vec2(120.0, 36.0))).clicked() {
                layer.ramp.remove(i);
                self.ramp_stop = None;
                layer.palette = "Custom".into();
            }
        });
    }

    fn effect_store_dialog(&mut self, ctx: &egui::Context) {
        if !self.effect_store_open {
            return;
        }
        let mut chosen = None;
        let mut close = false;
        egui::Modal::new(Id::unique("effect-store")).show(ctx, |ui| {
            ui.set_width(760.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Store effect in…").size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    labeled(&response, "Close".into());
                    close = response.clicked();
                });
            });
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                egui::Grid::new("effect-slots").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                    for slot in 1..=120u32 {
                        let name = self.show.effect(slot).map(|e| e.name.clone());
                        let (rect, response) = ui.allocate_exact_size(vec2(84.0, 56.0), Sense::click());
                        labeled(&response, format!("Store slot {slot}"));
                        let painter = ui.painter();
                        let fill = if response.hovered() { PANEL3() } else if name.is_some() { PANEL2() } else { BG() };
                        painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(1.0, if name.is_some() { PINK } else { LINE() }), StrokeKind::Inside);
                        painter.text(rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, slot.to_string(), FontId::monospace(10.0), DIM());
                        if let Some(name) = name {
                            painter.text(rect.left_bottom() + vec2(5.0, -4.0), Align2::LEFT_BOTTOM, name, FontId::proportional(12.0), TEXT());
                        }
                        if response.clicked() {
                            chosen = Some(slot);
                        }
                        if slot % 8 == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
        });
        if let Some(slot) = chosen {
            self.effect_store_open = false;
            self.store_effect_into(slot);
        } else if close {
            self.effect_store_open = false;
        }
    }

    fn preview_points(&self, effect: &Effect, layer: &Layer, preview: &[u32], now: f64, forms: &[CustomForm]) -> Vec<(u32, f32, f32)> {
        let count = preview.len();
        preview
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let params = layer.params(index, count);
                let degrees = effect.degrees(layer, &params, index, now);
                if layer.target == EffectTarget::Position {
                    let (x, y) = layer.point(&params, degrees, forms);
                    (*id, x, y)
                } else {
                    (*id, degrees, layer.value(&params, degrees, forms))
                }
            })
            .collect()
    }

    fn live_forms(&self, form: &Option<&mut CustomForm>) -> Vec<CustomForm> {
        match form {
            Some(f) => self.show.forms.iter().map(|g| if g.id == f.id { (**f).clone() } else { g.clone() }).collect(),
            None => self.show.forms.clone(),
        }
    }

    fn effect_graph(&mut self, ui: &mut Ui, effect: &Effect, layer: &Layer, form: Option<&mut CustomForm>, preview: &[u32], now: f64) {
        let height = self.fill_height(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        labeled(&response, "Effect shape".into());
        let plot = graph_plot(rect);
        let painter = ui.painter_at(rect);
        painter.rect(rect, crate::theme::round(6.0), BG(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let to_screen = |x: f32, y: f32| pos2(plot.left() + x / 360.0 * plot.width(), plot.center().y - y / 100.0 * plot.height() / 2.0);
        let from_screen = |p: Pos2| {
            let x = ((p.x - plot.left()) / plot.width() * 360.0).clamp(0.0, 360.0);
            let y = ((plot.center().y - p.y) / (plot.height() / 2.0) * 100.0).clamp(-100.0, 100.0);
            (x, y)
        };
        let params = layer.params(0, preview.len().max(1));
        let grid = Stroke::new(1.0, Color32::from_gray(38));
        for x in [0.0, 90.0, 180.0, 270.0, 360.0] {
            painter.line_segment([to_screen(x, -100.0), to_screen(x, 100.0)], grid);
            painter.text(to_screen(x, -100.0) + vec2(0.0, 5.0), Align2::CENTER_TOP, format!("{x:.0}°"), FontId::monospace(10.0), DIM());
        }
        for y in [-100.0, -50.0, 0.0, 50.0, 100.0] {
            painter.line_segment([to_screen(0.0, y), to_screen(360.0, y)], if y == 0.0 { Stroke::new(1.0, Color32::from_gray(60)) } else { grid });
            painter.text(to_screen(0.0, y) - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format!("{y:.0}"), FontId::monospace(10.0), DIM());
        }
        for (value, name) in [(params.high, "High"), (params.low, "Low")] {
            let y = to_screen(0.0, value).y;
            painter.extend(Shape::dashed_line(&[pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, PINK.gamma_multiply(0.5)), 6.0, 4.0));
            painter.text(pos2(plot.right() - 4.0, y - 3.0), Align2::RIGHT_BOTTOM, name, FontId::monospace(10.0), PINK.gamma_multiply(0.8));
        }
        if params.width < 100.0 {
            let x = to_screen(params.width * 3.6, 0.0).x;
            painter.extend(Shape::dashed_line(&[pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, DIM()), 4.0, 4.0));
        }
        let forms = self.live_forms(&form);
        let curve: Vec<Pos2> = (0..=360).map(|x| x as f32).map(|x| to_screen(x, layer.value(&params, x, &forms))).collect();
        painter.add(Shape::line(curve, Stroke::new(2.5, PINK)));
        let dots = self.preview_points(effect, layer, preview, now, &forms);
        for (id, x, value) in &dots {
            let at = to_screen(*x, *value);
            painter.circle(at, 5.0, Color32::from_rgb(92, 203, 255), Stroke::new(1.0, Color32::BLACK));
            if dots.len() <= 16 {
                painter.text(at + vec2(0.0, -8.0), Align2::CENTER_BOTTOM, id.to_string(), FontId::monospace(10.0), TEXT());
            }
        }

        let Some(form) = form else { return };
        let stretch = (params.width / 100.0).max(0.01);
        let handles: Vec<Pos2> = form.points.iter().map(|p| to_screen(p.x * stretch, scale(&params, p.y))).collect();
        self.edit_points(ui, &painter, &response, form, &handles, |pos| {
            let (x, value) = from_screen(pos);
            Point { x: (x / stretch).clamp(0.0, 360.0).round(), y: unscale(&params, value).round() }
        });
    }

    fn position_pad(&mut self, ui: &mut Ui, effect: &Effect, layer: &mut Layer, mut form: Option<&mut CustomForm>, preview: &[u32], now: f64) {
        let height = self.fill_height(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        labeled(&response, "Position pad".into());
        ui.painter().rect(rect, crate::theme::round(6.0), BG(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let pad = pad_rect(rect);
        let painter = ui.painter_at(pad);
        let to_screen = |x: f32, y: f32| pad.center() + vec2(x, -y) / 100.0 * (pad.width() / 2.0);
        let from_screen = |p: Pos2| {
            let v = (p - pad.center()) / (pad.width() / 2.0) * 100.0;
            (v.x.clamp(-100.0, 100.0), (-v.y).clamp(-100.0, 100.0))
        };
        for step in 0..=16 {
            let v = -100.0 + step as f32 * 12.5;
            let stroke = Stroke::new(1.0, Color32::from_gray(if step == 8 { 80 } else if step % 4 == 0 { 48 } else { 30 }));
            painter.line_segment([to_screen(v, -100.0), to_screen(v, 100.0)], stroke);
            painter.line_segment([to_screen(-100.0, v), to_screen(100.0, v)], stroke);
        }
        painter.rect_stroke(pad, crate::theme::round(2.0), Stroke::new(1.0, Color32::from_gray(70)), StrokeKind::Inside);
        let info = format!("Center {:.0}, {:.0}\nRotation {:.0}°", layer.center.x + 0.0, layer.center.y + 0.0, layer.rotation.rem_euclid(360.0));
        ui.painter().text(pad.right_top() + vec2(12.0, 0.0), Align2::LEFT_TOP, info, FontId::monospace(12.0), DIM());
        let hint = if form.is_some() {
            "Tap to add a point, tap a point to remove it. Drag a point to move it, drag anywhere else to move the shape. Two fingers turn and size it."
        } else {
            "Drag to move the shape. Two fingers turn and size it."
        };
        ui.painter().text(rect.left_top() + vec2(10.0, 8.0), Align2::LEFT_TOP, wrap(hint, 34), FontId::proportional(12.0), DIM());

        let forms = self.live_forms(&form);
        let params = layer.params(0, preview.len().max(1));
        let curve: Vec<(f32, f32)> = (0..=120).map(|i| layer.point(&params, i as f32 * 3.0, &forms)).collect();
        painter.add(Shape::line(curve.iter().map(|&(x, y)| to_screen(x, y)).collect(), Stroke::new(2.5, PINK)));
        let center = to_screen(layer.center.x, layer.center.y);
        painter.circle(center, 7.0, BG(), Stroke::new(2.0, PINK));
        for (id, x, y) in self.preview_points(effect, layer, preview, now, &forms) {
            let at = to_screen(x, y);
            painter.circle(at, 5.0, Color32::from_rgb(92, 203, 255), Stroke::new(1.0, Color32::BLACK));
            if preview.len() <= 16 {
                painter.text(at + vec2(0.0, -8.0), Align2::CENTER_BOTTOM, id.to_string(), FontId::monospace(10.0), TEXT());
            }
        }
        let size = (params.size / 100.0).max(0.01);
        let (sin, cos) = layer.rotation.to_radians().sin_cos();
        let to_form = |pos: Pos2, center: Point| {
            let (x, y) = from_screen(pos);
            let (dx, dy) = ((x - center.x) / size, (y - center.y) / size);
            Point { x: (dx * cos + dy * sin).round(), y: (-dx * sin + dy * cos).round() }
        };
        let handles: Vec<Pos2> = form
            .as_ref()
            .map(|f| {
                f.points
                    .iter()
                    .map(|p| {
                        let (x, y) = (p.x * cos - p.y * sin, p.x * sin + p.y * cos);
                        to_screen(x * size + layer.center.x, y * size + layer.center.y)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (index, handle) in handles.iter().enumerate() {
            let active = self.pad_drag == Some(PadDrag::Point(index));
            painter.circle(*handle, if active { 10.0 } else { 8.0 }, if active { PINK } else { TEXT() }, Stroke::new(2.0, Color32::BLACK));
        }
        let nearest = |pos: Pos2| handles.iter().enumerate().map(|(i, h)| (i, h.distance(pos))).filter(|(_, d)| *d < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);

        if let Some(touch) = ui.input(|i| i.multi_touch())
            && rect.contains(touch.center_pos)
        {
            let (min, max) = EffectParam::Size.limits();
            layer.size = Range { from: (layer.size.from * touch.zoom_delta).clamp(min, max), to: (layer.size.to * touch.zoom_delta).clamp(min, max) };
            layer.rotation -= touch.rotation_delta.to_degrees();
            self.pad_drag = None;
            return;
        }
        let pointer = response.interact_pointer_pos().or_else(|| response.clicked().then(|| ui.input(|i| i.pointer.interact_pos())).flatten());
        let Some(pos) = pointer else {
            self.pad_drag = None;
            return;
        };
        if response.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            self.pad_drag = Some(match nearest(origin) {
                Some(index) => PadDrag::Point(index),
                None => PadDrag::Center(to_screen(layer.center.x, layer.center.y) - origin),
            });
        }
        if response.dragged() {
            match self.pad_drag {
                Some(PadDrag::Point(index)) => {
                    if let Some(form) = form.as_deref_mut()
                        && index < form.points.len()
                    {
                        let point = to_form(pos, layer.center);
                        self.pad_drag = Some(PadDrag::Point(form.move_point(index, point)));
                    }
                }
                Some(PadDrag::Center(offset)) => {
                    let (x, y) = from_screen(pos + offset);
                    layer.center = Point { x: x.round(), y: y.round() };
                }
                None => {}
            }
        }
        if response.drag_stopped() {
            self.pad_drag = None;
        }
        if response.clicked() && pad.contains(pos) {
            match form {
                Some(form) => match nearest(pos) {
                    Some(index) => {
                        form.points.remove(index);
                    }
                    None => {
                        form.add_point(to_form(pos, layer.center));
                    }
                },
                None => {
                    let (x, y) = from_screen(pos);
                    layer.center = Point { x: x.round(), y: y.round() };
                }
            }
        }
    }

    fn edit_points(&mut self, ui: &Ui, painter: &Painter, response: &Response, form: &mut CustomForm, handles: &[Pos2], point_at: impl Fn(Pos2) -> Point) {
        for (index, handle) in handles.iter().enumerate() {
            let active = self.point_drag == Some(index);
            painter.circle(*handle, if active { 10.0 } else { 8.0 }, if active { PINK } else { TEXT() }, Stroke::new(2.0, Color32::BLACK));
        }
        let hint = format!("{}: tap to add a point, tap a point to remove it, drag to move it", form.name);
        painter.text(response.rect.right_bottom() - vec2(10.0, 6.0), Align2::RIGHT_BOTTOM, hint, FontId::proportional(12.0), DIM());
        let nearest = |pos: Pos2| handles.iter().enumerate().map(|(i, h)| (i, h.distance(pos))).filter(|(_, d)| *d < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let Some(pos) = response.interact_pointer_pos().or_else(|| response.clicked().then(|| ui.input(|i| i.pointer.interact_pos())).flatten()) else {
            self.point_drag = None;
            return;
        };
        if response.drag_started() {
            self.point_drag = nearest(ui.input(|i| i.pointer.press_origin()).unwrap_or(pos));
        }
        if response.dragged()
            && let Some(index) = self.point_drag
            && index < form.points.len()
        {
            self.point_drag = Some(form.move_point(index, point_at(pos)));
        }
        if response.drag_stopped() {
            self.point_drag = None;
        }
        if response.clicked() {
            match nearest(pos) {
                Some(index) => {
                    form.points.remove(index);
                }
                None => {
                    form.add_point(point_at(pos));
                }
            }
        }
    }
}

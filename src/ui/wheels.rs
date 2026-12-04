use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use super::setup::{Entry, Field};
use super::effects::EffectParam;
use super::stage::StageItem;
use crate::effects::{Channel, Form, Path, Phasing, Target};
use crate::show::{Attribute, Mark, ShapeKind};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT};

pub(super) const WHEEL: f32 = 150.0;
const GAP: f32 = 8.0;
pub(super) const WHEELS_WIDTH: f32 = 4.0 * WHEEL + 3.0 * GAP;
const PROGRAMMER: Color32 = Color32::from_rgb(255, 72, 72);
const CUE: Color32 = Color32::from_rgb(255, 214, 60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum WheelTarget {
    Form,
    Phasing,
    Param(EffectParam),
    Channel(Channel),
    ShapeWidth,
    ShapeHeight,
    ShapeLine,
    World(usize),
    Sheet(usize),
}

impl Console {
    fn effect_wheels(&self) -> Option<Vec<Vec<WheelTarget>>> {
        use EffectParam::*;
        use WheelTarget::Param;
        let id = self.effect_edit.filter(|_| self.effects_open)?;
        let layer = self.show.effect(id)?.layers.get(self.effect_layer)?;
        let position = layer.target == Target::Position;
        Some(vec![
            vec![WheelTarget::Form, WheelTarget::Phasing],
            vec![Param(Speed), Param(if position { Size } else { Width })],
            if position { vec![Param(Phase)] } else { vec![Param(Phase), Param(High), Param(Low)] },
            vec![Param(Attack), Param(Release)],
        ])
    }

    fn selected_channels(&self) -> Vec<Channel> {
        let any = self.show.selection.is_empty();
        let mut channels: Vec<Channel> = self.show.fixtures.iter().filter(|f| any || self.show.is_selected(f.id)).flat_map(|f| f.channel_list()).collect();
        channels.sort();
        channels.dedup();
        channels
    }

    pub(super) fn selected_attributes(&self) -> Vec<Attribute> {
        let mut groups: Vec<Attribute> = self.selected_channels().into_iter().map(Channel::group).collect();
        groups.sort_by_key(|a| a.index());
        groups.dedup();
        groups
    }

    pub(super) fn wheel_pages(&self) -> (String, Vec<Vec<WheelTarget>>) {
        if self.sheet_link_view().is_some() {
            return ("SHEET".into(), vec![(0..4).map(WheelTarget::Sheet).collect()]);
        }
        if self.world_edit {
            return ("3D EDIT".into(), vec![(0..4).map(WheelTarget::World).collect()]);
        }
        if let Some(pages) = self.effect_wheels() {
            return ("EFFECT".into(), pages);
        }
        if self.stage_edit
            && let Some(StageItem::Shape(_)) = self.stage_selected
        {
            return ("STAGE SHAPE".into(), vec![vec![WheelTarget::ShapeWidth, WheelTarget::ShapeHeight, WheelTarget::ShapeLine]]);
        }
        let attributes = self.selected_attributes();
        let Some(attribute) = self.wheel_attribute.filter(|a| attributes.contains(a)).or(attributes.first().copied()) else {
            return ("NO FIXTURES".into(), Vec::new());
        };
        let channels: Vec<WheelTarget> = self.selected_channels().into_iter().filter(|c| c.group() == attribute).map(WheelTarget::Channel).collect();
        (attribute.name().to_uppercase(), channels.chunks(4).map(<[WheelTarget]>::to_vec).collect())
    }

    fn wheel_text(&self, target: WheelTarget) -> (String, String) {
        let layer = self.effect_edit.and_then(|id| self.show.effect(id)).and_then(|e| e.layers.get(self.effect_layer));
        let shape = match (self.stage_selected, self.current_view) {
            (Some(StageItem::Shape(i)), Some(view)) => self.show.views.get(&view).and_then(|v| v.shapes.get(i)),
            _ => None,
        };
        match target {
            WheelTarget::Form => match layer {
                Some(l) if l.target == Target::ColourMix => ("Palette".into(), l.palette.clone()),
                Some(l) if l.target == Target::Position => ("Form".into(), l.path.name(&self.show.forms)),
                Some(l) => ("Form".into(), l.form.name(&self.show.forms)),
                None => ("Form".into(), String::new()),
            },
            WheelTarget::Phasing => ("Phase type".into(), layer.map(|l| l.phasing.name().to_string()).unwrap_or_default()),
            WheelTarget::Param(param) => (param.name().into(), layer.map(|l| param.text(l)).unwrap_or_default()),
            WheelTarget::Channel(channel) => {
                let presets: Vec<Option<(Attribute, u16)>> = self.show.selection.iter().filter(|id| self.show.fixture(**id).is_some_and(|f| f.has(channel))).map(|id| self.show.applied_preset(*id, channel)).collect();
                let value = match presets.first() {
                    Some(Some((attribute, number))) if presets.iter().all(|p| *p == presets[0]) => {
                        self.show.pool(*attribute).presets.get(number).map_or_else(|| format!("Preset {}.{number}", attribute.index()), |p| p.name.clone())
                    }
                    _ => self.show.selected_value(channel).map_or("—".into(), crate::show::value_text),
                };
                (channel.name().into(), value)
            }
            WheelTarget::ShapeWidth => ("Width".into(), shape.map_or("—".into(), |s| format!("{:.2}", s.size.x))),
            WheelTarget::ShapeHeight => ("Height".into(), shape.map_or("—".into(), |s| format!("{:.2}", s.size.y))),
            WheelTarget::ShapeLine => ("Line".into(), shape.map_or("—".into(), |s| format!("{:.0}", s.width))),
            WheelTarget::World(axis) => self.world_text(axis),
            WheelTarget::Sheet(slot) => self.sheet_text(slot),
        }
    }

    pub(super) fn turn_wheel(&mut self, target: WheelTarget, steps: f32) {
        if steps == 0.0 {
            return;
        }
        let forms = self.show.forms.clone();
        let index = self.effect_layer;
        let layer = self.effect_edit.and_then(|id| self.show.effect_mut(id)).and_then(|e| e.layers.get_mut(index));
        let cycle = |position: usize, count: usize| (position as i32 + steps.signum() as i32).rem_euclid(count as i32) as usize;
        match target {
            WheelTarget::Form => {
                let Some(layer) = layer else { return };
                if layer.target == Target::ColourMix {
                    let at = crate::effects::PALETTES.iter().position(|(name, _)| *name == layer.palette).unwrap_or(0);
                    layer.set_palette(cycle(at, crate::effects::PALETTES.len()));
                } else if layer.target == Target::Position {
                    let list: Vec<Path> = Path::BUILT_IN.into_iter().chain(forms.iter().filter(|f| f.path).map(|f| Path::Custom(f.id))).collect();
                    let at = list.iter().position(|p| *p == layer.path).unwrap_or(0);
                    layer.path = list[cycle(at, list.len())];
                } else {
                    let list: Vec<Form> = Form::BUILT_IN.into_iter().chain(forms.iter().filter(|f| !f.path).map(|f| Form::Custom(f.id))).collect();
                    let at = list.iter().position(|f| *f == layer.form).unwrap_or(0);
                    layer.form = list[cycle(at, list.len())];
                }
            }
            WheelTarget::Phasing => {
                if let Some(layer) = layer {
                    let at = Phasing::ALL.iter().position(|p| *p == layer.phasing).unwrap_or(0);
                    layer.phasing = Phasing::ALL[cycle(at, Phasing::ALL.len())];
                }
            }
            WheelTarget::Param(param) => {
                if let Some(layer) = layer {
                    param.shift(layer, steps);
                }
            }
            WheelTarget::Channel(channel) => {
                self.show.nudge_channel(channel, steps / 100.0);
            }
            WheelTarget::World(axis) => self.world_turn(axis, steps),
            WheelTarget::Sheet(slot) => self.sheet_turn(slot, steps),
            WheelTarget::ShapeWidth | WheelTarget::ShapeHeight | WheelTarget::ShapeLine => {
                let (Some(StageItem::Shape(i)), Some(view)) = (self.stage_selected, self.current_view) else { return };
                let Some(shape) = self.show.views.get_mut(&view).and_then(|v| v.shapes.get_mut(i)) else { return };
                match target {
                    WheelTarget::ShapeWidth => shape.size.x = (shape.size.x + steps * 0.005).max(if shape.kind == ShapeKind::Line { -1.0 } else { 0.0 }),
                    WheelTarget::ShapeHeight => shape.size.y = (shape.size.y + steps * 0.005).max(if shape.kind == ShapeKind::Line { -1.0 } else { 0.005 }),
                    _ => shape.width = (shape.width + steps).clamp(1.0, 20.0),
                }
            }
        }
    }

    fn wheel_colour(&self, target: WheelTarget) -> Color32 {
        match target {
            WheelTarget::Channel(channel) => {
                let any = self.show.selection.is_empty();
                let ids: Vec<u32> = self.show.fixtures.iter().filter(|f| (any || self.show.is_selected(f.id)) && f.has(channel)).map(|f| f.id).collect();
                if !any && ids.iter().any(|id| self.show.mark(*id, channel) == Mark::Active) {
                    PROGRAMMER
                } else if !any && ids.iter().any(|id| self.show.mark(*id, channel) != Mark::Untouched) {
                    PROGRAMMER.gamma_multiply(0.6)
                } else {
                    let cues = self.cue_attributes(self.now);
                    if ids.iter().any(|id| cues.contains(&(*id, channel.group()))) { CUE } else { TEXT }
                }
            }
            WheelTarget::Form | WheelTarget::Phasing | WheelTarget::Param(_) => GREEN,
            _ => TEXT,
        }
    }

    fn attribute_touched(&self, attribute: Attribute) -> bool {
        let programmer = self.show.programmer.values().any(|t| t.iter().any(|(c, m)| c.group() == attribute && *m != Mark::Untouched));
        let effect = self.show.effect(crate::show::DRAFT).is_some_and(|e| e.layers.iter().any(|l| l.target.group() == attribute));
        programmer || effect
    }

    fn open_wheel_value(&mut self, target: WheelTarget) {
        match target {
            WheelTarget::Channel(channel) => {
                let value = self.show.selected_value(channel).map_or(String::new(), crate::show::value_text);
                let mut entry = Entry::numbers(Field::ChannelValue(channel), format!("{} (0 to 100)", channel.name()), value);
                entry.keyboard = true;
                entry.functions = true;
                self.entry = Some(entry);
            }
            WheelTarget::Param(param) => {
                let (Some(id), index) = (self.effect_edit, self.effect_layer) else { return };
                if let Some(layer) = self.show.effect(id).and_then(|e| e.layers.get(index)) {
                    let text = param.text(layer).trim_end_matches(|c: char| !c.is_ascii_digit()).to_string();
                    let mut entry = Entry::range(Field::EffectValue(id, index, param), format!("{} (Thru spreads it over the fixtures)", param.name()), text);
                    entry.keyboard = true;
                    self.entry = Some(entry);
                }
            }
            _ => self.turn_wheel(target, 1.0),
        }
    }

    fn wheel_number(&self, target: WheelTarget) -> Option<(f32, f32, f32, f32)> {
        let shape = match (self.stage_selected, self.current_view) {
            (Some(StageItem::Shape(i)), Some(view)) => self.show.views.get(&view).and_then(|v| v.shapes.get(i)),
            _ => None,
        };
        let low = |s: &crate::show::StageShape, floor: f32| if s.kind == ShapeKind::Line { -1.0 } else { floor };
        match target {
            WheelTarget::ShapeWidth => shape.map(|s| (s.size.x, low(s, 0.0), 2.0, 0.005)),
            WheelTarget::ShapeHeight => shape.map(|s| (s.size.y, low(s, 0.005), 2.0, 0.005)),
            WheelTarget::ShapeLine => shape.map(|s| (s.width, 1.0, 20.0, 1.0)),
            WheelTarget::World(axis) => self.world_number(axis),
            WheelTarget::Sheet(slot) => self.sheet_number(slot),
            _ => None,
        }
    }

    fn open_wheel_number(&mut self, target: WheelTarget) {
        if matches!(target, WheelTarget::Channel(_) | WheelTarget::Param(_)) {
            self.open_wheel_value(target);
            return;
        }
        let Some((value, min, max, _)) = self.wheel_number(target) else {
            self.message = Err(format!("{} has no value to type", self.wheel_text(target).0));
            return;
        };
        let name = self.wheel_text(target).0;
        let number = |v: f32| crate::show::value_text(v / 100.0);
        self.entry = Some(Entry::numbers(Field::WheelValue(target), format!("{name} ({} to {})", number(min), number(max)), number(value)));
    }

    pub(super) fn set_wheel_number(&mut self, target: WheelTarget, text: &str) -> Result<(), String> {
        let Some((value, min, max, unit)) = self.wheel_number(target) else { return Err("That value is gone".into()) };
        let range = format!("Type a value from {} to {}", crate::show::value_text(min / 100.0), crate::show::value_text(max / 100.0));
        let wanted: f32 = text.parse().map_err(|_| range.clone())?;
        if !(min..=max).contains(&wanted) {
            return Err(range);
        }
        self.checkpoint();
        self.turn_wheel(target, (wanted - value) / unit);
        Ok(())
    }

    fn wheel(&mut self, ui: &mut Ui, slot: usize, target: Option<WheelTarget>) {
        ui.vertical(|ui| {
            ui.set_width(WHEEL);
            let (name, value) = target.map(|t| self.wheel_text(t)).unwrap_or_default();
            let colour = target.map_or(DIM, |t| self.wheel_colour(t));
            let (rect, response) = ui.allocate_exact_size(vec2(WHEEL, 54.0), Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Wheel {} value", slot + 1)));
            let steps = super::setup::value_steps(ui, &response);
            if steps != 0.0
                && let Some(target) = target
            {
                self.turn_wheel(target, steps);
            }
            let painter = ui.painter();
            let header = Rect::from_min_size(rect.min, vec2(WHEEL, 22.0));
            painter.rect(rect, 4.0, PANEL2, Stroke::new(1.0, if target.is_some() { ACCENT.gamma_multiply(0.6) } else { LINE }), StrokeKind::Inside);
            painter.rect_filled(header.shrink(1.0), CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, PANEL3);
            painter.text(header.center(), Align2::CENTER_CENTER, &name, FontId::proportional(13.0), TEXT);
            painter.text(pos2(rect.center().x, rect.bottom() - 15.0), Align2::CENTER_CENTER, if target.is_some() { value.as_str() } else { "" }, FontId::monospace(15.0), colour);
            if response.clicked()
                && let Some(target) = target
            {
                self.open_wheel_value(target);
            }
            if response.secondary_clicked()
                && let Some(target) = target
            {
                self.open_wheel_number(target);
            }

            let (rect, response) = ui.allocate_exact_size(vec2(WHEEL, WHEEL - 10.0), Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Wheel {}", slot + 1)));
            let painter = ui.painter();
            let knob = rect.center();
            let turn = self.wheel_turn[slot];
            painter.circle(knob, 50.0, BG, Stroke::new(2.0, if response.dragged() { ACCENT } else { ACCENT.gamma_multiply(0.45) }));
            painter.circle(knob, 36.0, PANEL3, Stroke::new(1.0, Color32::from_gray(70)));
            for tick in 0..24 {
                let angle = turn + tick as f32 * std::f32::consts::TAU / 24.0;
                let direction = vec2(angle.cos(), angle.sin());
                painter.line_segment([knob + direction * 28.0, knob + direction * 34.0], Stroke::new(2.0, Color32::from_gray(if tick == 0 { 230 } else { 90 })));
            }
            for (offset, points) in [
                (vec2(0.0, -44.0), [vec2(-6.0, 4.0), vec2(6.0, 4.0), vec2(0.0, -4.0)]),
                (vec2(0.0, 44.0), [vec2(-6.0, -4.0), vec2(6.0, -4.0), vec2(0.0, 4.0)]),
                (vec2(-44.0, 0.0), [vec2(4.0, -6.0), vec2(4.0, 6.0), vec2(-4.0, 0.0)]),
                (vec2(44.0, 0.0), [vec2(-4.0, -6.0), vec2(-4.0, 6.0), vec2(4.0, 0.0)]),
            ] {
                let center = knob + offset;
                painter.add(egui::Shape::convex_polygon(points.iter().map(|p| center + *p).collect(), ACCENT.gamma_multiply(0.8), Stroke::NONE));
            }
            let Some(target) = target else { return };
            if response.drag_started() {
                self.wheel_accum = vec2(0.0, 0.0);
            }
            let mut steps = 0.0;
            if response.dragged() {
                let delta = response.drag_delta();
                self.wheel_accum += vec2(delta.x / 24.0, -delta.y / 6.0);
                let (big, small) = (self.wheel_accum.x.trunc(), self.wheel_accum.y.trunc());
                self.wheel_accum -= vec2(big, small);
                steps += big * 10.0 + small;
            }
            if response.hovered() {
                steps += ui.input(|i| i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum::<f32>());
            }
            if steps != 0.0 {
                self.wheel_turn[slot] += steps * 0.08;
                self.turn_wheel(target, steps);
            }
        });
    }

    pub(super) fn wheels_drawer(&mut self, ctx: &egui::Context) {
        if !self.wheels_open {
            self.wheels_rect = Rect::NOTHING;
            return;
        }
        let anchor = self.wheels_button;
        let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, ACCENT)).corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 }).inner_margin(egui::Margin::same(12));
        let pivot = pos2(anchor.left() - 6.0, anchor.bottom());
        let area = Self::drawer_area(ctx, "wheels-drawer", pivot).show(ctx, |ui| {
            super::unclip(ui);
            frame.show(ui, |ui| {
                super::steady(ui, "wheels", |ui| {
                    ui.set_width(WHEELS_WIDTH);
                    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                    self.wheels_body(ui);
                })
            });
        });
        self.wheels_rect = Self::fit_drawer(ctx, &area.response, pivot);
    }

    pub(super) fn wheels_body(&mut self, ui: &mut Ui) {
        let effect = self.effect_wheels().is_some();
        let attributes = self.selected_attributes();
        let current = self.wheel_attribute.filter(|a| attributes.contains(a)).or(attributes.first().copied());
        ui.horizontal(|ui| {
            let width = ((WHEELS_WIDTH - GAP * 6.0) / 7.0).max(60.0);
            for attribute in &attributes {
                let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Wheels {}", attribute.name())));
                let selected = !effect && current == Some(*attribute);
                let painter = ui.painter();
                painter.rect(rect, 4.0, if selected { PANEL3 } else { PANEL2 }, Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else { LINE }), StrokeKind::Inside);
                let mark = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(rect.width() - 8.0, 3.0));
                painter.rect_filled(mark, 1.0, if self.attribute_touched(*attribute) { PROGRAMMER } else { Color32::from_gray(80) });
                painter.text(rect.left_top() + vec2(5.0, 8.0), Align2::LEFT_TOP, attribute.index().to_string(), FontId::monospace(10.0), DIM);
                painter.text(rect.center() + vec2(0.0, 4.0), Align2::CENTER_CENTER, attribute.name(), FontId::proportional(14.0), if selected { ACCENT } else { TEXT });
                if response.clicked() {
                    self.wheel_attribute = Some(*attribute);
                    self.wheel_page = 0;
                    if effect {
                        self.open_effects(false);
                    }
                }
            }
        });
        let (_, pages) = self.wheel_pages();
        let page = self.wheel_page.min(pages.len().saturating_sub(1));
        self.wheel_page = page;
        ui.horizontal(|ui| {
            let button = vec2(118.0, 44.0);
            if self.world_edit {
                use super::stage3d::{ALIGNS, Axis, WorldTool};
                let axis = ui.add(egui::Button::new(RichText::new(self.world_axis.name()).size(14.0).color(ACCENT)).min_size(button));
                axis.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Axis"));
                if axis.clicked() {
                    self.world_axis = match self.world_axis {
                        Axis::Local => Axis::Group,
                        Axis::Group => Axis::World,
                        Axis::World => Axis::Local,
                    };
                }
                let mut tools: Vec<(WorldTool, String)> = vec![(WorldTool::Move, "MOVE".into()), (WorldTool::Rotate, "ROTATE".into())];
                tools.extend(ALIGNS.iter().enumerate().map(|(i, name)| (WorldTool::Align(i as u8), format!("ALIGN {name}"))));
                for (tool, name) in tools {
                    let width = if matches!(tool, WorldTool::Align(_)) { 62.0 } else { 74.0 };
                    let response = ui.add(egui::Button::selectable(self.world_tool == tool, RichText::new(&name).size(12.0)).min_size(vec2(width, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
                    if response.clicked() {
                        self.world_tool_select(tool);
                    }
                }
            } else if effect {
                let count = self.effect_edit.and_then(|id| self.show.effect(id)).map_or(1, |e| e.layers.len());
                let layer = format!("Effect layer\n{} of {count}", self.effect_layer + 1);
                let response = ui.add(egui::Button::new(RichText::new(layer).size(13.0).color(GREEN)).min_size(button));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Effect layer"));
                if response.clicked() {
                    self.effect_layer = (self.effect_layer + 1) % count.max(1);
                }
                for (index, name) in ["Form", "Speed", "Phase", "Attack"].into_iter().enumerate() {
                    let response = ui.add(egui::Button::selectable(page == index, RichText::new(name).size(14.0)).min_size(vec2(90.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Effect page {name}")));
                    if response.clicked() {
                        self.wheel_page = index;
                    }
                }
            } else {
                let feature = match current {
                    Some(Attribute::Colour) => "Mix Color",
                    Some(attribute) => attribute.name(),
                    None => "—",
                };
                let response = ui.add(egui::Button::new(RichText::new(feature).size(14.0)).min_size(button));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Feature"));
                if pages.len() > 1 {
                    ui.add_space(WHEELS_WIDTH - button.x - 3.0 * 40.0 - GAP * 4.0);
                    let back = ui.add_enabled(page > 0, egui::Button::new(RichText::new("<").size(15.0)).min_size(vec2(40.0, 44.0)));
                    back.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Wheel page back"));
                    if back.clicked() {
                        self.wheel_page -= 1;
                    }
                    ui.add_sized(vec2(40.0, 44.0), egui::Label::new(RichText::new(format!("{}/{}", page + 1, pages.len())).monospace().size(11.0).color(DIM)));
                    let next = ui.add_enabled(page + 1 < pages.len(), egui::Button::new(RichText::new(">").size(15.0)).min_size(vec2(40.0, 44.0)));
                    next.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Wheel page next"));
                    if next.clicked() {
                        self.wheel_page += 1;
                    }
                }
            }
        });
        let targets = pages.get(page).cloned().unwrap_or_default();
        ui.horizontal_top(|ui| {
            for slot in 0..4 {
                self.wheel(ui, slot, targets.get(slot).copied());
            }
        });
    }
}

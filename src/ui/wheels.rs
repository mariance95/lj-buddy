use egui::{Align2, Color32, CornerRadius, FontId, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use super::effects::EffectParam;
use super::stage::StageItem;
use crate::effects::{Channel, Form, Path, Phasing, Target};
use crate::show::{Attribute, ShapeKind};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT};

pub(super) const WHEEL: f32 = 128.0;
pub(super) const WHEELS_WIDTH: f32 = 4.0 * WHEEL + 3.0 * 8.0 + 76.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum WheelTarget {
    Form,
    Phasing,
    Param(EffectParam),
    Channel(Channel),
    ShapeWidth,
    ShapeHeight,
    ShapeLine,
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
        let mut channels: Vec<Channel> = self.show.fixtures.iter().filter(|f| any || self.show.is_selected(f.id)).flat_map(|f| f.kind.channels().iter().copied()).collect();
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
            WheelTarget::Form => (
                "Form".into(),
                layer.map(|l| if l.target == Target::Position { l.path.name(&self.show.forms) } else { l.form.name(&self.show.forms) }).unwrap_or_default(),
            ),
            WheelTarget::Phasing => ("Phase type".into(), layer.map(|l| l.phasing.name().to_string()).unwrap_or_default()),
            WheelTarget::Param(param) => (param.name().into(), layer.map(|l| param.text(l)).unwrap_or_default()),
            WheelTarget::Channel(channel) => {
                let value = self.show.selected_value(channel).map_or("—".into(), |v| format!("{:.0}%", v * 100.0));
                (channel.name().into(), value)
            }
            WheelTarget::ShapeWidth => ("Width".into(), shape.map_or("—".into(), |s| format!("{:.2}", s.size.x))),
            WheelTarget::ShapeHeight => ("Height".into(), shape.map_or("—".into(), |s| format!("{:.2}", s.size.y))),
            WheelTarget::ShapeLine => ("Line".into(), shape.map_or("—".into(), |s| format!("{:.0}", s.width))),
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
                if layer.target == Target::Position {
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

    fn wheel(&mut self, ui: &mut Ui, slot: usize, target: Option<WheelTarget>) {
        let (rect, response) = ui.allocate_exact_size(vec2(WHEEL, WHEEL + 22.0), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Wheel {}", slot + 1)));
        let painter = ui.painter();
        painter.rect(rect, 6.0, PANEL2, Stroke::new(1.0, if response.dragged() { ACCENT } else { LINE }), StrokeKind::Inside);
        let Some(target) = target else {
            painter.text(rect.center(), Align2::CENTER_CENTER, "—", FontId::monospace(14.0), DIM);
            return;
        };
        let (name, value) = self.wheel_text(target);
        painter.text(rect.center_top() + vec2(0.0, 6.0), Align2::CENTER_TOP, &name, FontId::proportional(13.0), DIM);
        painter.text(rect.center_top() + vec2(0.0, 22.0), Align2::CENTER_TOP, &value, FontId::monospace(14.0), TEXT);
        let knob = pos2(rect.center().x, rect.bottom() - 52.0);
        let turn = self.wheel_turn[slot];
        painter.circle(knob, 40.0, PANEL3, Stroke::new(2.0, Color32::from_gray(70)));
        for tick in 0..24 {
            let angle = turn + tick as f32 * std::f32::consts::TAU / 24.0;
            let direction = vec2(angle.cos(), angle.sin());
            painter.line_segment([knob + direction * 32.0, knob + direction * 38.0], Stroke::new(2.0, Color32::from_gray(if tick == 0 { 230 } else { 90 })));
        }
        painter.circle_filled(knob, 6.0, BG);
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
    }

    pub(super) fn wheels_drawer(&mut self, ctx: &egui::Context) {
        if !self.wheels_open {
            self.wheels_rect = egui::Rect::NOTHING;
            return;
        }
        let anchor = self.wheels_button;
        let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, ACCENT)).corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 }).inner_margin(egui::Margin::same(12));
        let area = egui::Area::new(Id::unique("wheels-drawer")).pivot(Align2::RIGHT_BOTTOM).fixed_pos(pos2(anchor.left() - 6.0, anchor.bottom())).constrain(true).show(ctx, |ui| {
            frame.show(ui, |ui| super::steady(ui, "wheels", |ui| {
                ui.set_width(WHEELS_WIDTH);
                let (title, pages) = self.wheel_pages();
                let page = self.wheel_page.min(pages.len().saturating_sub(1));
                self.wheel_page = page;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("WHEELS").monospace().color(DIM));
                    ui.label(RichText::new(&title).monospace().color(if title == "EFFECT" { GREEN } else { ACCENT }));
                    ui.label(RichText::new("up/down 1 · sideways 10").size(11.0).color(DIM));
                });
                {
                    let attributes = self.selected_attributes();
                    if !attributes.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.set_max_width(WHEELS_WIDTH);
                            let current = self.wheel_attribute.filter(|a| attributes.contains(a)).or(attributes.first().copied());
                            let enabled = self.effect_wheels().is_none() && !self.stage_edit;
                            for attribute in attributes {
                                let response = ui.add_enabled(enabled, egui::Button::selectable(current == Some(attribute), RichText::new(attribute.name()).size(14.0)).min_size(vec2(96.0, 40.0)));
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Wheels {}", attribute.name())));
                                if response.clicked() {
                                    self.wheel_attribute = Some(attribute);
                                    self.wheel_page = 0;
                                }
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    let targets = pages.get(page).cloned().unwrap_or_default();
                    for slot in 0..4 {
                        self.wheel(ui, slot, targets.get(slot).copied());
                    }
                    ui.vertical(|ui| {
                        let back = ui.add_enabled(page > 0, egui::Button::new(RichText::new("<").size(18.0)).min_size(vec2(64.0, 48.0)));
                        back.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Wheel page back"));
                        if back.clicked() {
                            self.wheel_page -= 1;
                        }
                        ui.label(RichText::new(format!("{}/{}", page + 1, pages.len().max(1))).monospace().color(DIM));
                        let next = ui.add_enabled(page + 1 < pages.len(), egui::Button::new(RichText::new(">").size(18.0)).min_size(vec2(64.0, 48.0)));
                        next.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Wheel page next"));
                        if next.clicked() {
                            self.wheel_page += 1;
                        }
                    });
                });

            }));
        });
        self.wheels_rect = area.response.rect;
    }
}

use egui::{Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::setup::{Entry, Field, value_button};
use super::{Console, Menu, Target};
use crate::effects::{Channel, CustomForm, Effect, Form, Phasing, Point, Range, Scope, scale, unscale};
use crate::show::DRAFT;
use crate::theme::{BG, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, RED, TEXT};

pub(super) const EFFECTS_WIDTH: f32 = 900.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum EffectParam {
    Speed,
    Phase,
    Width,
    Duty,
    High,
    Low,
    Attack,
    Release,
}

impl EffectParam {
    const ALL: [EffectParam; 8] =
        [EffectParam::Speed, EffectParam::Phase, EffectParam::Width, EffectParam::Duty, EffectParam::High, EffectParam::Low, EffectParam::Attack, EffectParam::Release];

    pub(super) fn name(self) -> &'static str {
        match self {
            EffectParam::Speed => "Speed",
            EffectParam::Phase => "Phase",
            EffectParam::Width => "Width",
            EffectParam::Duty => "Duty",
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
            EffectParam::Width | EffectParam::Duty => "%",
            EffectParam::High | EffectParam::Low => "",
        }
    }

    fn limits(self) -> (f32, f32) {
        match self {
            EffectParam::Speed => (0.0, 600.0),
            EffectParam::Phase => (-3600.0, 3600.0),
            EffectParam::Attack | EffectParam::Release => (0.0, 60000.0),
            EffectParam::Width => (1.0, 100.0),
            EffectParam::High | EffectParam::Low => (-100.0, 100.0),
            EffectParam::Duty => (1.0, 99.0),
        }
    }

    fn slider(self) -> (f32, f32) {
        match self {
            EffectParam::Speed => (0.0, 240.0),
            EffectParam::Phase => (0.0, 360.0),
            EffectParam::Attack | EffectParam::Release => (0.0, 5000.0),
            _ => self.limits(),
        }
    }

    fn get(self, effect: &Effect) -> Range {
        match self {
            EffectParam::Speed => effect.speed,
            EffectParam::Phase => effect.phase,
            EffectParam::Width => effect.width,
            EffectParam::Duty => effect.duty,
            EffectParam::High => effect.high,
            EffectParam::Low => effect.low,
            EffectParam::Attack => effect.attack,
            EffectParam::Release => effect.release,
        }
    }

    fn slot(self, effect: &mut Effect) -> &mut Range {
        match self {
            EffectParam::Speed => &mut effect.speed,
            EffectParam::Phase => &mut effect.phase,
            EffectParam::Width => &mut effect.width,
            EffectParam::Duty => &mut effect.duty,
            EffectParam::High => &mut effect.high,
            EffectParam::Low => &mut effect.low,
            EffectParam::Attack => &mut effect.attack,
            EffectParam::Release => &mut effect.release,
        }
    }

    pub(super) fn set(self, effect: &mut Effect, text: &str) -> Result<(), String> {
        let range = Range::parse(text).ok_or_else(|| "Type a number, or two numbers with Thru".to_string())?;
        let (min, max) = self.limits();
        if [range.from, range.to].iter().any(|v| !(min..=max).contains(v)) {
            return Err(format!("{} goes from {min} to {max}", self.name()));
        }
        *self.slot(effect) = range;
        Ok(())
    }

    fn text(self, effect: &Effect) -> String {
        self.get(effect).label(self.unit())
    }

    fn entry_text(self, effect: &Effect) -> String {
        let range = self.get(effect);
        if range.is_single() { format!("{}", range.from) } else { format!("{} Thru {}", range.from, range.to) }
    }
}

pub(super) fn graph_plot(rect: Rect) -> Rect {
    Rect::from_min_max(rect.min + vec2(44.0, 14.0), rect.max - vec2(14.0, 24.0))
}

fn labeled(response: &egui::Response, label: String) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
}

fn draw_form(painter: &Painter, rect: Rect, form: Form, duty: f32, forms: &[CustomForm], stroke: Stroke) {
    let points: Vec<Pos2> =
        (0..=48).map(|i| i as f32 / 48.0).map(|t| pos2(rect.left() + t * rect.width(), rect.center().y - form.sample(t.min(0.999), duty, forms) / 100.0 * rect.height() / 2.0)).collect();
    painter.add(Shape::line(points, stroke));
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
        painter.rect_filled(bar, 1.0, colour);
    }
}

impl Console {
    pub(super) fn open_effects(&mut self, open: bool) {
        self.effects_open = open;
        if open {
            self.programmer_open = false;
        }
        self.form_picker = false;
    }

    pub(super) fn effects_drawer(&mut self, ctx: &egui::Context) {
        if !self.effects_open {
            return;
        }
        let anchor = self.effects_button;
        let frame = egui::Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, GREEN))
            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 })
            .inner_margin(egui::Margin::same(12));
        let area = egui::Area::new(Id::unique("effects-drawer")).pivot(Align2::RIGHT_BOTTOM).fixed_pos(pos2(anchor.left() - 6.0, anchor.bottom())).constrain(true).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(EFFECTS_WIDTH);
                match self.effect_edit.filter(|id| self.show.effect(*id).is_some()) {
                    Some(id) => self.effect_editor(ui, id),
                    None => self.effect_start(ui),
                }
            });
        });
        let tab = Rect::from_min_max(pos2(anchor.left() - 7.0, anchor.top() + 8.0), pos2(anchor.left(), anchor.bottom()));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("effects-tab"))).rect_filled(tab, 0.0, GREEN);
        self.form_menu(ctx, area.response.rect);
        self.effect_store_dialog(ctx);
    }

    fn effect_start(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("EFFECTS").monospace().color(GREEN));
        let target = match self.effect_slot {
            Some(slot) => format!(" It will be stored in Effect {slot}."),
            None => String::new(),
        };
        let count = self.show.selection.len();
        ui.label(RichText::new(format!("Pick the attribute for a new effect on the {count} selected fixtures.{target}")).size(15.0));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for channel in Channel::ALL {
                let response = ui.add(egui::Button::new(RichText::new(channel.name()).size(18.0)).fill(PANEL3).min_size(vec2(200.0, 80.0)));
                labeled(&response, format!("Effect {}", channel.name()));
                if response.clicked() {
                    self.show.new_draft(channel);
                    self.effect_edit = Some(DRAFT);
                }
            }
        });
    }

    fn effect_editor(&mut self, ui: &mut Ui, id: u32) {
        let now = ui.input(|i| i.time);
        let original = self.show.effect(id).unwrap().clone();
        let mut effect = original.clone();
        let custom = match effect.form {
            Form::Custom(form) => self.show.forms.iter().find(|f| f.id == form).cloned(),
            _ => None,
        };
        let mut form = custom.clone();
        let mut open_entry = None;
        let mut toggle = false;
        let mut new = false;
        let preview = match &effect.run {
            Some(run) => run.fixtures.clone(),
            None => self.show.effect_targets(id),
        };

        ui.horizontal(|ui| {
            let title = if id == DRAFT { "NEW EFFECT".to_string() } else { format!("EFFECT {id}") };
            ui.label(RichText::new(title).monospace().color(GREEN));
            if value_button(ui, &effect.name, "Effect name".into(), vec2(200.0, 44.0)).clicked() {
                open_entry = Some(Entry::letters(Field::EffectName(id), "Effect name", effect.name.clone()));
            }
            for channel in Channel::ALL {
                let response = ui.add(egui::Button::selectable(effect.channel == channel, RichText::new(channel.name()).size(15.0)).min_size(vec2(84.0, 44.0)));
                labeled(&response, format!("Effect {}", channel.name()));
                if response.clicked() {
                    effect.channel = channel;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("New").size(15.0)).min_size(vec2(80.0, 44.0))).clicked() {
                    new = true;
                }
                let (text, fill, ink) = if effect.running() { ("Stop", GREEN, BG) } else { ("Go", PANEL3, TEXT) };
                let go = ui.add(egui::Button::new(RichText::new(text).strong().size(15.0).color(ink)).fill(fill).min_size(vec2(100.0, 44.0)));
                labeled(&go, "Run effect".into());
                toggle = go.clicked();
            });
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("SELECTION").monospace().color(DIM));
            for scope in Scope::ALL {
                if ui.add(egui::Button::selectable(effect.scope == scope, RichText::new(scope.name()).size(15.0)).min_size(vec2(110.0, 44.0))).clicked() {
                    effect.scope = scope;
                }
            }
            if effect.scope == Scope::Selective && ui.add(egui::Button::new(RichText::new("Take selection").size(15.0)).min_size(vec2(140.0, 44.0))).clicked() {
                effect.fixtures = self.show.selection.clone();
            }
            let info = match effect.scope {
                Scope::Universal => format!("Runs on the selection at Go (or every {} fixture). Preview: {}", effect.channel.name(), preview.len()),
                Scope::Selective => format!("Only its own {} fixtures", effect.fixtures.len()),
            };
            ui.label(RichText::new(info).color(DIM));
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("FORM").monospace().color(DIM));
            let (rect, response) = ui.allocate_exact_size(vec2(210.0, 44.0), Sense::click());
            labeled(&response, "Form".into());
            let painter = ui.painter();
            let open = self.form_picker;
            painter.rect(rect, 4.0, if open { PANEL3 } else { PANEL2 }, Stroke::new(1.0, if open { GREEN } else { LINE }), StrokeKind::Inside);
            let thumb = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(56.0, 28.0));
            draw_form(painter, thumb, effect.form, effect.duty.from, &self.show.forms, Stroke::new(2.0, GREEN));
            painter.text(pos2(thumb.right() + 10.0, rect.center().y), Align2::LEFT_CENTER, effect.form.name(&self.show.forms), FontId::proportional(15.0), TEXT);
            super::dropdown_arrow(painter, rect, DIM);
            if response.clicked() {
                self.form_picker = !self.form_picker;
                self.form_anchor = rect;
            }
            ui.add_space(20.0);
            ui.label(RichText::new("PHASE").monospace().color(DIM));
            for phasing in Phasing::ALL {
                let selected = effect.phasing == phasing;
                let (rect, response) = ui.allocate_exact_size(vec2(64.0, 44.0), Sense::click());
                labeled(&response, phasing.name().into());
                let painter = ui.painter();
                painter.rect(rect, 4.0, if selected { GREEN.gamma_multiply(0.25) } else { PANEL2 }, Stroke::new(1.0, if selected { GREEN } else { LINE }), StrokeKind::Inside);
                draw_phasing(painter, rect.shrink2(vec2(12.0, 9.0)), phasing, if selected { GREEN } else { DIM });
                if response.clicked() {
                    effect.phasing = phasing;
                }
            }
        });

        self.effect_graph(ui, &mut effect, form.as_mut(), &preview, now);

        let column = (EFFECTS_WIDTH - 16.0) / 2.0;
        let params: Vec<EffectParam> = EffectParam::ALL.into_iter().filter(|p| *p != EffectParam::Duty || effect.form == Form::Pwm).collect();
        let half = params.len().div_ceil(2);
        ui.horizontal_top(|ui| {
            for part in params.chunks(half) {
                ui.vertical(|ui| {
                    ui.set_width(column);
                    for &param in part {
                        ui.horizontal(|ui| {
                            ui.add_sized(vec2(64.0, 40.0), egui::Label::new(RichText::new(param.name()).size(14.0).color(DIM)));
                            let range = param.get(&effect);
                            let (min, max) = param.slider();
                            let mut value = range.to.clamp(min, max);
                            ui.spacing_mut().slider_width = column - 64.0 - 150.0 - 24.0;
                            let slider = ui.add(egui::Slider::new(&mut value, min..=max).show_value(false));
                            labeled(&slider, format!("{} slider", param.name()));
                            if slider.changed() {
                                let slot = param.slot(&mut effect);
                                if range.is_single() {
                                    *slot = Range::single(value.round());
                                } else {
                                    slot.to = value.round();
                                }
                            }
                            if value_button(ui, param.text(&effect), param.name().into(), vec2(150.0, 40.0)).clicked() {
                                let (min, max) = param.limits();
                                let title = format!("{} ({min} to {max}{}; Thru spreads it over the fixtures)", param.name(), param.unit());
                                open_entry = Some(Entry::range(Field::EffectValue(id, param), title, param.entry_text(&effect)));
                            }
                        });
                    }
                });
            }
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let store = ui.add(egui::Button::new(RichText::new("Store").strong().size(16.0).color(TEXT)).fill(RED).min_size(vec2(140.0, 48.0)));
            labeled(&store, "Store effect".into());
            if store.clicked() {
                match self.effect_slot {
                    Some(slot) if id == DRAFT => self.store_effect_into(slot),
                    _ => self.effect_store_open = true,
                }
            }
            if id == DRAFT {
                ui.label(RichText::new("Not stored yet").color(DIM));
            }
        });

        if self.effect_edit == Some(id) && effect != original {
            *self.show.effect_mut(id).unwrap() = effect;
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
        if toggle {
            self.message = self.show.toggle_effect(id, now);
        }
        if new {
            self.show.discard_draft();
            self.effect_edit = None;
            self.effect_slot = None;
        }
    }

    fn form_menu(&mut self, ctx: &egui::Context, drawer: Rect) {
        if !self.form_picker {
            return;
        }
        let Some(id) = self.effect_edit else { return };
        let Some(effect) = self.show.effect(id) else { return };
        let (current, duty) = (effect.form, effect.duty.from);
        let forms: Vec<Form> = Form::BUILT_IN.into_iter().chain(self.show.forms.iter().map(|f| Form::Custom(f.id))).collect();
        let mut chosen = None;
        let mut add = false;
        let area = egui::Area::new(Id::unique("form-picker")).order(egui::Order::Foreground).fixed_pos(self.form_anchor.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.horizontal_wrapped(|ui| {
                    for form in &forms {
                        let (rect, response) = ui.allocate_exact_size(vec2(124.0, 74.0), Sense::click());
                        labeled(&response, format!("Form {}", form.name(&self.show.forms)));
                        let painter = ui.painter();
                        let selected = *form == current;
                        painter.rect(rect, 4.0, if selected { GREEN.gamma_multiply(0.25) } else { PANEL2 }, Stroke::new(1.0, if selected { GREEN } else { LINE }), StrokeKind::Inside);
                        draw_form(painter, Rect::from_min_size(rect.min + vec2(10.0, 8.0), vec2(104.0, 36.0)), *form, duty, &self.show.forms, Stroke::new(2.0, GREEN));
                        painter.text(rect.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, form.name(&self.show.forms), FontId::proportional(13.0), TEXT);
                        if let Form::Custom(custom) = form
                            && (self.long_press(ui, &response, Target::Form(*custom)) || response.secondary_clicked())
                        {
                            self.menu = Some(Menu { target: Target::Form(*custom), anchor: rect });
                        }
                        if response.clicked() {
                            if self.long_pressed {
                                self.long_pressed = false;
                            } else {
                                chosen = Some(*form);
                            }
                        }
                    }
                    let (rect, response) = ui.allocate_exact_size(vec2(124.0, 74.0), Sense::click());
                    labeled(&response, "New custom form".into());
                    ui.painter().rect(rect, 4.0, PANEL3, Stroke::new(1.0, GREEN), StrokeKind::Inside);
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+ Custom", FontId::proportional(15.0), GREEN);
                    add = response.clicked();
                });
                ui.label(RichText::new("Hold a custom form to delete it").size(12.0).color(DIM));
            });
        });
        if add {
            chosen = Some(Form::Custom(self.show.add_form()));
        }
        if let Some(form) = chosen {
            self.show.effect_mut(id).unwrap().form = form;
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
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0)).min_size(vec2(48.0, 44.0)));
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
                        let fill = if response.hovered() { PANEL3 } else if name.is_some() { PANEL2 } else { BG };
                        painter.rect(rect, 4.0, fill, Stroke::new(1.0, if name.is_some() { GREEN } else { LINE }), StrokeKind::Inside);
                        painter.text(rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, slot.to_string(), FontId::monospace(10.0), DIM);
                        if let Some(name) = name {
                            painter.text(rect.left_bottom() + vec2(5.0, -4.0), Align2::LEFT_BOTTOM, name, FontId::proportional(12.0), TEXT);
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

    fn effect_graph(&mut self, ui: &mut Ui, effect: &mut Effect, form: Option<&mut CustomForm>, preview: &[u32], now: f64) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::click_and_drag());
        labeled(&response, "Effect shape".into());
        let plot = graph_plot(rect);
        let painter = ui.painter_at(rect);
        painter.rect(rect, 6.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let to_screen = |x: f32, y: f32| pos2(plot.left() + x / 360.0 * plot.width(), plot.center().y - y / 100.0 * plot.height() / 2.0);
        let from_screen = |p: Pos2| {
            let x = ((p.x - plot.left()) / plot.width() * 360.0).clamp(0.0, 360.0);
            let y = ((plot.center().y - p.y) / (plot.height() / 2.0) * 100.0).clamp(-100.0, 100.0);
            (x, y)
        };
        let params = effect.params(0, preview.len().max(1));

        let grid = Stroke::new(1.0, Color32::from_gray(38));
        for x in [0.0, 90.0, 180.0, 270.0, 360.0] {
            painter.line_segment([to_screen(x, -100.0), to_screen(x, 100.0)], grid);
            painter.text(to_screen(x, -100.0) + vec2(0.0, 5.0), Align2::CENTER_TOP, format!("{x:.0}°"), FontId::monospace(10.0), DIM);
        }
        for y in [-100.0, -50.0, 0.0, 50.0, 100.0] {
            painter.line_segment([to_screen(0.0, y), to_screen(360.0, y)], if y == 0.0 { Stroke::new(1.0, Color32::from_gray(60)) } else { grid });
            painter.text(to_screen(0.0, y) - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format!("{y:.0}"), FontId::monospace(10.0), DIM);
        }
        for (value, name) in [(params.high, "High"), (params.low, "Low")] {
            let y = to_screen(0.0, value).y;
            painter.extend(Shape::dashed_line(&[pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, GREEN.gamma_multiply(0.5)), 6.0, 4.0));
            painter.text(pos2(plot.right() - 4.0, y - 3.0), Align2::RIGHT_BOTTOM, name, FontId::monospace(10.0), GREEN.gamma_multiply(0.8));
        }
        if params.width < 100.0 {
            let x = to_screen(params.width * 3.6, 0.0).x;
            painter.extend(Shape::dashed_line(&[pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, DIM), 4.0, 4.0));
        }

        let forms: Vec<CustomForm> = match &form {
            Some(f) => self.show.forms.iter().map(|g| if g.id == f.id { (**f).clone() } else { g.clone() }).collect(),
            None => self.show.forms.clone(),
        };
        let curve: Vec<Pos2> = (0..=360).map(|x| x as f32).map(|x| to_screen(x, effect.value(&params, x, &forms))).collect();
        painter.add(Shape::line(curve, Stroke::new(2.5, GREEN)));

        let count = preview.len();
        let elapsed = effect.run.as_ref().map_or(now, |r| now - r.started);
        for (index, id) in preview.iter().enumerate() {
            let (x, value) = effect.sample(index, count, elapsed, &forms);
            let at = to_screen(x, value);
            painter.circle(at, 5.0, Color32::from_rgb(92, 203, 255), Stroke::new(1.0, Color32::BLACK));
            if count <= 16 {
                painter.text(at + vec2(0.0, -8.0), Align2::CENTER_BOTTOM, id.to_string(), FontId::monospace(10.0), TEXT);
            }
        }

        let Some(form) = form else { return };
        let stretch = (params.width / 100.0).max(0.01);
        let handles: Vec<Pos2> = form.points.iter().map(|p| to_screen(p.x * stretch, scale(&params, p.y))).collect();
        for (index, handle) in handles.iter().enumerate() {
            let active = self.point_drag == Some(index);
            painter.circle(*handle, if active { 10.0 } else { 8.0 }, if active { GREEN } else { TEXT }, Stroke::new(2.0, Color32::BLACK));
        }
        let hint = format!("{}: tap to add a point, tap a point to remove it, drag to move it", form.name);
        painter.text(plot.left_top() + vec2(6.0, 2.0), Align2::LEFT_TOP, hint, FontId::proportional(12.0), DIM);
        let nearest = |pos: Pos2| handles.iter().enumerate().map(|(i, h)| (i, h.distance(pos))).filter(|(_, d)| *d < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let point_at = |pos: Pos2| {
            let (x, value) = from_screen(pos);
            Point { x: (x / stretch).clamp(0.0, 360.0).round(), y: unscale(&params, value).round() }
        };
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

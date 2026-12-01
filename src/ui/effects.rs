use egui::{Align, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use super::programmer::Function;
use super::setup::{Entry, Field, accent_button, value_button};
use crate::effects::{Channel, Effect, Form, Phasing, Point, Scope};
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL3, TEXT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum EffectParam {
    Speed,
    Attack,
    Release,
    Width,
    High,
    Low,
    Duty,
}

impl EffectParam {
    const ALL: [EffectParam; 7] = [EffectParam::Speed, EffectParam::Attack, EffectParam::Release, EffectParam::Width, EffectParam::High, EffectParam::Low, EffectParam::Duty];

    fn name(self) -> &'static str {
        match self {
            EffectParam::Speed => "Speed",
            EffectParam::Attack => "Attack",
            EffectParam::Release => "Release",
            EffectParam::Width => "Width",
            EffectParam::High => "High",
            EffectParam::Low => "Low",
            EffectParam::Duty => "Duty",
        }
    }

    fn unit(self) -> &'static str {
        match self {
            EffectParam::Speed => " BPM",
            EffectParam::Attack | EffectParam::Release => " ms",
            EffectParam::Width | EffectParam::Duty => "%",
            EffectParam::High | EffectParam::Low => "",
        }
    }

    fn range(self) -> (f32, f32) {
        match self {
            EffectParam::Speed => (0.0, 600.0),
            EffectParam::Attack | EffectParam::Release => (0.0, 60000.0),
            EffectParam::Width => (1.0, 100.0),
            EffectParam::High | EffectParam::Low => (-100.0, 100.0),
            EffectParam::Duty => (1.0, 99.0),
        }
    }

    fn get(self, effect: &Effect) -> f32 {
        match self {
            EffectParam::Speed => effect.speed,
            EffectParam::Attack => effect.attack as f32,
            EffectParam::Release => effect.release as f32,
            EffectParam::Width => effect.width,
            EffectParam::High => effect.high,
            EffectParam::Low => effect.low,
            EffectParam::Duty => effect.duty,
        }
    }

    pub(super) fn set(self, effect: &mut Effect, value: f32) -> Result<(), String> {
        let (min, max) = self.range();
        if !(min..=max).contains(&value) {
            return Err(format!("{} goes from {min} to {max}", self.name()));
        }
        match self {
            EffectParam::Speed => effect.speed = value,
            EffectParam::Attack => effect.attack = value.round() as u32,
            EffectParam::Release => effect.release = value.round() as u32,
            EffectParam::Width => effect.width = value,
            EffectParam::High => effect.high = value,
            EffectParam::Low => effect.low = value,
            EffectParam::Duty => effect.duty = value,
        }
        Ok(())
    }

    fn text(self, effect: &Effect) -> String {
        let value = self.get(effect);
        let number = if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") };
        format!("{number}{}", self.unit())
    }
}

pub(super) fn graph_plot(rect: Rect) -> Rect {
    Rect::from_min_max(rect.min + vec2(44.0, 14.0), rect.max - vec2(14.0, 24.0))
}

fn labeled(response: &egui::Response, label: String) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
}

impl Console {
    pub(super) fn effects_window(&mut self, ctx: &egui::Context) {
        let mut open = self.effects_open;
        egui::Window::new("Effects")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().min + vec2(30.0, 84.0))
            .show(ctx, |ui| {
                ui.set_width(1000.0);
                ui.horizontal_top(|ui| {
                    self.effect_list(ui);
                    ui.separator();
                    ui.vertical(|ui| match self.effect_edit.filter(|id| self.show.effect(*id).is_some()) {
                        Some(id) => self.effect_editor(ui, id),
                        None => {
                            ui.add_space(40.0);
                            ui.label(RichText::new("Select fixtures and tap + New effect to start").size(16.0).color(DIM));
                        }
                    });
                });
            });
        self.effects_open = open;
    }

    fn effect_list(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        ui.vertical(|ui| {
            ui.set_width(230.0);
            ui.label(RichText::new("EFFECTS").monospace().color(DIM));
            let list: Vec<(u32, String, bool)> = self.show.effects.iter().map(|e| (e.id, e.name.clone(), e.run.as_ref().is_some_and(|r| r.released.is_none()))).collect();
            egui::ScrollArea::vertical().id_salt("effect-list").max_height(500.0).show(ui, |ui| {
                for (id, name, running) in list {
                    ui.horizontal(|ui| {
                        let row = ui.add(egui::Button::selectable(self.effect_edit == Some(id), RichText::new(&name).size(15.0)).min_size(vec2(150.0, 48.0)));
                        labeled(&row, format!("Effect {id} select"));
                        if row.clicked() {
                            self.effect_tapped(id);
                        }
                        let go = self.go_button(ui, running, vec2(68.0, 48.0));
                        labeled(&go, format!("Effect {id} go"));
                        if go.clicked() {
                            self.toggle_effect(id, now);
                        }
                    });
                }
            });
            if accent_button(ui, "+ New effect", vec2(226.0, 52.0)).clicked() {
                let id = self.show.add_effect();
                self.effect_edit = Some(id);
                self.message = Ok(format!("Effect {id} created from {} selected fixtures", self.show.selection.len()));
            }
        });
    }

    fn go_button(&self, ui: &mut Ui, running: bool, size: egui::Vec2) -> egui::Response {
        let (text, fill, ink) = if running { ("Stop", ACCENT, BG) } else { ("Go", PANEL3, TEXT) };
        ui.add(egui::Button::new(RichText::new(text).strong().size(15.0).color(ink)).fill(fill).min_size(size))
    }

    fn effect_tapped(&mut self, id: u32) {
        let Some(function) = self.function else {
            self.effect_edit = Some(id);
            return;
        };
        let name = self.show.effect(id).map(|e| e.name.clone()).unwrap_or_default();
        match function {
            Function::Delete => {
                self.show.remove_effect(id);
                if self.effect_edit == Some(id) {
                    self.effect_edit = None;
                }
                self.message = Ok(format!("{name} deleted"));
            }
            Function::Label => self.entry = Some(Entry::letters(Field::EffectName(id), format!("Name for {name}"), name)),
            Function::Copy => {
                self.effect_edit = self.show.copy_effect(id);
                self.message = Ok(format!("{name} copied"));
            }
            Function::Store | Function::Move => {
                self.message = Err(format!("{} works on presets", function.name()));
                return;
            }
        }
        self.function = None;
        self.function_source = None;
    }

    fn toggle_effect(&mut self, id: u32, now: f64) {
        let Some(effect) = self.show.effect(id) else { return };
        let name = effect.name.clone();
        if effect.run.as_ref().is_some_and(|r| r.released.is_none()) {
            self.show.stop_effect(id, now);
            self.message = Ok(format!("{name} stopped"));
        } else {
            self.message = self.show.start_effect(id, now).map(|count| format!("{name} running on {count} fixtures"));
        }
    }

    fn effect_editor(&mut self, ui: &mut Ui, id: u32) {
        let now = ui.input(|i| i.time);
        let original = self.show.effect(id).unwrap().clone();
        let mut effect = original.clone();
        let mut open_entry = None;
        let mut toggle = false;
        let preview = match &effect.run {
            Some(run) => run.fixtures.clone(),
            None => self.show.effect_targets(id),
        };

        ui.horizontal(|ui| {
            if value_button(ui, &effect.name, "Effect name".into(), vec2(220.0, 48.0)).clicked() {
                open_entry = Some(Entry::letters(Field::EffectName(id), "Effect name", effect.name.clone()));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("ATTRIBUTE").monospace().color(DIM));
            for channel in Channel::ALL {
                let response = ui.add(egui::Button::selectable(effect.channel == channel, RichText::new(channel.name()).size(15.0)).min_size(vec2(90.0, 48.0)));
                labeled(&response, format!("Effect {}", channel.name()));
                if response.clicked() {
                    effect.channel = channel;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let running = effect.run.as_ref().is_some_and(|r| r.released.is_none());
                let go = self.go_button(ui, running, vec2(120.0, 48.0));
                labeled(&go, "Run effect".into());
                toggle = go.clicked();
            });
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("SELECTION").monospace().color(DIM));
            for scope in Scope::ALL {
                if ui.add(egui::Button::selectable(effect.scope == scope, RichText::new(scope.name()).size(15.0)).min_size(vec2(120.0, 48.0))).clicked() {
                    effect.scope = scope;
                }
            }
            if effect.scope == Scope::Selective {
                let take = ui.add(egui::Button::new(RichText::new("Take selection").size(15.0)).min_size(vec2(150.0, 48.0)));
                if take.clicked() {
                    effect.fixtures = self.show.selection.clone();
                }
            }
        });
        let info = match effect.scope {
            Scope::Universal => format!(
                "Runs on whatever is selected when it starts, spread 0–360° in selection order. With nothing selected it runs on every fixture with {}. Preview: {} fixtures.",
                effect.channel.name(),
                preview.len()
            ),
            Scope::Selective => {
                let ids: Vec<String> = effect.fixtures.iter().take(16).map(|id| id.to_string()).collect();
                let more = if effect.fixtures.len() > 16 { " …" } else { "" };
                format!("Only runs on its own {} fixtures: {}{more}", effect.fixtures.len(), ids.join(", "))
            }
        };
        ui.label(RichText::new(info).color(DIM));

        ui.horizontal(|ui| {
            ui.label(RichText::new("FORM").monospace().color(DIM));
            for form in Form::ALL {
                if ui.add(egui::Button::selectable(effect.form == form, RichText::new(form.name()).size(15.0)).min_size(vec2(92.0, 48.0))).clicked() {
                    effect.form = form;
                }
            }
        });

        self.effect_graph(ui, &mut effect, &preview, now);

        ui.horizontal(|ui| {
            ui.label(RichText::new("PHASE").monospace().color(DIM));
            for phasing in Phasing::ALL {
                if ui.add(egui::Button::selectable(effect.phasing == phasing, RichText::new(phasing.name()).size(15.0)).min_size(vec2(130.0, 48.0))).clicked() {
                    effect.phasing = phasing;
                }
            }
        });

        ui.horizontal(|ui| {
            for param in EffectParam::ALL {
                if param == EffectParam::Duty && effect.form != Form::Pwm {
                    continue;
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new(param.name().to_uppercase()).monospace().size(11.0).color(DIM));
                    if value_button(ui, param.text(&effect), param.name().into(), vec2(104.0, 48.0)).clicked() {
                        let (min, max) = param.range();
                        let title = format!("{} ({min} to {max}{})", param.name(), param.unit());
                        open_entry = Some(Entry::numbers(Field::EffectValue(id, param), title, format!("{}", param.get(&effect))));
                    }
                });
            }
        });

        if effect != original {
            *self.show.effect_mut(id).unwrap() = effect;
        }
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        }
        if toggle {
            self.toggle_effect(id, now);
        }
    }

    fn effect_graph(&mut self, ui: &mut Ui, effect: &mut Effect, preview: &[u32], now: f64) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::click_and_drag());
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

        let grid = Stroke::new(1.0, Color32::from_gray(38));
        for x in [0.0, 90.0, 180.0, 270.0, 360.0] {
            painter.line_segment([to_screen(x, -100.0), to_screen(x, 100.0)], grid);
            painter.text(to_screen(x, -100.0) + vec2(0.0, 5.0), Align2::CENTER_TOP, format!("{x:.0}°"), FontId::monospace(10.0), DIM);
        }
        for y in [-100.0, -50.0, 0.0, 50.0, 100.0] {
            painter.line_segment([to_screen(0.0, y), to_screen(360.0, y)], if y == 0.0 { Stroke::new(1.0, Color32::from_gray(60)) } else { grid });
            painter.text(to_screen(0.0, y) - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format!("{y:.0}"), FontId::monospace(10.0), DIM);
        }
        for (value, name) in [(effect.high, "High"), (effect.low, "Low")] {
            let y = to_screen(0.0, value).y;
            let line = Shape::dashed_line(&[pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, ACCENT.gamma_multiply(0.5)), 6.0, 4.0);
            painter.extend(line);
            painter.text(pos2(plot.right() - 4.0, y - 3.0), Align2::RIGHT_BOTTOM, name, FontId::monospace(10.0), ACCENT.gamma_multiply(0.8));
        }
        if effect.width < 100.0 {
            let x = to_screen(effect.width * 3.6, 0.0).x;
            painter.extend(Shape::dashed_line(&[pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, DIM), 4.0, 4.0));
            painter.text(pos2(x + 4.0, plot.top()), Align2::LEFT_TOP, format!("width {:.0}%", effect.width), FontId::monospace(10.0), DIM);
        }

        let curve: Vec<Pos2> = (0..=360).map(|x| x as f32).map(|x| to_screen(x, effect.value(x))).collect();
        painter.add(Shape::line(curve, Stroke::new(2.5, ACCENT)));

        let count = preview.len();
        let elapsed = effect.run.as_ref().map_or(now, |r| now - r.started);
        for (index, id) in preview.iter().enumerate() {
            let x = effect.position(index, count, elapsed);
            let at = to_screen(x, effect.value(x));
            painter.circle(at, 5.0, Color32::from_rgb(92, 203, 255), Stroke::new(1.0, Color32::BLACK));
            if count <= 16 {
                painter.text(at + vec2(0.0, -8.0), Align2::CENTER_BOTTOM, id.to_string(), FontId::monospace(10.0), TEXT);
            }
        }

        if effect.form != Form::Custom {
            return;
        }
        let stretch = (effect.width / 100.0).max(0.01);
        let handles: Vec<Pos2> = effect.points.iter().map(|p| to_screen(p.x * stretch, effect.scale(p.y))).collect();
        for (index, handle) in handles.iter().enumerate() {
            let active = self.point_drag == Some(index);
            painter.circle(*handle, if active { 10.0 } else { 8.0 }, if active { ACCENT } else { TEXT }, Stroke::new(2.0, Color32::BLACK));
        }
        painter.text(plot.left_top() + vec2(6.0, 2.0), Align2::LEFT_TOP, "Tap to add a point, tap a point to remove it, drag to move it", FontId::proportional(12.0), DIM);
        let nearest = |pos: Pos2| handles.iter().enumerate().map(|(i, h)| (i, h.distance(pos))).filter(|(_, d)| *d < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let point_at = |pos: Pos2, effect: &Effect| {
            let (x, value) = from_screen(pos);
            Point { x: (x / stretch).clamp(0.0, 360.0).round(), y: effect.unscale(value).round() }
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
            && index < effect.points.len()
        {
            let point = point_at(pos, effect);
            self.point_drag = Some(effect.move_point(index, point));
        }
        if response.drag_stopped() {
            self.point_drag = None;
        }
        if response.clicked() {
            match nearest(pos) {
                Some(index) => {
                    effect.points.remove(index);
                }
                None => {
                    let point = point_at(pos, effect);
                    effect.add_point(point);
                }
            }
        }
    }
}

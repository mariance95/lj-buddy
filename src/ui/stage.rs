use egui::{Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::Console;
use super::history::PALETTE;
use super::setup::{Entry, Field};
use crate::show::{Camera, Kind, Look, ShapeKind, StageShape, StageView};
use crate::theme::{ACCENT, BG, DIM, LINE, TEXT};

pub(super) const SNAP: f32 = 0.025;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum StageTool {
    Select,
    Text,
    Line,
    Circle,
    Square,
}

impl StageTool {
    const ALL: [StageTool; 5] = [StageTool::Select, StageTool::Text, StageTool::Line, StageTool::Circle, StageTool::Square];

    fn name(self) -> &'static str {
        match self {
            StageTool::Select => "Select",
            StageTool::Text => "Text",
            StageTool::Line => "Line",
            StageTool::Circle => "Circle",
            StageTool::Square => "Square",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum StageItem {
    Fixture(u32),
    Shape(usize),
}

fn snap(p: Pos2) -> Pos2 {
    pos2((p.x / SNAP).round() * SNAP, (p.y / SNAP).round() * SNAP)
}

fn rgb(colour: [u8; 3]) -> Color32 {
    Color32::from_rgb(colour[0], colour[1], colour[2])
}

struct Mapping {
    area: Rect,
    camera: Camera,
}

impl Mapping {
    fn at(&self, p: Pos2) -> Pos2 {
        self.area.center() + vec2((p.x - self.camera.center.x) * self.area.width(), (p.y - self.camera.center.y) * self.area.height()) * self.camera.zoom
    }

    fn from(&self, pos: Pos2) -> Pos2 {
        let d = (pos - self.area.center()) / self.camera.zoom;
        pos2(self.camera.center.x + d.x / self.area.width(), self.camera.center.y + d.y / self.area.height())
    }

    fn scale(&self, size: Vec2) -> Vec2 {
        vec2(size.x * self.area.width(), size.y * self.area.height()) * self.camera.zoom
    }
}

fn shape_hit(shape: &StageShape, map: &Mapping, pos: Pos2) -> bool {
    let origin = map.at(shape.pos);
    let size = map.scale(shape.size);
    match &shape.kind {
        ShapeKind::Line => {
            let end = origin + size;
            let length = (end - origin).length_sq().max(1.0);
            let t = ((pos - origin).dot(end - origin) / length).clamp(0.0, 1.0);
            (origin + (end - origin) * t).distance(pos) < 10.0
        }
        ShapeKind::Circle => origin.distance(pos) <= size.x.abs().max(10.0),
        ShapeKind::Square => Rect::from_two_pos(origin, origin + size).expand(4.0).contains(pos),
        ShapeKind::Text(text) => {
            let height = size.y.max(10.0);
            Rect::from_min_size(origin, vec2(text.chars().count() as f32 * height * 0.6, height)).expand(4.0).contains(pos)
        }
    }
}

fn draw_shape(painter: &egui::Painter, shape: &StageShape, map: &Mapping, selected: bool) {
    let origin = map.at(shape.pos);
    let size = map.scale(shape.size);
    let colour = rgb(shape.colour);
    let stroke = Stroke::new(shape.width.max(1.0) * map.camera.zoom, colour);
    match &shape.kind {
        ShapeKind::Line => {
            painter.line_segment([origin, origin + size], stroke);
        }
        ShapeKind::Circle => {
            painter.circle_stroke(origin, size.x.abs(), stroke);
        }
        ShapeKind::Square => {
            painter.rect_stroke(Rect::from_two_pos(origin, origin + size), 2.0, stroke, StrokeKind::Middle);
        }
        ShapeKind::Text(text) => {
            painter.text(origin, Align2::LEFT_TOP, text, FontId::proportional(size.y.max(8.0)), colour);
        }
    }
    if selected {
        let mark = match &shape.kind {
            ShapeKind::Circle => Rect::from_center_size(origin, Vec2::splat(size.x.abs() * 2.0)),
            ShapeKind::Text(text) => Rect::from_min_size(origin, vec2(text.chars().count() as f32 * size.y.max(8.0) * 0.6, size.y.max(8.0))),
            _ => Rect::from_two_pos(origin, origin + size),
        };
        painter.rect_stroke(mark.expand(6.0), 3.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
    }
}

impl Console {
    pub(super) fn current_view(&mut self) -> Option<u16> {
        let current = self.current_view.filter(|n| self.show.views.contains_key(n)).or_else(|| self.show.views.keys().next().copied());
        self.current_view = current;
        current
    }

    fn draw_icon(&self, painter: &egui::Painter, center: Pos2, look: &Look, view: &StageView, selected: bool, name: &str) -> Rect {
        let lit = look.colour.gamma_multiply(0.15 + look.dimmer * 0.85);
        let outline = Stroke::new(2.0, Color32::BLACK);
        let shape = if !view.labels.icon {
            let rect = Rect::from_center_size(center, vec2(18.0, 18.0));
            painter.rect(rect, 2.0, lit, outline, StrokeKind::Outside);
            rect
        } else {
            if look.dimmer > 0.0 {
                painter.circle_filled(center, 10.0 + look.dimmer * 14.0, look.colour.gamma_multiply(0.12 * look.dimmer));
            }
            match look.kind {
                Kind::Spot => {
                    let angle = (look.pan - 0.5) * std::f32::consts::PI * 1.5;
                    let reach = 10.0 + look.tilt * 26.0;
                    painter.line_segment([center, center + vec2(angle.sin(), angle.cos()) * reach], Stroke::new(3.0, look.colour.gamma_multiply(0.25 + look.dimmer * 0.75)));
                    painter.rect(Rect::from_center_size(center + vec2(0.0, -11.0), vec2(20.0, 5.0)), 1.0, Color32::from_gray(70), Stroke::NONE, StrokeKind::Inside);
                    painter.circle(center, 9.0, lit, outline);
                    Rect::from_center_size(center, vec2(20.0, 26.0))
                }
                Kind::Wash => {
                    painter.circle(center, 11.0, Color32::from_gray(45), outline);
                    painter.circle_filled(center, 7.5, lit);
                    Rect::from_center_size(center, vec2(22.0, 22.0))
                }
                Kind::Blinder => {
                    let rect = Rect::from_center_size(center, vec2(34.0, 16.0));
                    painter.rect(rect, CornerRadius::same(3), Color32::from_gray(45), outline, StrokeKind::Outside);
                    for x in [-8.0, 8.0] {
                        painter.circle_filled(center + vec2(x, 0.0), 5.5, lit);
                    }
                    rect
                }
            }
        };
        if selected {
            painter.rect_stroke(shape.expand(4.0), 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        if view.labels.id {
            painter.text(shape.center_top() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, look.id.to_string(), FontId::monospace(10.0), if selected { ACCENT } else { TEXT });
        }
        if view.labels.name {
            painter.text(shape.center_bottom() + vec2(0.0, 5.0), Align2::CENTER_TOP, name, FontId::proportional(10.0), DIM);
        }
        shape
    }

    pub(super) fn stage(&mut self, ui: &mut Ui) {
        let number = self.current_view();
        ui.horizontal(|ui| {
            for (text, label, factor) in [("-", "Zoom out", 1.0 / 1.25), ("+", "Zoom in", 1.25)] {
                let response = ui.add(egui::Button::new(RichText::new(text).size(18.0)).min_size(vec2(40.0, 32.0)));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                if response.clicked() {
                    self.camera.zoom = (self.camera.zoom * factor).clamp(0.5, 8.0);
                }
            }
            if ui.add(egui::Button::new(RichText::new("Fit").size(14.0)).min_size(vec2(50.0, 32.0))).clicked() {
                self.camera = Camera::default();
            }
            let title = number.and_then(|n| self.show.views.get(&n).map(|v| format!("View {n} · {}", v.name))).unwrap_or_else(|| "No view".into());
            ui.label(RichText::new(title).size(12.0).color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let setup = ui.add(egui::Button::new(RichText::new("Setup").size(14.0)).min_size(vec2(64.0, 32.0)));
                setup.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Stage setup"));
                if setup.clicked() {
                    self.stage_setup = true;
                }
                if number.is_some()
                    && ui.add(egui::Button::selectable(self.stage_edit, RichText::new("Edit").size(14.0)).min_size(vec2(64.0, 32.0))).clicked()
                    && (self.stage_edit || !self.refuse(self.view_locked(number), "The layout view"))
                {
                    self.stage_edit = !self.stage_edit;
                    self.stage_tool = StageTool::Select;
                    if self.stage_edit {
                        self.checkpoint();
                    }
                }
            });
        });
        if self.stage_edit
            && let Some(number) = number
        {
            self.stage_tools(ui, number);
        }
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Stage"));
        let area = response.rect;
        let painter = painter.with_clip_rect(area);
        painter.rect(area, 4.0, BG, Stroke::new(1.0, if self.stage_edit { ACCENT } else { LINE }), StrokeKind::Inside);
        let map = Mapping { area, camera: self.camera };
        let Some(number) = number else {
            painter.text(area.center(), Align2::CENTER_CENTER, "No views yet: select fixtures, press Store and tap a place in the Views pool", FontId::proportional(13.0), DIM);
            return;
        };
        let view = self.show.views[&number].clone();
        if self.stage_edit {
            let steps = (1.0 / SNAP) as i32;
            for i in 0..=steps {
                let v = i as f32 * SNAP;
                let colour = Color32::from_gray(if i % 4 == 0 { 40 } else { 26 });
                painter.line_segment([map.at(pos2(v, 0.0)), map.at(pos2(v, 1.0))], Stroke::new(1.0, colour));
                painter.line_segment([map.at(pos2(0.0, v)), map.at(pos2(1.0, v))], Stroke::new(1.0, colour));
            }
        }
        for (index, shape) in view.shapes.iter().enumerate() {
            draw_shape(&painter, shape, &map, self.stage_edit && self.stage_selected == Some(StageItem::Shape(index)));
        }
        let looks = self.live(ui.input(|i| i.time));
        let mut icons: Vec<(u32, Rect)> = Vec::new();
        for (id, position) in &view.fixtures {
            let (Some(look), Some(fixture)) = (looks.iter().find(|l| l.id == *id), self.show.fixture(*id)) else { continue };
            let selected = self.show.is_selected(*id) || (self.stage_edit && self.stage_selected == Some(StageItem::Fixture(*id)));
            let rect = self.draw_icon(&painter, map.at(*position), look, &view, selected, &fixture.name);
            icons.push((*id, rect));
        }

        let pointer = response.interact_pointer_pos().or_else(|| response.clicked().then(|| ui.input(|i| i.pointer.interact_pos())).flatten());
        let hit = |pos: Pos2| -> Option<StageItem> {
            icons.iter().find(|(_, r)| r.expand(6.0).contains(pos)).map(|(id, _)| StageItem::Fixture(*id)).or_else(|| {
                view.shapes.iter().enumerate().rev().find(|(_, s)| shape_hit(s, &map, pos)).map(|(i, _)| StageItem::Shape(i))
            })
        };
        if !self.stage_edit {
            if response.dragged() {
                let delta = response.drag_delta();
                self.camera.center -= vec2(delta.x / area.width(), delta.y / area.height()) / self.camera.zoom;
            }
            if response.clicked()
                && let Some(StageItem::Fixture(id)) = pointer.and_then(hit)
            {
                self.show.toggle(id);
            }
            return;
        }
        if response.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
            self.stage_drag = origin.and_then(|origin| {
                let item = hit(origin)?;
                let at = match item {
                    StageItem::Fixture(id) => view.fixtures[&id],
                    StageItem::Shape(i) => view.shapes[i].pos,
                };
                Some((item, map.from(origin) - at))
            });
            self.stage_selected = self.stage_drag.map(|(item, _)| item);
        }
        if response.dragged()
            && let Some(pos) = pointer
        {
            match self.stage_drag {
                Some((item, offset)) => {
                    let to = snap(map.from(pos) - offset);
                    let view = self.show.views.get_mut(&number).unwrap();
                    match item {
                        StageItem::Fixture(id) => {
                            view.fixtures.insert(id, to);
                        }
                        StageItem::Shape(i) => view.shapes[i].pos = to,
                    }
                }
                None => {
                    let delta = response.drag_delta();
                    self.camera.center -= vec2(delta.x / area.width(), delta.y / area.height()) / self.camera.zoom;
                }
            }
        }
        if response.drag_stopped() {
            self.stage_drag = None;
        }
        if response.clicked()
            && let Some(pos) = pointer
        {
            let at = snap(map.from(pos));
            let colour = PALETTE[self.shape_colour];
            let created = match self.stage_tool {
                StageTool::Select => None,
                StageTool::Text => Some(StageShape { kind: ShapeKind::Text("Text".into()), pos: at, size: vec2(0.0, 0.035), colour, width: 1.0 }),
                StageTool::Line => Some(StageShape { kind: ShapeKind::Line, pos: at, size: vec2(0.2, 0.0), colour, width: 3.0 }),
                StageTool::Circle => Some(StageShape { kind: ShapeKind::Circle, pos: at, size: vec2(0.05, 0.05), colour, width: 2.0 }),
                StageTool::Square => Some(StageShape { kind: ShapeKind::Square, pos: at, size: vec2(0.1, 0.08), colour, width: 2.0 }),
            };
            match created {
                Some(shape) => {
                    self.checkpoint();
                    let text = matches!(shape.kind, ShapeKind::Text(_));
                    let shapes = &mut self.show.views.get_mut(&number).unwrap().shapes;
                    shapes.push(shape);
                    let index = shapes.len() - 1;
                    self.stage_selected = Some(StageItem::Shape(index));
                    self.stage_tool = StageTool::Select;
                    if text {
                        self.entry = Some(Entry::letters(Field::ShapeText(number, index), "Text", "Text"));
                    }
                }
                None => self.stage_selected = hit(pos),
            }
        }
    }

    fn stage_tools(&mut self, ui: &mut Ui, number: u16) {
        ui.horizontal_wrapped(|ui| {
            for tool in StageTool::ALL {
                if ui.add(egui::Button::selectable(self.stage_tool == tool, RichText::new(tool.name()).size(13.0)).min_size(vec2(58.0, 30.0))).clicked() {
                    self.stage_tool = tool;
                }
            }
            ui.separator();
            for (index, colour) in PALETTE.iter().enumerate() {
                let (rect, swatch) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                swatch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Shape colour {}", index + 1)));
                let selected = self.shape_colour == index;
                ui.painter().rect(rect, 3.0, rgb(*colour), Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else { LINE }), StrokeKind::Inside);
                if swatch.clicked() {
                    self.shape_colour = index;
                    if let Some(StageItem::Shape(i)) = self.stage_selected
                        && let Some(shape) = self.show.views.get_mut(&number).and_then(|v| v.shapes.get_mut(i))
                    {
                        shape.colour = *colour;
                    }
                }
            }
            ui.separator();
            let mut change: Option<(f32, f32)> = None;
            for (text, scale, width) in [("Size -", 1.0 / 1.2, 0.0), ("Size +", 1.2, 0.0), ("Line -", 1.0, -1.0), ("Line +", 1.0, 1.0)] {
                if ui.add(egui::Button::new(RichText::new(text).size(13.0)).min_size(vec2(56.0, 30.0))).clicked() {
                    change = Some((scale, width));
                }
            }
            if let Some((scale, width)) = change
                && let Some(StageItem::Shape(i)) = self.stage_selected
                && let Some(shape) = self.show.views.get_mut(&number).and_then(|v| v.shapes.get_mut(i))
            {
                shape.size *= scale;
                shape.width = (shape.width + width).clamp(1.0, 20.0);
            }
            if ui.add(egui::Button::new(RichText::new("Rename view").size(13.0)).min_size(vec2(90.0, 30.0))).clicked() {
                let name = self.show.views[&number].name.clone();
                self.entry = Some(Entry::letters(Field::ViewName(number), "View name", name));
            }
            if ui.add(egui::Button::new(RichText::new("Remove").size(13.0).color(crate::theme::ERROR)).min_size(vec2(70.0, 30.0))).clicked() {
                self.checkpoint();
                let view = self.show.views.get_mut(&number).unwrap();
                match self.stage_selected.take() {
                    Some(StageItem::Shape(i)) if i < view.shapes.len() => {
                        view.shapes.remove(i);
                    }
                    Some(StageItem::Fixture(id)) => {
                        view.fixtures.remove(&id);
                    }
                    _ => {}
                }
            }
        });
    }

    pub(super) fn stage_setup_dialog(&mut self, ctx: &egui::Context) {
        if !self.stage_setup {
            return;
        }
        let number = self.current_view();
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("stage-setup")).show(ctx, |ui| super::steady(ui, "stage-setup", |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Stage view setup").size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT)).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                    close = response.clicked();
                });
            });
            let Some(view) = number.and_then(|n| self.show.views.get_mut(&n)) else {
                ui.label(RichText::new("Store a view first").color(DIM));
                return;
            };
            ui.label(RichText::new("LABELS").monospace().color(DIM));
            for (name, value) in [("Show ID", &mut view.labels.id), ("Show Name", &mut view.labels.name), ("Show Icon", &mut view.labels.icon)] {
                let text = format!("{name}: {}", if *value { "On" } else { "Off" });
                let response = ui.add(egui::Button::selectable(*value, RichText::new(text).size(15.0)).min_size(vec2(220.0, 46.0)));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                if response.clicked() {
                    *value = !*value;
                }
            }
        }));
        if close || modal.should_close() {
            self.stage_setup = false;
        }
    }
}

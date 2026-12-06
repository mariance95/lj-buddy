//! The Shape tool of the Stage view and the 2D view: lays the selected fixtures out on a
//! circle, a square, a polygon or a shape drawn with points.

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use super::setup::{Entry, Field, value_button, value_steps};
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL2, PANEL3, TEXT, INK};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ShapeForm {
    Circle,
    Square,
    Polygon,
    Custom,
}

impl ShapeForm {
    const ALL: [ShapeForm; 4] = [ShapeForm::Circle, ShapeForm::Square, ShapeForm::Polygon, ShapeForm::Custom];

    fn name(self) -> &'static str {
        match self {
            ShapeForm::Circle => "Circle",
            ShapeForm::Square => "Square",
            ShapeForm::Polygon => "Polygon",
            ShapeForm::Custom => "Custom",
        }
    }
}

/// The numbers of the Shape window, typed with Field::ShapeValue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ShapeParam {
    Offset,
    Size,
    Sides,
    Grid,
}

impl ShapeParam {
    pub(super) fn from_index(index: u8) -> ShapeParam {
        match index {
            0 => ShapeParam::Offset,
            1 => ShapeParam::Size,
            2 => ShapeParam::Sides,
            _ => ShapeParam::Grid,
        }
    }

    fn index(self) -> u8 {
        self as u8
    }

    fn name(self) -> &'static str {
        match self {
            ShapeParam::Offset => "Offset",
            ShapeParam::Size => "Size",
            ShapeParam::Sides => "Sides",
            ShapeParam::Grid => "Grid",
        }
    }
}

pub(super) const GRID_MAX: u8 = 16;
const CANVAS: f32 = 300.0;
const SNAP_ANGLES: f32 = 45.0;

/// The settings of the Shape window; they stay while the console runs.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct ShapeTool {
    pub(super) open: bool,
    /// The 2D view (true) or the Stage view (false).
    pub(super) flat: bool,
    form: ShapeForm,
    /// Meters between fixtures along the shape; 0 spreads them over all of it.
    offset: f32,
    /// Meters: the diameter of the circle and the polygon, the side of the square,
    /// the width of the drawing area for custom shapes.
    size: f32,
    sides: u8,
    grid: u8,
    snap_grid: bool,
    snap_angle: bool,
    /// Custom points, from -0.5 to 0.5 across the drawing area.
    points: Vec<Pos2>,
    closed: bool,
}

impl Default for ShapeTool {
    fn default() -> Self {
        Self { open: false, flat: false, form: ShapeForm::Circle, offset: 0.0, size: 6.0, sides: 3, grid: 8, snap_grid: true, snap_angle: false, points: Vec::new(), closed: false }
    }
}

impl ShapeTool {
    pub(super) fn value(&self, param: ShapeParam) -> f32 {
        match param {
            ShapeParam::Offset => self.offset,
            ShapeParam::Size => self.size,
            ShapeParam::Sides => self.sides as f32,
            ShapeParam::Grid => self.grid as f32,
        }
    }

    pub(super) fn set(&mut self, param: ShapeParam, value: f32) {
        match param {
            ShapeParam::Offset => self.offset = (value * 100.0).round().clamp(0.0, 10_000.0) / 100.0,
            ShapeParam::Size => self.size = (value * 100.0).round().clamp(1.0, 10_000.0) / 100.0,
            ShapeParam::Sides => self.sides = value.round().clamp(3.0, 64.0) as u8,
            ShapeParam::Grid => self.grid = value.round().clamp(1.0, GRID_MAX as f32) as u8,
        }
    }

    fn step(param: ShapeParam) -> f32 {
        match param {
            ShapeParam::Offset | ShapeParam::Size => 0.05,
            ShapeParam::Sides | ShapeParam::Grid => 1.0,
        }
    }

    fn text(&self, param: ShapeParam) -> String {
        match param {
            ShapeParam::Offset if self.offset <= 0.0 => "Auto".into(),
            ShapeParam::Offset | ShapeParam::Size => format!("{:.2} m", self.value(param)),
            ShapeParam::Sides => self.sides.to_string(),
            ShapeParam::Grid => format!("{0}x{0}", self.grid),
        }
    }

    /// The outline from -0.5 to 0.5, and whether it closes on itself.
    fn outline(&self) -> (Vec<Pos2>, bool) {
        let ring = |count: usize, start: f32| -> Vec<Pos2> {
            (0..count).map(|i| {
                let angle = start + i as f32 / count as f32 * std::f32::consts::TAU;
                pos2(angle.cos() * 0.5, angle.sin() * 0.5)
            }).collect()
        };
        let top = -std::f32::consts::FRAC_PI_2;
        match self.form {
            ShapeForm::Circle => (ring(96, top), true),
            ShapeForm::Square => (vec![pos2(-0.5, -0.5), pos2(0.5, -0.5), pos2(0.5, 0.5), pos2(-0.5, 0.5)], true),
            ShapeForm::Polygon => (ring(self.sides.max(3) as usize, top), true),
            ShapeForm::Custom => (self.points.clone(), self.closed),
        }
    }

    /// Where `count` fixtures go, in meters around the centre of the shape.
    pub(super) fn places(&self, count: usize) -> Vec<Pos2> {
        let (outline, closed) = self.outline();
        if count == 0 || outline.is_empty() {
            return Vec::new();
        }
        let points: Vec<Pos2> = outline.iter().map(|p| pos2(p.x * self.size, p.y * self.size)).collect();
        if points.len() == 1 {
            return vec![points[0]; count];
        }
        let mut segments: Vec<(Pos2, Pos2)> = points.windows(2).map(|w| (w[0], w[1])).collect();
        if closed {
            segments.push((points[points.len() - 1], points[0]));
        }
        let length: f32 = segments.iter().map(|(a, b)| a.distance(*b)).sum();
        if length <= f32::EPSILON {
            return vec![points[0]; count];
        }
        let distances: Vec<f32> = (0..count)
            .map(|i| {
                let i = i as f32;
                match (self.offset > 0.0, closed) {
                    (true, true) => (i * self.offset).rem_euclid(length),
                    (true, false) => ((length - (count as f32 - 1.0) * self.offset) / 2.0 + i * self.offset).clamp(0.0, length),
                    (false, true) => i * length / count as f32,
                    (false, false) if count == 1 => length / 2.0,
                    (false, false) => i * length / (count as f32 - 1.0),
                }
            })
            .collect();
        distances
            .into_iter()
            .map(|mut along| {
                for (a, b) in &segments {
                    let piece = a.distance(*b);
                    if along <= piece || std::ptr::eq(b, &segments.last().unwrap().1) {
                        let t = if piece > 0.0 { (along / piece).clamp(0.0, 1.0) } else { 0.0 };
                        return *a + (*b - *a) * t;
                    }
                    along -= piece;
                }
                points[0]
            })
            .collect()
    }

    /// A tap on the drawing area at `at` (-0.5 to 0.5): a new point, or closing the shape.
    fn add_point(&mut self, at: Pos2, near_first: bool) {
        if self.closed {
            return;
        }
        if near_first && self.points.len() >= 3 {
            self.closed = true;
            return;
        }
        let mut at = at;
        if self.snap_grid {
            let cells = self.grid.max(1) as f32;
            at = pos2(((at.x + 0.5) * cells).round() / cells - 0.5, ((at.y + 0.5) * cells).round() / cells - 0.5);
        }
        if self.snap_angle
            && let Some(last) = self.points.last().copied()
        {
            at = snap_angle(last, at);
        }
        let at = pos2(at.x.clamp(-0.5, 0.5), at.y.clamp(-0.5, 0.5));
        if self.points.last() != Some(&at) {
            self.points.push(at);
        }
    }
}

/// Keeps the length from `from` but turns it to the nearest 0, 45, 90… degrees.
fn snap_angle(from: Pos2, to: Pos2) -> Pos2 {
    let delta = to - from;
    let length = delta.length();
    if length <= f32::EPSILON {
        return to;
    }
    let step = SNAP_ANGLES.to_radians();
    let angle = (delta.y.atan2(delta.x) / step).round() * step;
    from + vec2(angle.cos(), angle.sin()) * length
}

/// A magnet: snap to the grid.
fn magnet_icon(painter: &egui::Painter, rect: Rect, colour: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(4.0, colour);
    let r = rect.width() * 0.28;
    let arc: Vec<Pos2> = (0..=16).map(|i| {
        let a = std::f32::consts::PI * i as f32 / 16.0;
        c + vec2(a.cos() * r, a.sin() * r + 2.0)
    }).collect();
    painter.add(egui::Shape::line(arc, stroke));
    for x in [-r, r] {
        painter.line_segment([c + vec2(x, 2.0), c + vec2(x, -r)], stroke);
        painter.line_segment([c + vec2(x - 2.0, -r + 3.0), c + vec2(x + 2.0, -r + 3.0)], Stroke::new(4.0, Color32::WHITE));
    }
}

/// A set square shaped like an L: snap to the angle.
fn square_icon(painter: &egui::Painter, rect: Rect, colour: Color32) {
    let r = rect.shrink(rect.width() * 0.25);
    let stroke = Stroke::new(3.0, colour);
    painter.line_segment([r.left_top(), r.left_bottom()], stroke);
    painter.line_segment([r.left_bottom(), r.right_bottom()], stroke);
    painter.line_segment([r.left_top() + vec2(0.0, r.height() * 0.4), r.right_bottom() - vec2(r.width() * 0.4, 0.0)], Stroke::new(1.5, colour));
}

fn icon_toggle(ui: &mut Ui, on: bool, label: &str, draw: fn(&egui::Painter, Rect, Color32)) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let painter = ui.painter();
    painter.rect(rect, crate::theme::round(4.0), if on { ACCENT.gamma_multiply(0.25) } else { PANEL2() }, Stroke::new(1.0, if on { ACCENT } else { LINE() }), StrokeKind::Inside);
    draw(painter, rect, if on { ACCENT } else { DIM() });
    response.on_hover_text(label).clicked()
}

impl Console {
    pub(super) fn open_shape(&mut self, flat: bool) {
        self.shape.open = true;
        self.shape.flat = flat;
    }

    pub(super) fn shape_window(&mut self, ctx: &egui::Context) {
        if !self.shape.open {
            return;
        }
        let mut open_entry = None;
        let mut apply = false;
        let mut close = false;
        let count = self.show.selection.len();
        egui::Window::new("Shape")
            .id(egui::Id::unique("shape-window"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .frame(egui::Frame::window(&ctx.global_style()).fill(crate::theme::PANEL()).stroke(Stroke::new(1.0, ACCENT)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let place = if self.shape.flat { "2D view" } else { "Stage view" };
                    ui.label(RichText::new(format!("Shape · {place}")).size(18.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = super::close_x(ui);
                    });
                });
                ui.horizontal(|ui| {
                    for form in ShapeForm::ALL {
                        let response = ui.add(egui::Button::selectable(self.shape.form == form, RichText::new(form.name()).size(15.0)).frame_when_inactive(true).min_size(vec2(96.0, 40.0)));
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.shape.form == form, format!("Shape {}", form.name())));
                        if response.clicked() {
                            self.shape.form = form;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    self.shape_canvas(ui, count);
                    ui.vertical(|ui| {
                        let mut params = vec![ShapeParam::Offset, ShapeParam::Size];
                        match self.shape.form {
                            ShapeForm::Polygon => params.push(ShapeParam::Sides),
                            ShapeForm::Custom => params.push(ShapeParam::Grid),
                            _ => {}
                        }
                        for param in params {
                            ui.label(RichText::new(param.name().to_uppercase()).monospace().size(11.0).color(DIM()));
                            let field = value_button(ui, self.shape.text(param), format!("Shape {}", param.name().to_lowercase()), vec2(120.0, 40.0));
                            let steps = value_steps(ui, &field);
                            if steps != 0.0 {
                                let value = self.shape.value(param) + steps * ShapeTool::step(param);
                                self.shape.set(param, value);
                            }
                            if field.clicked() {
                                let title = match param {
                                    ShapeParam::Offset => "Offset: meters between fixtures (0 spreads them over the shape)",
                                    ShapeParam::Size => "Size in meters (the diameter of a circle)",
                                    ShapeParam::Sides => "Sides of the polygon (3 or more)",
                                    ShapeParam::Grid => "Grid: 4 is a grid of 4x4 (1 to 16)",
                                };
                                open_entry = Some(Entry::numbers(Field::ShapeValue(param.index()), title, format!("{}", self.shape.value(param))));
                            }
                        }
                        if self.shape.form == ShapeForm::Custom {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if icon_toggle(ui, self.shape.snap_grid, "Snap to grid", magnet_icon) {
                                    self.shape.snap_grid = !self.shape.snap_grid;
                                }
                                if icon_toggle(ui, self.shape.snap_angle, "Snap to angle", square_icon) {
                                    self.shape.snap_angle = !self.shape.snap_angle;
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui.add(egui::Button::new(RichText::new("Undo").size(14.0)).min_size(vec2(58.0, 36.0))).clicked() {
                                    if self.shape.closed {
                                        self.shape.closed = false;
                                    } else {
                                        self.shape.points.pop();
                                    }
                                }
                                if ui.add(egui::Button::new(RichText::new("Clear").size(14.0)).min_size(vec2(58.0, 36.0))).clicked() {
                                    self.shape.points.clear();
                                    self.shape.closed = false;
                                }
                            });
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let note = if count == 0 { "Select the fixtures to place".to_string() } else { format!("{count} fixtures, in the order they were selected") };
                    ui.label(RichText::new(note).color(DIM()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = egui::Button::new(RichText::new("Apply").size(16.0).strong().color(INK)).fill(ACCENT).min_size(vec2(110.0, 44.0));
                        if ui.add_enabled(count > 0, button).clicked() {
                            apply = true;
                        }
                    });
                });
            });
        if apply {
            self.apply_shape();
        }
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        }
        if close {
            self.shape.open = false;
        }
    }

    /// The drawing area: the shape, its grid and where the selected fixtures land.
    fn shape_canvas(&mut self, ui: &mut Ui, count: usize) {
        let (rect, response) = ui.allocate_exact_size(vec2(CANVAS, CANVAS), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Shape drawing"));
        let painter = ui.painter_at(rect);
        painter.rect(rect, crate::theme::round(4.0), BG(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let area = rect.shrink(18.0);
        let to_screen = |p: Pos2| area.center() + vec2(p.x * area.width(), p.y * area.height());
        let custom = self.shape.form == ShapeForm::Custom;
        if custom {
            let cells = self.shape.grid.max(1);
            for i in 0..=cells {
                let t = i as f32 / cells as f32 - 0.5;
                let colour = Color32::from_gray(if i == 0 || i == cells { 70 } else { 40 });
                painter.line_segment([to_screen(pos2(t, -0.5)), to_screen(pos2(t, 0.5))], Stroke::new(1.0, colour));
                painter.line_segment([to_screen(pos2(-0.5, t)), to_screen(pos2(0.5, t))], Stroke::new(1.0, colour));
            }
        } else {
            painter.line_segment([to_screen(pos2(-0.5, 0.0)), to_screen(pos2(0.5, 0.0))], Stroke::new(1.0, PANEL3()));
            painter.line_segment([to_screen(pos2(0.0, -0.5)), to_screen(pos2(0.0, 0.5))], Stroke::new(1.0, PANEL3()));
        }
        let (outline, closed) = self.shape.outline();
        let mut line: Vec<Pos2> = outline.iter().map(|p| to_screen(*p)).collect();
        if closed && !line.is_empty() {
            line.push(line[0]);
        }
        if line.len() >= 2 {
            painter.add(egui::Shape::line(line, Stroke::new(2.0, ACCENT)));
        }
        if custom {
            for (index, point) in self.shape.points.iter().enumerate() {
                let colour = if index == 0 && !self.shape.closed { crate::theme::GREEN } else { ACCENT };
                painter.circle(to_screen(*point), 5.0, colour, Stroke::new(1.0, BG()));
            }
            if let Some(hover) = response.hover_pos()
                && let Some(last) = self.shape.points.last().copied()
                && !self.shape.closed
            {
                painter.line_segment([to_screen(last), hover], Stroke::new(1.0, ACCENT.gamma_multiply(0.4)));
            }
            if self.shape.points.is_empty() {
                painter.text(rect.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, "Tap to add points; tap the first one to close", FontId::proportional(11.0), DIM());
            }
        }
        let size = self.shape.size.max(0.01);
        for (index, place) in self.shape.places(count.max(1)).into_iter().enumerate() {
            let at = to_screen(pos2(place.x / size, place.y / size));
            painter.circle(at, 7.0, if count == 0 { PANEL3() } else { Color32::WHITE.gamma_multiply(0.9) }, Stroke::new(1.0, BG()));
            if count > 0 {
                painter.text(at, Align2::CENTER_CENTER, (index + 1).to_string(), FontId::monospace(9.0), INK);
            }
        }
        painter.text(rect.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, format!("{:.2} m", self.shape.size), FontId::monospace(10.0), TEXT());
        if custom
            && response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let first = self.shape.points.first().map(|p| to_screen(*p));
            let near_first = first.is_some_and(|f| f.distance(pos) < 12.0);
            let at = pos2((pos.x - area.center().x) / area.width(), (pos.y - area.center().y) / area.height());
            self.shape.add_point(at, near_first);
        }
        if custom && response.secondary_clicked() {
            self.shape.points.pop();
            self.shape.closed = false;
        }
    }

    /// Lays the selection out on the shape around its own centre. In the Stage view the
    /// fixtures keep their average height and their rotation goes back to 0.
    pub(super) fn apply_shape(&mut self) {
        let ids = self.show.selection.clone();
        let places = self.shape.places(ids.len());
        if ids.is_empty() || places.is_empty() {
            self.message = Err("Select the fixtures to place".into());
            return;
        }
        self.checkpoint();
        if self.shape.flat {
            let Some(number) = self.current_view() else {
                self.message = Err("Store a 2D view first".into());
                return;
            };
            let view = self.show.views.get_mut(&number).unwrap();
            let known: Vec<Pos2> = ids.iter().filter_map(|id| view.fixtures.get(id).copied()).collect();
            let centre = if known.is_empty() { pos2(0.5, 0.5) } else { pos2(known.iter().map(|p| p.x).sum::<f32>() / known.len() as f32, known.iter().map(|p| p.y).sum::<f32>() / known.len() as f32) };
            for (id, place) in ids.iter().zip(&places) {
                let at = pos2(centre.x + place.x / super::stage::STAGE_WIDTH, centre.y + place.y / super::stage::STAGE_DEPTH);
                view.fixtures.insert(*id, at);
            }
        } else {
            let picked: Vec<[f32; 3]> = ids.iter().filter_map(|id| self.show.fixture(*id).map(|f| f.place.offset)).collect();
            let n = picked.len().max(1) as f32;
            let centre = [picked.iter().map(|p| p[0]).sum::<f32>() / n, picked.iter().map(|p| p[1]).sum::<f32>() / n, picked.iter().map(|p| p[2]).sum::<f32>() / n];
            for (id, place) in ids.iter().zip(&places) {
                if let Some(fixture) = self.show.fixtures.iter_mut().find(|f| f.id == *id) {
                    fixture.place.offset = [centre[0] + place.x, centre[1], centre[2] + place.y];
                    fixture.place.rotation = [0.0; 3];
                    fixture.place.absolute = true;
                }
            }
        }
        self.show.fresh = true;
        self.message = Ok(format!("{} fixtures on a {}", ids.len(), self.shape.form.name().to_lowercase()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 0.01
    }

    #[test]
    fn shapes_spread_the_fixtures() {
        let mut tool = ShapeTool { size: 4.0, ..Default::default() };
        let circle = tool.places(4);
        assert!(close(circle[0], pos2(0.0, -2.0)), "the first one goes on top");
        assert!(circle.iter().all(|p| (p.to_vec2().length() - 2.0).abs() < 0.05), "all on the circle");
        tool.form = ShapeForm::Square;
        let square = tool.places(4);
        assert!(close(square[0], pos2(-2.0, -2.0)) && close(square[2], pos2(2.0, 2.0)), "{square:?}");
        tool.form = ShapeForm::Polygon;
        tool.sides = 3;
        let triangle = tool.places(3);
        assert!(close(triangle[0], pos2(0.0, -2.0)), "{triangle:?}");
        tool.offset = 1.0;
        let spaced = tool.places(3);
        assert!((spaced[0].distance(spaced[1]) - 1.0).abs() < 0.01, "offset is the distance between fixtures");
    }

    #[test]
    fn custom_points_snap_and_close() {
        let mut tool = ShapeTool { form: ShapeForm::Custom, grid: 4, ..Default::default() };
        tool.add_point(pos2(-0.49, -0.26), false);
        assert_eq!(tool.points[0], pos2(-0.5, -0.25), "snaps to a 4x4 grid");
        tool.snap_grid = false;
        tool.snap_angle = true;
        tool.add_point(pos2(0.3, -0.22), false);
        assert!((tool.points[1].y - -0.25).abs() < 0.001, "snaps to 0 degrees");
        tool.add_point(pos2(0.3, 0.3), false);
        tool.add_point(pos2(-0.5, -0.25), true);
        assert!(tool.closed, "the first point closes the shape");
        assert_eq!(tool.points.len(), 3);
        let open = ShapeTool { form: ShapeForm::Custom, points: vec![pos2(-0.5, 0.0), pos2(0.5, 0.0)], size: 2.0, ..Default::default() };
        let line = open.places(3);
        assert!(close(line[0], pos2(-1.0, 0.0)) && close(line[1], pos2(0.0, 0.0)) && close(line[2], pos2(1.0, 0.0)), "{line:?}");
    }
}

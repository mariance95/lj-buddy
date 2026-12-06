use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::Console;
use super::history::PALETTE;
use super::setup::{Entry, Field};
use super::stage3d::Axis;
use super::programmer::Function;
use crate::screens::PoolKind;
use crate::show::{Camera, EditFilter, ElementLook, FontSize, Kind, LayoutLayer, LayoutOptions, Look, ShapeKind, StageShape, ViewPoolItem, Visualization};
use crate::theme::{ACCENT, BG, DIM, LINE, RED, TEXT, INK};

pub(super) const SNAP: f32 = 0.025;
/// Meters across and deep that the 2D view shows from edge to edge (the same as the stage view).
pub(super) const STAGE_WIDTH: f32 = 12.0;
pub(super) const STAGE_DEPTH: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum StageTool {
    /// No drawing tool on: the mouse mode (Select or Move) says what dragging does.
    Pan,
    Text,
    Line,
    Circle,
    Square,
    /// Draws by hand while dragging.
    Brush,
}

impl StageTool {
    const BUTTONS: [StageTool; 5] = [StageTool::Text, StageTool::Line, StageTool::Circle, StageTool::Square, StageTool::Brush];

    fn name(self) -> &'static str {
        match self {
            StageTool::Pan => "Pan",
            StageTool::Text => "Text",
            StageTool::Line => "Line",
            StageTool::Circle => "Circle",
            StageTool::Square => "Square",
            StageTool::Brush => "Brush",
        }
    }
}

/// What dragging the 2D view does. Select: a box that selects (or, in Edit, picks) what is inside.
/// Move: dragging pans the view (or, in Edit, moves what is picked).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MouseMode {
    Select,
    Move,
}

impl MouseMode {
    pub(super) fn name(self) -> &'static str {
        match self {
            MouseMode::Select => "Select",
            MouseMode::Move => "Move",
        }
    }
}

/// What the wheels do in the 2D edit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum FlatTool {
    Move,
    Rotate,
    Scale,
    Options,
    /// Spreads the picked things from the first one: > < <> ><, like the 3D align.
    Align(u8),
}

impl FlatTool {
    pub(super) const ALL: [FlatTool; 4] = [FlatTool::Move, FlatTool::Rotate, FlatTool::Scale, FlatTool::Options];

    pub(super) fn name(self) -> &'static str {
        match self {
            FlatTool::Move => "MOVE",
            FlatTool::Rotate => "ROTATE",
            FlatTool::Scale => "SCALE",
            FlatTool::Options => "OPTIONS",
            FlatTool::Align(_) => "ALIGN",
        }
    }
}

/// Turn, scale across, scale deep and size since the wheel tool was picked.
pub(super) const FLAT_START: [f32; 4] = [0.0, 1.0, 1.0, 1.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum StageItem {
    Fixture(u32),
    Shape(usize),
    /// A pool object placed on the view.
    Pool(usize),
}

#[derive(Clone, Debug)]
pub(super) enum StageDrag {
    /// Everything picked follows the pointer from where it was (view units).
    Move { origin: Pos2, items: Vec<(StageItem, Pos2)> },
    /// A corner of one shape (or an end of a line).
    Corner { index: usize, corner: usize, from: StageShape },
    /// A box that picks what is inside it (screen points).
    Marquee { from: Pos2, to: Pos2, add: bool },
    /// A line drawn by hand (view units).
    Brush(Vec<Pos2>),
    Pan,
}

fn snap(p: Pos2) -> Pos2 {
    pos2((p.x / SNAP).round() * SNAP, (p.y / SNAP).round() * SNAP)
}

/// Snaps a place (view units) to a grid given in meters (0 leaves that axis free).
fn snap_to(p: Pos2, step: [f32; 2]) -> Pos2 {
    let s = vec2(step[0] / STAGE_WIDTH, step[1] / STAGE_DEPTH);
    pos2(if s.x > 0.0 { (p.x / s.x).round() * s.x } else { p.x }, if s.y > 0.0 { (p.y / s.y).round() * s.y } else { p.y })
}

/// The box of an element (fixture or pool object) of `size` meters centred at `pos`.
fn element_rect(map: &Mapping, pos: Pos2, size: [f32; 2]) -> Rect {
    Rect::from_center_size(map.at(pos), map.scale(vec2(size[0] / STAGE_WIDTH, size[1] / STAGE_DEPTH)))
}

/// The lines of text of an element, top to bottom, cut to its box.
fn element_text(painter: &egui::Painter, rect: Rect, lines: &[String], font: FontSize, colour: Color32) -> f32 {
    let size = (rect.height() * font.part()).clamp(6.0, 40.0);
    let mut y = rect.top() + size * 0.25;
    let clip = painter.with_clip_rect(rect.shrink(1.0).intersect(painter.clip_rect()));
    for line in lines {
        if y + size > rect.bottom() {
            break;
        }
        clip.text(pos2(rect.center().x, y), Align2::CENTER_TOP, line, FontId::proportional(size), colour);
        y += size * 1.1;
    }
    y
}

fn rgb(colour: [u8; 3]) -> Color32 {
    Color32::from_rgb(colour[0], colour[1], colour[2])
}

struct Mapping {
    area: Rect,
    camera: Camera,
}

impl Mapping {
    /// Pixels for the whole stage (0 to 1) across and deep: one meter is as long both ways.
    fn span(&self) -> Vec2 {
        stage_span(self.area) * self.camera.zoom
    }

    fn at(&self, p: Pos2) -> Pos2 {
        let span = self.span();
        self.area.center() + vec2((p.x - self.camera.center.x) * span.x, (p.y - self.camera.center.y) * span.y)
    }

    fn from(&self, pos: Pos2) -> Pos2 {
        let (span, d) = (self.span(), pos - self.area.center());
        pos2(self.camera.center.x + d.x / span.x, self.camera.center.y + d.y / span.y)
    }

    fn scale(&self, size: Vec2) -> Vec2 {
        let span = self.span();
        vec2(size.x * span.x, size.y * span.y)
    }

    /// From a distance on screen to view units.
    fn unscale(&self, size: Vec2) -> Vec2 {
        let span = self.span();
        vec2(size.x / span.x, size.y / span.y)
    }
}

/// The stage in pixels at zoom 1: as big as fits in `area`, keeping meters square.
pub(super) fn stage_span(area: Rect) -> Vec2 {
    let unit = (area.width() / STAGE_WIDTH).min(area.height() / STAGE_DEPTH).max(1e-3);
    vec2(STAGE_WIDTH, STAGE_DEPTH) * unit
}

/// Turns `p` around `centre`, in degrees (clockwise on screen).
fn turn(p: Pos2, centre: Pos2, degrees: f32) -> Pos2 {
    if degrees == 0.0 {
        return p;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let d = p - centre;
    centre + vec2(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
}

/// The box of a shape before it turns, in view units (0 to 1 across the stage).
pub(super) fn shape_bounds(shape: &StageShape) -> Rect {
    match &shape.kind {
        ShapeKind::Circle => Rect::from_center_size(shape.pos, shape.size.abs() * 2.0),
        ShapeKind::Text(text) => {
            let height = shape.size.y.abs().max(0.005);
            let width = text.chars().count().max(1) as f32 * 0.6 * height * STAGE_DEPTH / STAGE_WIDTH;
            Rect::from_min_size(shape.pos, vec2(width, height))
        }
        _ => Rect::from_two_pos(shape.pos, shape.pos + shape.size),
    }
}

/// The box of a shape on screen, turned: its four corners from the top left, clockwise.
fn screen_box(shape: &StageShape, map: &Mapping, grow: f32) -> [Pos2; 4] {
    let bounds = shape_bounds(shape);
    let rect = Rect::from_min_max(map.at(bounds.min), map.at(bounds.max)).expand(grow);
    let centre = rect.center();
    [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()].map(|p| turn(p, centre, shape.rotation))
}

/// The points of a shape on screen, turned, and whether they close.
fn shape_points(shape: &StageShape, map: &Mapping) -> (Vec<Pos2>, bool) {
    let centre = map.at(shape_bounds(shape).center());
    let at = |p: Pos2| turn(map.at(p), centre, shape.rotation);
    match &shape.kind {
        ShapeKind::Line => (vec![at(shape.pos), at(shape.pos + shape.size)], false),
        ShapeKind::Circle => {
            let points = (0..48)
                .map(|i| {
                    let t = i as f32 / 48.0 * std::f32::consts::TAU;
                    at(shape.pos + vec2(t.cos() * shape.size.x, t.sin() * shape.size.y))
                })
                .collect();
            (points, true)
        }
        ShapeKind::Brush(points) => (points.iter().map(|p| at(shape.pos + vec2(p.x * shape.size.x, p.y * shape.size.y))).collect(), false),
        _ => (screen_box(shape, map, 0.0).to_vec(), true),
    }
}

fn segment_distance(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let length = (b - a).length_sq().max(1.0);
    let t = ((p - a).dot(b - a) / length).clamp(0.0, 1.0);
    (a + (b - a) * t).distance(p)
}

fn shape_hit(shape: &StageShape, map: &Mapping, pos: Pos2) -> bool {
    let (points, closed) = shape_points(shape, map);
    match &shape.kind {
        ShapeKind::Line | ShapeKind::Brush(_) => points.windows(2).any(|w| segment_distance(w[0], w[1], pos) < 10.0) || points.first().is_some_and(|p| p.distance(pos) < 10.0),
        ShapeKind::Circle => {
            // Anywhere inside the circle (or the ellipse).
            let centre = map.at(shape.pos);
            let local = turn(pos, centre, -shape.rotation) - centre;
            let radius = map.scale(shape.size.abs()).max(Vec2::splat(8.0));
            (local.x / radius.x).powi(2) + (local.y / radius.y).powi(2) <= 1.0
        }
        _ => {
            let bounds = shape_bounds(shape);
            let rect = Rect::from_min_max(map.at(bounds.min), map.at(bounds.max));
            closed && rect.expand(4.0).contains(turn(pos, rect.center(), -shape.rotation))
        }
    }
}

/// The handles of a picked shape: its corners, or the two ends of a line.
fn shape_handles(shape: &StageShape, map: &Mapping) -> Vec<Pos2> {
    match &shape.kind {
        ShapeKind::Line => shape_points(shape, map).0,
        _ => screen_box(shape, map, 0.0).to_vec(),
    }
}

/// The shape with one corner dragged to `pointer` (screen): free across and deep, the other corner stays.
fn drag_corner(from: &StageShape, corner: usize, pointer: Pos2, map: &Mapping) -> StageShape {
    let mut shape = from.clone();
    if from.kind == ShapeKind::Line {
        let (points, _) = shape_points(from, map);
        let mut ends = [map.from(points[0]), map.from(points[1])];
        ends[corner.min(1)] = snap(map.from(pointer));
        shape.rotation = 0.0;
        shape.pos = ends[0];
        shape.size = ends[1] - ends[0];
        return shape;
    }
    let bounds = shape_bounds(from);
    let centre = map.at(bounds.center());
    let local = map.from(turn(pointer, centre, -from.rotation));
    let corners = [bounds.left_top(), bounds.right_top(), bounds.right_bottom(), bounds.left_bottom()];
    let fixed = corners[(corner + 2) % 4];
    let least = 0.004;
    let rect = Rect::from_two_pos(fixed, local);
    let size = rect.size().max(Vec2::splat(least));
    let min = pos2(if local.x < fixed.x { fixed.x - size.x } else { fixed.x }, if local.y < fixed.y { fixed.y - size.y } else { fixed.y });
    let rect = Rect::from_min_size(min, size);
    match &from.kind {
        ShapeKind::Circle => {
            shape.pos = rect.center();
            shape.size = rect.size() / 2.0;
        }
        ShapeKind::Text(_) => {
            // Text keeps its letters: the corner sets its height.
            shape.size.y = rect.height();
            let width = shape_bounds(&shape).width();
            shape.pos = pos2(if local.x < fixed.x { fixed.x - width } else { fixed.x }, rect.top());
        }
        _ => {
            shape.pos = rect.min;
            shape.size = rect.size();
        }
    }
    // A turned shape keeps the other corner where it was on screen.
    if from.rotation != 0.0 {
        let before = turn(map.at(fixed), centre, from.rotation);
        let after = turn(map.at(fixed), map.at(shape_bounds(&shape).center()), from.rotation);
        shape.pos += map.unscale(before - after);
    }
    shape
}

fn draw_shape(painter: &egui::Painter, shape: &StageShape, map: &Mapping, selected: bool) {
    let colour = rgb(shape.colour);
    let stroke = Stroke::new(shape.width.max(1.0) * map.camera.zoom, colour);
    match &shape.kind {
        ShapeKind::Text(text) => {
            let bounds = shape_bounds(shape);
            let height = map.scale(bounds.size()).y.max(6.0);
            let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(height), colour);
            let corner = turn(map.at(bounds.min), map.at(bounds.center()), shape.rotation);
            painter.add(egui::epaint::TextShape::new(corner, galley, colour).with_angle(shape.rotation.to_radians()));
        }
        _ => {
            let (points, closed) = shape_points(shape, map);
            painter.add(if closed { egui::Shape::closed_line(points, stroke) } else { egui::Shape::line(points, stroke) });
        }
    }
    if selected {
        painter.add(egui::Shape::closed_line(screen_box(shape, map, 6.0).to_vec(), Stroke::new(1.0, ACCENT)));
    }
}

/// The scale of a shape along one of its own axes, about its centre. Text grows only by its height.
fn scale_shape(shape: &mut StageShape, axis: usize, factor: f32) {
    let before = shape_bounds(shape).center();
    match (&shape.kind, axis) {
        (ShapeKind::Text(_), 0) => {}
        (_, 0) => shape.size.x *= factor,
        _ => shape.size.y *= factor,
    }
    shape.pos += before - shape_bounds(shape).center();
}

impl Console {
    pub(super) fn current_view(&mut self) -> Option<u16> {
        let current = self.current_view.filter(|n| self.show.views.contains_key(n)).or_else(|| self.show.views.keys().next().copied());
        self.current_view = current;
        current
    }

    /// A fixture drawn as its symbol: the same size at any zoom.
    #[allow(clippy::too_many_arguments)]
    fn draw_symbol(&self, ui: &Ui, painter: &egui::Painter, center: Pos2, look: &Look, show_id: bool, name: Option<&str>, selected: bool, marker: bool) -> Rect {
        let lit = look.colour.gamma_multiply(0.15 + look.dimmer * 0.85);
        let outline = Stroke::new(2.0, Color32::BLACK);
        let shape = if let Some(icon) = self.fixture_icon(look.id) {
            // The icon from the Icons pool, on a square that fills with the dimmer and the color.
            let rect = Rect::from_center_size(center, vec2(26.0, 26.0));
            let level = look.dimmer.clamp(0.0, 1.0);
            painter.rect(rect, crate::theme::round(2.0), look.colour.gamma_multiply(level), Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            let ink = if level > 0.6 { Color32::from_gray(20) } else { Color32::WHITE };
            self.paint_icon(ui, painter, rect.shrink(3.0), icon, ink);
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
                    painter.rect(Rect::from_center_size(center + vec2(0.0, -11.0), vec2(20.0, 5.0)), crate::theme::round(1.0), Color32::from_gray(70), Stroke::NONE, StrokeKind::Inside);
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
                    painter.rect(rect, CornerRadius::same(crate::theme::round_u8(3)), Color32::from_gray(45), outline, StrokeKind::Outside);
                    for x in [-8.0, 8.0] {
                        painter.circle_filled(center + vec2(x, 0.0), 5.5, lit);
                    }
                    rect
                }
            }
        };
        if selected && marker {
            painter.rect_stroke(shape.expand(4.0), crate::theme::round(4.0), Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        if show_id {
            painter.text(shape.center_top() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, look.id.to_string(), FontId::monospace(10.0), if selected { ACCENT } else { TEXT() });
        }
        if let Some(name) = name {
            painter.text(shape.center_bottom() + vec2(0.0, 5.0), Align2::CENTER_TOP, name, FontId::proportional(10.0), DIM());
        }
        shape
    }

    /// A fixture of the 2D view, as its options say: a box (Simple or Filled) or its symbol.
    #[allow(clippy::too_many_arguments)]
    fn draw_flat_fixture(&self, ui: &Ui, painter: &egui::Painter, map: &Mapping, position: Pos2, look: &Look, options: &LayoutOptions, selected: bool) -> Rect {
        let o = &options.fixtures;
        let fixture = self.show.fixture(look.id);
        let name = fixture.map(|f| f.name.clone()).unwrap_or_default();
        if o.visualization == Visualization::Symbol {
            return self.draw_symbol(ui, painter, map.at(position), look, o.show_id, o.show_name.then_some(name.as_str()), selected, options.marker);
        }
        let rect = element_rect(map, position, o.size);
        let level = look.dimmer.clamp(0.0, 1.0);
        let filled = o.visualization == Visualization::Filled;
        let background = rgb(o.background);
        let fill = if filled { background.lerp_to_gamma(look.colour, level) } else { background };
        painter.rect(rect, crate::theme::round(2.0), fill, Stroke::new(1.0, rgb(o.border)), StrokeKind::Inside);
        // Bright fills get dark text.
        let bright = filled && level > 0.55 && (look.colour.r() as u16 + look.colour.g() as u16 + look.colour.b() as u16) > 420;
        let ink = if bright { Color32::from_gray(20) } else { rgb(o.text) };
        let mut lines = Vec::new();
        if o.show_id {
            lines.push(format!("{}:", look.id));
        }
        if o.show_name {
            lines.push(name);
        }
        if o.show_type {
            lines.push(fixture.map(|f| f.typed.as_ref().map_or(f.kind.short().to_string(), |t| t.fixture_type.clone())).unwrap_or_default());
        }
        if o.show_channel {
            lines.push(fixture.and_then(|f| f.patch).map_or("—".to_string(), |p| format!("{}.{:03}", p.universe, p.address)));
        }
        element_text(painter, rect, &lines, o.font, ink);
        let (w, h) = (rect.width(), rect.height());
        if o.dimmer_bar && w > 14.0 {
            let bar = Rect::from_min_max(pos2(rect.left() + w * 0.07, rect.top() + h * 0.3), pos2(rect.left() + w * 0.07 + (w * 0.08).max(3.0), rect.bottom() - h * 0.12));
            painter.rect_stroke(bar, crate::theme::round(0.0), Stroke::new(1.0, Color32::from_gray(150)), StrokeKind::Inside);
            let top = bar.bottom() - bar.height() * level;
            painter.rect_filled(Rect::from_min_max(pos2(bar.left(), top), bar.max), crate::theme::round(0.0), Color32::from_gray(225));
        }
        if !filled && h > 12.0 {
            // A strip of the color under the box's middle.
            let strip = Rect::from_min_max(pos2(rect.left() + w * 0.25, rect.bottom() - h * 0.1), pos2(rect.right() - w * 0.12, rect.bottom() - h * 0.04));
            painter.rect_filled(strip, crate::theme::round(0.0), look.colour);
        }
        if o.dimmer_value && h > 14.0 {
            let value = if options.layer == LayoutLayer::Dmx { format!("{}", (level * 255.0).round()) } else { format!("{}", (level * 100.0).round()) };
            // Red when the programmer holds the dimmer, yellow otherwise.
            let programmed = self.show.programmer.get(&look.id).is_some_and(|t| t.contains_key(&crate::effects::Channel::Dimmer));
            let size = (h * o.font.part() * 1.25).clamp(7.0, 44.0);
            painter.with_clip_rect(rect.intersect(painter.clip_rect())).text(
                pos2(rect.center().x + w * 0.05, rect.bottom() - h * 0.14),
                Align2::CENTER_BOTTOM,
                value,
                FontId::proportional(size).clone(),
                if programmed { RED } else { ACCENT },
            );
        }
        if selected && options.marker {
            painter.rect_stroke(rect.expand(2.0), crate::theme::round(3.0), Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        rect
    }

    /// A pool object placed on the 2D view: a button with its name.
    fn draw_pool_item(&self, painter: &egui::Painter, map: &Mapping, item: &ViewPoolItem, look: &ElementLook, picked: bool) -> Rect {
        let rect = element_rect(map, item.pos, look.size);
        let slot = self.slot(item.kind, item.number);
        let lit = slot.as_ref().is_some_and(|s| s.lit);
        let tint = self.pool_colour(item.kind);
        let fill = if lit { rgb(look.background).lerp_to_gamma(tint, 0.45) } else { rgb(look.background) };
        painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(if lit { 2.0 } else { 1.0 }, if lit { tint } else { rgb(look.border) }), StrokeKind::Inside);
        let mut lines = Vec::new();
        if look.show_id {
            lines.push(format!("{} {}", super::pools::pool_name(item.kind), item.number));
        }
        if look.show_name {
            lines.push(slot.as_ref().map_or("(empty)".to_string(), |s| s.name.clone()));
        }
        if look.show_type {
            lines.push(super::pools::pool_title(item.kind).to_string());
        }
        element_text(painter, rect, &lines, look.font, rgb(look.text));
        if picked {
            painter.rect_stroke(rect.expand(2.0), crate::theme::round(4.0), Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        rect
    }

    pub(super) fn stage(&mut self, ui: &mut Ui, link: u16) {
        // A window pinned to another view shows it as it is, without editing.
        if link > 0 && self.show.views.contains_key(&link) && self.current_view() != Some(link) {
            let (edit, current) = (self.stage_edit, self.current_view);
            self.stage_edit = false;
            self.current_view = Some(link);
            self.stage_inner(ui);
            self.stage_edit = edit;
            self.current_view = current;
        } else {
            self.stage_inner(ui);
        }
    }

    fn stage_inner(&mut self, ui: &mut Ui) {
        let number = self.current_view();
        if self.stage_edit
            && let Some(number) = number
        {
            self.stage_tools(ui, number);
        }
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "2D view"));
        let area = response.rect;
        self.flat_area = area;
        let painter = painter.with_clip_rect(area);
        let options = number.and_then(|n| self.show.views.get(&n)).map(|v| v.options.clone()).unwrap_or_default();
        painter.rect(area, crate::theme::round(4.0), rgb(options.background), Stroke::new(1.0, if self.stage_edit { ACCENT } else { LINE() }), StrokeKind::Inside);
        if response.hovered() {
            let factor = ui.input(|i| i.zoom_delta() * (1.0 + i.smooth_scroll_delta.y * 0.001));
            if (factor - 1.0).abs() > f32::EPSILON {
                self.camera.zoom = (self.camera.zoom * factor).clamp(0.5, 8.0);
            }
        }
        let Some(number) = number else {
            painter.text(area.center(), Align2::CENTER_CENTER, "No views yet: select fixtures, press Store and tap a place in the Views pool or here", FontId::proportional(13.0), DIM());
            if response.clicked()
                && self.function == Some(Function::Store)
                && !self.show.selection.is_empty()
            {
                let number = (1..=crate::show::POOL_SIZE).find(|n| !self.show.views.contains_key(n)).unwrap_or(1);
                self.checkpoint();
                self.store_view(number);
                self.function = None;
                self.function_source = None;
            }
            return;
        };
        self.stage_scene(ui, &response, &painter, area, number);
        if options.rulers {
            self.flat_rulers(&painter, area);
        }
        // The buttons go last so the fixtures never cover them.
        if options.zoom_bar {
            self.flat_buttons(ui, area);
        }
    }

    fn flat_buttons(&mut self, ui: &mut Ui, area: Rect) {
        let mut corner = area.left_top() + vec2(6.0, 6.0);
        for (text, label, factor) in [("-", "Zoom out", 1.0 / 1.25), ("+", "Zoom in", 1.25)] {
            let button = Rect::from_min_size(corner, vec2(30.0, 26.0));
            let response = ui.put(button, egui::Button::new(RichText::new(text).size(14.0)));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if response.clicked() {
                self.camera.zoom = (self.camera.zoom * factor).clamp(0.5, 8.0);
            }
            corner.x += 34.0;
        }
    }

    /// Meters along the top and the left of the view.
    fn flat_rulers(&self, painter: &egui::Painter, area: Rect) {
        let map = Mapping { area, camera: self.camera };
        let per_meter = map.span().x / STAGE_WIDTH;
        let step = if per_meter > 40.0 { 1.0 } else if per_meter > 12.0 { 5.0 } else { 10.0 };
        let colour = Color32::from_gray(150);
        painter.rect_filled(Rect::from_min_size(area.min, vec2(area.width(), 16.0)), crate::theme::round(0.0), Color32::from_black_alpha(170));
        painter.rect_filled(Rect::from_min_size(area.min, vec2(22.0, area.height())), crate::theme::round(0.0), Color32::from_black_alpha(170));
        let (from, to) = (to_meters(map.from(area.min)), to_meters(map.from(area.max)));
        let mut x = (from.x / step).floor() * step;
        while x <= to.x {
            let at = map.at(from_meters(pos2(x, 0.0))).x;
            painter.line_segment([pos2(at, area.top()), pos2(at, area.top() + 6.0)], Stroke::new(1.0, colour));
            painter.text(pos2(at + 2.0, area.top() + 4.0), Align2::LEFT_TOP, format!("{x:.0}"), FontId::monospace(9.0), colour);
            x += step;
        }
        let mut y = (from.y / step).floor() * step;
        while y <= to.y {
            let at = map.at(from_meters(pos2(0.0, y))).y;
            painter.line_segment([pos2(area.left(), at), pos2(area.left() + 6.0, at)], Stroke::new(1.0, colour));
            painter.text(pos2(area.left() + 2.0, at + 2.0), Align2::LEFT_TOP, format!("{y:.0}"), FontId::monospace(9.0), colour);
            y += step;
        }
    }

    /// Zooms and centres so everything on the view is in sight (Zoom to Fit in the title bar).
    pub(super) fn flat_zoom_fit(&mut self, number: Option<u16>) {
        let area = self.flat_area;
        let mut points: Vec<Pos2> = Vec::new();
        if let Some(view) = number.and_then(|n| self.show.views.get(&n)) {
            points.extend(view.fixtures.values().copied());
            points.extend(view.pool_items.iter().map(|i| i.pos));
            for shape in &view.shapes {
                let bounds = shape_bounds(shape);
                points.extend([bounds.min, bounds.max]);
            }
        }
        if points.is_empty() || area.width() < 10.0 {
            self.camera = Camera::default();
            return;
        }
        let bounds = Rect::from_points(&points);
        let span = stage_span(area);
        let size = vec2(bounds.width() * span.x, bounds.height() * span.y);
        let room = area.size() - Vec2::splat(110.0);
        self.camera.center = bounds.center();
        self.camera.zoom = (room.x / size.x.max(1.0)).min(room.y / size.y.max(1.0)).clamp(0.5, 8.0);
    }

    /// Store (fixtures) or Assign (pool objects) waiting for a tap on the view: puts them where it was tapped.
    fn layout_function(&mut self, number: u16, at: Pos2) -> bool {
        match self.function {
            Some(Function::Store) if !self.show.selection.is_empty() => {
                self.checkpoint();
                let ids = self.show.selection.clone();
                let view = self.show.views.get_mut(&number).unwrap();
                let size = view.options.fixtures.size;
                let new: Vec<u32> = ids.iter().copied().filter(|id| !view.fixtures.contains_key(id)).collect();
                // New fixtures go in rows from the tap; a fixture is only once on a view.
                let columns = (new.len() as f32).sqrt().ceil().max(1.0) as usize;
                let step = vec2((size[0] + 0.5) / STAGE_WIDTH, (size[1] + 0.5) / STAGE_DEPTH);
                for (k, id) in new.iter().enumerate() {
                    view.fixtures.insert(*id, at + vec2((k % columns) as f32 * step.x, (k / columns) as f32 * step.y));
                }
                let name = view.name.clone();
                self.function = None;
                self.function_source = None;
                self.message = Ok(format!("{} fixtures stored in {name} ({} were there already)", new.len(), ids.len() - new.len()));
                true
            }
            Some(Function::Assign) => {
                let items: Vec<(PoolKind, u16)> = match self.function_source {
                    Some(first) if self.layout_assign.first() == Some(&first) => std::mem::take(&mut self.layout_assign),
                    Some((kind, number)) if kind != PoolKind::Icons => vec![(kind, number)],
                    _ => return false,
                };
                self.checkpoint();
                let view = self.show.views.get_mut(&number).unwrap();
                let step = (view.options.pool.size[0] + 0.2) / STAGE_WIDTH;
                for (k, (kind, number)) in items.iter().enumerate() {
                    view.pool_items.push(ViewPoolItem { kind: *kind, number: *number, pos: at + vec2(k as f32 * step, 0.0) });
                }
                let name = view.name.clone();
                self.function = None;
                self.function_source = None;
                self.message = Ok(format!("{} pool objects placed on {name}", items.len()));
                true
            }
            _ => false,
        }
    }

    /// A tap on a pool object of the 2D view. Without Fast Call the first tap selects the fixtures it uses
    /// and the next one runs it; with Fast Call it runs at once on the selected fixtures.
    fn layout_pool_tap(&mut self, kind: PoolKind, number: u16, fast: bool) {
        let Some(slot) = self.slot(kind, number) else {
            self.message = Err(format!("{} {number} is empty", super::pools::pool_name(kind)));
            return;
        };
        let links: Vec<u32> = slot.links.iter().copied().filter(|id| self.show.fixture(*id).is_some()).collect();
        if fast {
            self.pool_call(kind, number, super::pools::CallMode::FastCall, self.now);
            return;
        } else if kind != PoolKind::Groups && !links.is_empty() && links.iter().any(|id| !self.show.is_selected(*id)) {
            let mut ids = self.show.selection.clone();
            ids.extend(links.iter().copied().filter(|id| !self.show.selection.contains(id)));
            let count = self.show.select(&ids);
            self.message = Ok(format!("{}: {count} selected. Tap again to run it", slot.name));
            return;
        }
        self.pool_tap(kind, number, self.now);
    }

    fn stage_scene(&mut self, ui: &mut Ui, response: &egui::Response, painter: &egui::Painter, area: Rect, number: u16) {
        let map = Mapping { area, camera: self.camera };
        let view = self.show.views[&number].clone();
        let options = view.options.clone();
        let edit = self.stage_edit;
        // An Images pool picture under everything, fitted in the stage.
        if let Some(image) = self.show.images.get(&options.background_image) {
            let stage = Rect::from_two_pos(map.at(pos2(0.0, 0.0)), map.at(pos2(1.0, 1.0)));
            let source = egui::Image::from_bytes(image.image.uri(), image.image.data.clone());
            if let Ok(egui::load::TexturePoll::Ready { texture }) = source.load_for_size(ui.ctx(), stage.size()) {
                let fit = (stage.width() / texture.size.x).min(stage.height() / texture.size.y);
                let rect = Rect::from_center_size(stage.center(), texture.size * fit);
                painter.image(texture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        // The grid covers the whole window at any pan and zoom, with a line through the centre; 0 hides it.
        if options.grid[0] > 0.0 && options.grid[1] > 0.0 {
            let (low, high) = (map.from(area.min), map.from(area.max));
            for axis in 0..2 {
                let unit = options.grid[axis] / if axis == 0 { STAGE_WIDTH } else { STAGE_DEPTH };
                let (from, to) = if axis == 0 { (low.x, high.x) } else { (low.y, high.y) };
                let first = ((from - 0.5) / unit).floor() as i64;
                let last = ((to - 0.5) / unit).ceil() as i64;
                if last - first > 2000 {
                    continue;
                }
                for k in first..=last {
                    let v = 0.5 + k as f32 * unit;
                    let colour = Color32::from_gray(if k % 5 == 0 { 44 } else { 28 });
                    let line = if axis == 0 {
                        [pos2(map.at(pos2(v, 0.0)).x, area.top()), pos2(map.at(pos2(v, 0.0)).x, area.bottom())]
                    } else {
                        [pos2(area.left(), map.at(pos2(0.0, v)).y), pos2(area.right(), map.at(pos2(0.0, v)).y)]
                    };
                    painter.line_segment(line, Stroke::new(1.0, colour));
                }
            }
        }
        self.stage_shapes.retain(|i| *i < view.shapes.len());
        self.stage_pool.retain(|i| *i < view.pool_items.len());
        let picked_shapes = self.stage_shapes.clone();
        let picked_pool = self.stage_pool.clone();
        for (index, shape) in view.shapes.iter().enumerate() {
            draw_shape(painter, shape, &map, edit && picked_shapes.contains(&index));
        }
        let mut buttons: Vec<(usize, Rect)> = Vec::new();
        for (index, item) in view.pool_items.iter().enumerate() {
            buttons.push((index, self.draw_pool_item(painter, &map, item, &options.pool, edit && picked_pool.contains(&index))));
        }
        let looks = self.layer_looks(ui.input(|i| i.time), options.layer);
        let mut icons: Vec<(u32, Rect)> = Vec::new();
        for (id, position) in &view.fixtures {
            let Some(look) = looks.iter().find(|l| l.id == *id) else { continue };
            icons.push((*id, self.draw_flat_fixture(ui, painter, &map, *position, look, &options, self.show.is_selected(*id))));
        }

        let pointer = response.interact_pointer_pos().or_else(|| response.clicked().then(|| ui.input(|i| i.pointer.interact_pos())).flatten());
        let filter = if edit { options.edit_filter } else { EditFilter::All };
        let (fixtures_on, pool_on, shapes_on) = (
            matches!(filter, EditFilter::All | EditFilter::Fixtures),
            matches!(filter, EditFilter::All | EditFilter::Pool),
            edit && matches!(filter, EditFilter::All | EditFilter::Decoration),
        );
        let hit = |pos: Pos2| -> Option<StageItem> {
            let fixture = icons.iter().rev().find(|(_, r)| r.expand(4.0).contains(pos)).map(|(id, _)| StageItem::Fixture(*id)).filter(|_| fixtures_on);
            let button = || buttons.iter().rev().find(|(_, r)| r.contains(pos)).map(|(i, _)| StageItem::Pool(*i)).filter(|_| pool_on);
            let shape = || view.shapes.iter().enumerate().rev().find(|(_, s)| shape_hit(s, &map, pos)).map(|(i, _)| StageItem::Shape(i)).filter(|_| shapes_on);
            fixture.or_else(button).or_else(shape)
        };
        let inside = |rect: Rect| -> (Vec<u32>, Vec<usize>, Vec<usize>) {
            let fixtures = if fixtures_on { icons.iter().filter(|(_, r)| rect.contains(r.center())).map(|(id, _)| *id).collect() } else { Vec::new() };
            let pool = if pool_on && edit { buttons.iter().filter(|(_, r)| rect.contains(r.center())).map(|(i, _)| *i).collect() } else { Vec::new() };
            let shapes = if shapes_on { view.shapes.iter().enumerate().filter(|(_, s)| rect.contains(map.at(shape_bounds(s).center()))).map(|(i, _)| i).collect() } else { Vec::new() };
            (fixtures, pool, shapes)
        };
        if response.clicked()
            && let Some(pos) = pointer
            && self.layout_function(number, map.from(pos))
        {
            return;
        }
        let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift || i.modifiers.command);
        // Alt turns snapping the other way for this move.
        let snapping = options.snap_always != ui.input(|i| i.modifiers.alt);
        let marquee = |drag: &Option<StageDrag>, painter: &egui::Painter| {
            if let Some(StageDrag::Marquee { from, to, .. }) = drag {
                painter.rect(Rect::from_two_pos(*from, *to), crate::theme::round(0.0), ACCENT.gamma_multiply(0.08), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
            }
        };

        if !edit {
            if response.drag_started()
                && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or(pointer)
            {
                self.stage_drag = Some(if self.flat_mouse == MouseMode::Select { StageDrag::Marquee { from: origin, to: origin, add: true } } else { StageDrag::Pan });
            }
            if response.dragged() {
                match &mut self.stage_drag {
                    Some(StageDrag::Marquee { to, .. }) => {
                        if let Some(pos) = pointer {
                            *to = pos;
                        }
                    }
                    _ => self.camera.center -= map.unscale(response.drag_delta()),
                }
            }
            marquee(&self.stage_drag, painter);
            if response.drag_stopped()
                && let Some(StageDrag::Marquee { from, to, .. }) = self.stage_drag.take()
            {
                // The box selects the fixtures inside it instead of the selection; with Ctrl (or + before it) they are added.
                let (fixtures, _, _) = inside(Rect::from_two_pos(from, to));
                let add = ui.input(|i| i.modifiers.command) || self.take_modifier() > 0;
                let mut ids = if add { self.show.selection.clone() } else { Vec::new() };
                for id in fixtures {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                let count = self.show.select(&ids);
                self.message = Ok(format!("{count} selected"));
            }
            if response.clicked() {
                match pointer.and_then(hit) {
                    Some(StageItem::Fixture(id)) => self.tap_fixture(id, ui.input(|i| i.modifiers.command)),
                    Some(StageItem::Pool(index)) => {
                        let item = view.pool_items[index];
                        self.layout_pool_tap(item.kind, item.number, options.fast_call);
                    }
                    _ => {}
                }
            }
            return;
        }

        // The handles of one picked shape: drag a corner to change its size freely.
        let handles: Vec<(usize, Pos2)> = match picked_shapes.as_slice() {
            [index] if shapes_on => shape_handles(&view.shapes[*index], &map).into_iter().map(|p| (*index, p)).collect(),
            _ => Vec::new(),
        };
        let handle_at = |pos: Pos2| handles.iter().enumerate().find(|(_, (_, p))| p.distance(pos) < 11.0).map(|(corner, (index, _))| (*index, corner));
        if let Some(hover) = response.hover_pos()
            && handle_at(hover).is_some()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or(pointer)
        {
            self.stage_drag = Some(if let Some((index, corner)) = handle_at(origin) {
                self.checkpoint();
                StageDrag::Corner { index, corner, from: view.shapes[index].clone() }
            } else if self.stage_tool == StageTool::Brush {
                StageDrag::Brush(vec![map.from(origin)])
            } else if self.flat_mouse == MouseMode::Select {
                // Select marks what to edit without moving it.
                StageDrag::Marquee { from: origin, to: origin, add }
            } else if let Some(item) = hit(origin) {
                // Move: dragging something picked moves everything picked; anything else is picked alone first.
                if !self.flat_is_picked(number, item) {
                    self.flat_pick_item(number, item, add);
                }
                self.checkpoint();
                let view = &self.show.views[&number];
                let mut items: Vec<(StageItem, Pos2)> = self.show.selection.iter().filter_map(|id| view.fixtures.get(id).map(|p| (StageItem::Fixture(*id), *p))).collect();
                items.extend(self.stage_shapes.iter().filter_map(|i| view.shapes.get(*i).map(|s| (StageItem::Shape(*i), s.pos))));
                items.extend(self.stage_pool.iter().filter_map(|i| view.pool_items.get(*i).map(|p| (StageItem::Pool(*i), p.pos))));
                // The grabbed one comes first: it is the one that lands on the snap grid.
                if let Some(at) = items.iter().position(|(i, _)| *i == item) {
                    items.swap(0, at);
                }
                StageDrag::Move { origin: map.from(origin), items }
            } else {
                StageDrag::Pan
            });
        }
        if response.dragged()
            && let Some(pos) = pointer
        {
            match &mut self.stage_drag {
                Some(StageDrag::Move { origin, items }) => {
                    let raw = map.from(pos) - *origin;
                    let delta = match items.first() {
                        Some((_, anchor)) if snapping => snap_to(*anchor + raw, options.snap) - *anchor,
                        _ => raw,
                    };
                    let view = self.show.views.get_mut(&number).unwrap();
                    for (item, from) in items.iter() {
                        match *item {
                            StageItem::Fixture(id) => {
                                view.fixtures.insert(id, *from + delta);
                            }
                            StageItem::Shape(i) => {
                                if let Some(shape) = view.shapes.get_mut(i) {
                                    shape.pos = *from + delta;
                                }
                            }
                            StageItem::Pool(i) => {
                                if let Some(button) = view.pool_items.get_mut(i) {
                                    button.pos = *from + delta;
                                }
                            }
                        }
                    }
                }
                Some(StageDrag::Corner { index, corner, from }) => {
                    let shape = drag_corner(from, *corner, pos, &map);
                    if let Some(target) = self.show.views.get_mut(&number).and_then(|v| v.shapes.get_mut(*index)) {
                        *target = shape;
                    }
                }
                Some(StageDrag::Marquee { to, .. }) => *to = pos,
                Some(StageDrag::Brush(points)) => {
                    if points.last().is_none_or(|last| map.at(*last).distance(pos) > 3.0) {
                        points.push(map.from(pos));
                    }
                }
                Some(StageDrag::Pan) => self.camera.center -= map.unscale(response.drag_delta()),
                None => {}
            }
        }
        // What is being drawn or picked shows while dragging.
        marquee(&self.stage_drag, painter);
        if let Some(StageDrag::Brush(points)) = &self.stage_drag {
            let stroke = Stroke::new(3.0 * map.camera.zoom, rgb(PALETTE[self.shape_colour]));
            painter.add(egui::Shape::line(points.iter().map(|p| map.at(*p)).collect(), stroke));
        }
        for (_, at) in &handles {
            painter.rect(Rect::from_center_size(*at, vec2(10.0, 10.0)), crate::theme::round(2.0), ACCENT, Stroke::new(1.0, BG()), StrokeKind::Outside);
        }
        if response.drag_stopped() {
            match self.stage_drag.take() {
                Some(StageDrag::Marquee { from, to, add }) => {
                    let (fixtures, pool, shapes) = inside(Rect::from_two_pos(from, to));
                    self.flat_pick(number, &fixtures, &shapes, add);
                    for index in pool {
                        if !self.stage_pool.contains(&index) {
                            self.stage_pool.push(index);
                        }
                    }
                }
                Some(StageDrag::Brush(points)) if points.len() >= 2 => {
                    let bounds = Rect::from_points(&points);
                    let size = bounds.size().max(Vec2::splat(1e-4));
                    let normal = points.iter().map(|p| pos2((p.x - bounds.min.x) / size.x, (p.y - bounds.min.y) / size.y)).collect();
                    self.checkpoint();
                    let colour = PALETTE[self.shape_colour];
                    self.show.views.get_mut(&number).unwrap().shapes.push(StageShape { kind: ShapeKind::Brush(normal), pos: bounds.min, size, colour, width: 3.0, rotation: 0.0 });
                }
                _ => {}
            }
        }
        if response.clicked()
            && let Some(pos) = pointer
        {
            let at = if snapping { snap_to(map.from(pos), options.snap) } else { map.from(pos) };
            let colour = PALETTE[self.shape_colour];
            let shape = |kind: ShapeKind, size: Vec2, width: f32| Some(StageShape { kind, pos: at, size, colour, width, rotation: 0.0 });
            let created = match self.stage_tool {
                StageTool::Pan | StageTool::Brush => None,
                StageTool::Text => shape(ShapeKind::Text("Text".into()), vec2(0.0, 0.035), 1.0),
                StageTool::Line => shape(ShapeKind::Line, vec2(0.2, 0.0), 3.0),
                // As wide as deep in meters, so it starts round.
                StageTool::Circle => shape(ShapeKind::Circle, vec2(0.05, 0.05 * STAGE_WIDTH / STAGE_DEPTH), 2.0),
                StageTool::Square => shape(ShapeKind::Square, vec2(0.1, 0.1 * STAGE_WIDTH / STAGE_DEPTH), 2.0),
            };
            match created {
                Some(shape) => {
                    self.checkpoint();
                    let text = matches!(shape.kind, ShapeKind::Text(_));
                    let shapes = &mut self.show.views.get_mut(&number).unwrap().shapes;
                    shapes.push(shape);
                    let index = shapes.len() - 1;
                    self.flat_pick(number, &[], &[index], false);
                    self.stage_tool = StageTool::Pan;
                    if text {
                        self.entry = Some(Entry::letters(Field::ShapeText(number, index), "Text", "Text"));
                    }
                }
                None => match (hit(pos), add) {
                    (Some(item), true) => self.flat_toggle(item),
                    (Some(item), false) => self.flat_pick_item(number, item, false),
                    (None, false) => self.flat_pick(number, &[], &[], false),
                    (None, true) => {}
                },
            }
        }
    }

    /// Picks fixtures and shapes of the 2D view; without `add` the rest of the view is let go.
    /// Fixtures picked elsewhere (not on this view) stay selected.
    fn flat_pick(&mut self, number: u16, fixtures: &[u32], shapes: &[usize], add: bool) {
        let Some(view) = self.show.views.get(&number) else { return };
        let mut keep: Vec<u32> = self.show.selection.iter().copied().filter(|id| add || !view.fixtures.contains_key(id)).collect();
        for id in fixtures {
            if !keep.contains(id) {
                keep.push(*id);
            }
        }
        self.show.select(&keep);
        if !add {
            self.stage_shapes.clear();
            self.stage_pool.clear();
        }
        for index in shapes {
            if !self.stage_shapes.contains(index) {
                self.stage_shapes.push(*index);
            }
        }
    }

    fn flat_pick_item(&mut self, number: u16, item: StageItem, add: bool) {
        match item {
            StageItem::Fixture(id) => self.flat_pick(number, &[id], &[], add),
            StageItem::Shape(index) => self.flat_pick(number, &[], &[index], add),
            StageItem::Pool(index) => {
                self.flat_pick(number, &[], &[], add);
                if !self.stage_pool.contains(&index) {
                    self.stage_pool.push(index);
                }
            }
        }
    }

    fn flat_toggle(&mut self, item: StageItem) {
        let toggle = |list: &mut Vec<usize>, index: usize| match list.iter().position(|i| *i == index) {
            Some(at) => {
                list.remove(at);
            }
            None => list.push(index),
        };
        match item {
            StageItem::Fixture(id) => self.show.toggle(id),
            StageItem::Shape(index) => toggle(&mut self.stage_shapes, index),
            StageItem::Pool(index) => toggle(&mut self.stage_pool, index),
        }
    }

    fn flat_is_picked(&self, number: u16, item: StageItem) -> bool {
        match item {
            StageItem::Fixture(id) => self.show.is_selected(id) && self.show.views.get(&number).is_some_and(|v| v.fixtures.contains_key(&id)),
            StageItem::Shape(index) => self.stage_shapes.contains(&index),
            StageItem::Pool(index) => self.stage_pool.contains(&index),
        }
    }

    fn stage_tools(&mut self, ui: &mut Ui, number: u16) {
        ui.horizontal_wrapped(|ui| {
            for tool in StageTool::BUTTONS {
                let on = self.stage_tool == tool;
                let response = ui.add(egui::Button::selectable(on, RichText::new(tool.name()).size(13.0)).min_size(vec2(58.0, 30.0)));
                if response.clicked() {
                    // Tapping the tool that is on turns it off: dragging the view pans it again.
                    self.stage_tool = if on { StageTool::Pan } else { tool };
                }
            }
            ui.separator();
            for (index, colour) in PALETTE.iter().enumerate() {
                let (rect, swatch) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                swatch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Shape colour {}", index + 1)));
                let selected = self.shape_colour == index;
                ui.painter().rect(rect, crate::theme::round(3.0), rgb(*colour), Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else { LINE() }), StrokeKind::Inside);
                if swatch.clicked() {
                    self.flat_colour(index);
                }
            }
            ui.separator();
            if ui.add(egui::Button::new(RichText::new("Remove").size(13.0).color(crate::theme::ERROR)).min_size(vec2(70.0, 30.0))).clicked() {
                let Some(view) = self.show.views.get(&number) else { return };
                let fixtures: Vec<u32> = self.show.selection.iter().copied().filter(|id| view.fixtures.contains_key(id)).collect();
                let mut shapes: Vec<usize> = self.stage_shapes.iter().copied().filter(|i| *i < view.shapes.len()).collect();
                let mut pool: Vec<usize> = self.stage_pool.iter().copied().filter(|i| *i < view.pool_items.len()).collect();
                if fixtures.is_empty() && shapes.is_empty() && pool.is_empty() {
                    self.message = Err("Pick fixtures, pool objects or shapes of the view to remove them".into());
                    return;
                }
                self.checkpoint();
                shapes.sort_unstable();
                pool.sort_unstable();
                let view = self.show.views.get_mut(&number).unwrap();
                for index in shapes.into_iter().rev() {
                    view.shapes.remove(index);
                }
                for index in pool.into_iter().rev() {
                    view.pool_items.remove(index);
                }
                for id in fixtures {
                    view.fixtures.remove(&id);
                }
                self.stage_shapes.clear();
                self.stage_pool.clear();
            }
        });
    }

    /// The options of a 2D view window, in tabs: how its fixtures and pool objects look, its grid, tools and title bar.
    pub(super) fn view2d_options(&mut self, ui: &mut Ui) {
        let Some(number) = self.current_view() else {
            ui.label(RichText::new("Store a view first").color(DIM()));
            return;
        };
        let mut options = self.show.views[&number].options.clone();
        ui.horizontal(|ui| {
            for (index, name) in ["Fixt./Chan. Defaults", "Pool Element Defaults", "Layout Data", "Tools", "Title Buttons"].into_iter().enumerate() {
                if super::option_button(ui, self.layout_tab == index, name, vec2(124.0, 40.0)).clicked() {
                    self.layout_tab = index;
                }
            }
        });
        ui.add_space(10.0);
        match self.layout_tab {
            0 => element_options(ui, &mut options.fixtures, true),
            1 => element_options(ui, &mut options.pool, false),
            2 => {
                ui.horizontal(|ui| {
                    number_field(ui, "Grid X", &mut options.grid[0], 0.0..=20.0);
                    number_field(ui, "Grid Y", &mut options.grid[1], 0.0..=20.0);
                    number_field(ui, "Snap Grid X", &mut options.snap[0], 0.0..=20.0);
                    number_field(ui, "Snap Grid Y", &mut options.snap[1], 0.0..=20.0);
                });
                ui.horizontal(|ui| {
                    toggle_field(ui, "Snap Always", &mut options.snap_always);
                    colour_field(ui, "Background", &mut options.background);
                    toggle_field(ui, "Marker", &mut options.marker);
                    toggle_field(ui, "Fast Call", &mut options.fast_call);
                });
                ui.horizontal(|ui| {
                    let names: Vec<&str> = LayoutLayer::ALL.iter().map(|l| l.name()).collect();
                    if let Some(i) = choice_field(ui, "Select Layer", &names, LayoutLayer::ALL.iter().position(|l| *l == options.layer)) {
                        options.layer = LayoutLayer::ALL[i];
                    }
                });
                ui.label(RichText::new("Grid and snap are in meters (0 = none). Without Snap Always moves are free; Alt flips it while dragging. Value shows the programmer and playbacks before effects and masters, Output what goes out, DMX the bytes.").size(12.0).color(DIM()));
            }
            3 => {
                ui.horizontal(|ui| {
                    toggle_field(ui, "Zoom Bar visible", &mut options.zoom_bar);
                    toggle_field(ui, "Rulers visible", &mut options.rulers);
                    let names: Vec<&str> = EditFilter::ALL.iter().map(|f| f.name()).collect();
                    if let Some(i) = choice_field(ui, "Edit Mode", &names, EditFilter::ALL.iter().position(|f| *f == options.edit_filter)) {
                        options.edit_filter = EditFilter::ALL[i];
                    }
                });
                ui.label(RichText::new("Edit Mode says what can be picked and moved while editing: everything, only fixtures, only pool objects, or only text and drawings.").size(12.0).color(DIM()));
            }
            _ => {
                let t = &mut options.title;
                ui.horizontal(|ui| {
                    toggle_field(ui, "Select View", &mut t.select_view);
                    toggle_field(ui, "Setup", &mut t.setup);
                    toggle_field(ui, "Zoom to Fit", &mut t.zoom_fit);
                    toggle_field(ui, "Mouse Mode", &mut t.mouse_mode);
                });
                ui.horizontal(|ui| {
                    toggle_field(ui, "Fast Call", &mut t.fast_call);
                    toggle_field(ui, "Edit Mode", &mut t.edit_mode);
                    toggle_field(ui, "Select Layer", &mut t.select_layer);
                });
                ui.label(RichText::new("Which buttons the title bar of this window shows.").size(12.0).color(DIM()));
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("Reset camera").size(15.0)).min_size(vec2(160.0, 44.0))).clicked() {
                self.camera = Camera::default();
            }
            if ui.add(egui::Button::new(RichText::new("Rename view").size(15.0)).min_size(vec2(160.0, 44.0))).clicked() {
                let name = self.show.views[&number].name.clone();
                self.entry = Some(Entry::letters(Field::ViewName(number), "View name", name));
            }
        });
        if let Some(view) = self.show.views.get_mut(&number)
            && view.options != options
        {
            view.options = options;
        }
    }

    /// The title bar buttons of a 2D view window, right to left, as its Title Buttons option says.
    /// Returns how wide the buttons are, so the window handle leaves them free.
    pub(super) fn stage_header(&mut self, ui: &mut Ui, id: egui::Id, header: Rect, index: usize, link: u16) -> f32 {
        use crate::theme::PANEL3;
        let number = if link > 0 && self.show.views.contains_key(&link) { Some(link) } else { self.current_view() };
        let options = number.and_then(|n| self.show.views.get(&n)).map(|v| v.options.clone()).unwrap_or_default();
        let title = options.title;
        let mut right = header.right() - 6.0;
        let left = header.left() + 110.0;
        let mut place = |width: f32| -> Option<Rect> {
            (right - width >= left).then(|| {
                let rect = Rect::from_min_max(pos2(right - width, header.top() + 3.0), pos2(right, header.bottom() - 3.0));
                right -= width + 4.0;
                rect
            })
        };
        let button = |ui: &mut Ui, rect: Rect, key: &str, text: &str, label: &str, fill: Option<Color32>| -> egui::Response {
            let response = ui.interact(rect, id.with(key), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            let stroke = fill.unwrap_or(LINE());
            ui.painter().rect(rect, crate::theme::round(4.0), fill.unwrap_or(PANEL3()), Stroke::new(1.0, stroke), StrokeKind::Inside);
            ui.painter().with_clip_rect(rect).text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), if fill.is_some() { INK } else { TEXT() });
            response
        };
        let change = |this: &mut Self, edit: &dyn Fn(&mut LayoutOptions)| {
            if let Some(view) = number.and_then(|n| this.show.views.get_mut(&n)) {
                edit(&mut view.options);
            }
        };
        if title.setup
            && let Some(rect) = place(50.0)
        {
            let on = self.stage_edit;
            if button(ui, rect, "setup", "Edit", "2D edit", on.then_some(ACCENT)).clicked() {
                self.header_edit(crate::screens::View::Stage, on);
            }
        }
        if title.zoom_fit
            && let Some(rect) = place(74.0)
            && button(ui, rect, "fit", "Zoom to Fit", "Zoom to Fit", None).clicked()
        {
            self.flat_zoom_fit(number);
        }
        if title.fast_call
            && let Some(rect) = place(64.0)
            && button(ui, rect, "fast-call", "Fast Call", "Fast Call", options.fast_call.then_some(RED)).clicked()
        {
            change(self, &|o| o.fast_call = !o.fast_call);
        }
        if title.mouse_mode
            && let Some(rect) = place(58.0)
            && button(ui, rect, "mouse-mode", self.flat_mouse.name(), "Mouse mode", None).clicked()
        {
            self.flat_mouse = if self.flat_mouse == MouseMode::Select { MouseMode::Move } else { MouseMode::Select };
        }
        if title.select_layer
            && let Some(rect) = place(78.0)
        {
            let response = button(ui, rect, "layer", &format!("{}     ", options.layer.name()), "Select layer", None);
            super::dropdown_arrow(ui.painter(), rect, DIM());
            let names: Vec<String> = LayoutLayer::ALL.iter().map(|l| l.name().to_string()).collect();
            if let Some(i) = super::hold_menu(ui, &response, &names, LayoutLayer::ALL.iter().position(|l| *l == options.layer), 120.0) {
                change(self, &|o| o.layer = LayoutLayer::ALL[i]);
            }
        }
        if title.edit_mode
            && self.stage_edit
            && let Some(rect) = place(136.0)
        {
            let response = button(ui, rect, "edit-mode", &format!("{}     ", options.edit_filter.name()), "Edit mode", None);
            super::dropdown_arrow(ui.painter(), rect, DIM());
            let names: Vec<String> = EditFilter::ALL.iter().map(|f| f.name().to_string()).collect();
            if let Some(i) = super::hold_menu(ui, &response, &names, EditFilter::ALL.iter().position(|f| *f == options.edit_filter), 170.0) {
                change(self, &|o| o.edit_filter = EditFilter::ALL[i]);
            }
        }
        if title.select_view
            && let Some(rect) = place(super::LINK_WIDTH)
        {
            self.link_selector(ui, id, rect, index, crate::screens::View::Stage, link);
        }
        header.right() - right
    }

    /// The selected fixtures that are on the current 2D view, and where they are in meters.
    pub(super) fn flat_picked(&self) -> Vec<(u32, Pos2)> {
        let Some(view) = self.current_view.and_then(|n| self.show.views.get(&n)) else { return Vec::new() };
        self.show.selection.iter().filter_map(|id| view.fixtures.get(id).map(|p| (*id, to_meters(*p)))).collect()
    }

    /// What the 2D edit wheels act on: the picked fixtures and shapes of the view, with their centres in meters.
    fn flat_items(&self) -> Option<(u16, Vec<(StageItem, Pos2)>)> {
        let number = self.current_view?;
        let view = self.show.views.get(&number)?;
        let mut items: Vec<(StageItem, Pos2)> = self.flat_picked().into_iter().map(|(id, p)| (StageItem::Fixture(id), p)).collect();
        items.extend(self.stage_shapes.iter().filter_map(|i| view.shapes.get(*i).map(|s| (StageItem::Shape(*i), to_meters(shape_bounds(s).center())))));
        items.extend(self.stage_pool.iter().filter_map(|i| view.pool_items.get(*i).map(|p| (StageItem::Pool(*i), to_meters(p.pos)))));
        Some((number, items))
    }

    fn flat_shapes(&self) -> Vec<&StageShape> {
        let Some(view) = self.current_view.and_then(|n| self.show.views.get(&n)) else { return Vec::new() };
        self.stage_shapes.iter().filter_map(|i| view.shapes.get(*i)).collect()
    }

    /// Only text is picked: it has no line to set.
    pub(super) fn flat_only_text(&self) -> bool {
        let shapes = self.flat_shapes();
        !shapes.is_empty() && shapes.iter().all(|s| matches!(s.kind, ShapeKind::Text(_)))
    }

    /// The colour the Color wheel shows (the first picked shape's, or the next one to draw).
    pub(super) fn flat_swatch(&self, target: super::wheels::WheelTarget) -> Option<Color32> {
        if !self.stage_edit || self.flat_tool != FlatTool::Options || target != super::wheels::WheelTarget::Flat(0) {
            return None;
        }
        Some(self.flat_shapes().first().map_or(rgb(PALETTE[self.shape_colour.min(PALETTE.len() - 1)]), |s| rgb(s.colour)))
    }

    /// The colour of the picked shapes, and of the next ones.
    pub(super) fn flat_colour(&mut self, index: usize) {
        let index = index.min(PALETTE.len() - 1);
        self.shape_colour = index;
        let shapes = self.stage_shapes.clone();
        if let Some(view) = self.current_view.and_then(|n| self.show.views.get_mut(&n)) {
            for i in shapes {
                if let Some(shape) = view.shapes.get_mut(i) {
                    shape.colour = PALETTE[index];
                }
            }
        }
    }

    /// One picked shape turned on its own axis shows its own angle.
    fn flat_own_angle(&self) -> Option<f32> {
        let shapes = self.flat_shapes();
        (self.world_axis == Axis::Local && shapes.len() == 1 && self.flat_picked().is_empty()).then(|| shapes[0].rotation)
    }

    fn flat_average(items: &[(StageItem, Pos2)]) -> Option<Pos2> {
        (!items.is_empty()).then(|| {
            let n = items.len() as f32;
            pos2(items.iter().map(|(_, p)| p.x).sum::<f32>() / n, items.iter().map(|(_, p)| p.y).sum::<f32>() / n)
        })
    }

    pub(super) fn flat_text(&self, axis: usize) -> (String, String) {
        let items = self.flat_items().map(|(_, items)| items).unwrap_or_default();
        let average = Self::flat_average(&items);
        let names = ["X", "Y"];
        let percent = |v: f32| format!("{:.0}%", v * 100.0);
        match (self.flat_tool, axis) {
            (FlatTool::Move, a) if a < 2 => (format!("{} position", names[a]), average.map_or("—".into(), |p| format!("{:.2} m", p[a]))),
            (FlatTool::Rotate, 0) => match self.flat_own_angle() {
                Some(angle) => ("Rotation".into(), format!("{angle:.0}°")),
                None => ("Turn".into(), format!("{:.0}°", self.flat_amount[0])),
            },
            (FlatTool::Scale, a) if a < 2 => (format!("Scale {}", names[a]), percent(self.flat_amount[1 + a])),
            (FlatTool::Options, 0) => ("Color".into(), String::new()),
            (FlatTool::Options, 1) => ("Size".into(), percent(self.flat_amount[3])),
            (FlatTool::Align(_), a) if a < 2 => (format!("{} spread", names[a]), format!("{:.2} m", self.flat_amount[a])),
            (FlatTool::Options, 2) => ("Line".into(), self.flat_shapes().iter().find(|s| !matches!(s.kind, ShapeKind::Text(_))).map_or("—".into(), |s| format!("{:.0}", s.width))),
            _ => ("—".into(), String::new()),
        }
    }

    pub(super) fn flat_number(&self, axis: usize) -> Option<(f32, f32, f32, f32)> {
        let items = self.flat_items().map(|(_, items)| items).unwrap_or_default();
        match (self.flat_tool, axis) {
            (FlatTool::Move, a) if a < 2 => Self::flat_average(&items).map(|p| (p[a], -100.0, 100.0, 0.05)),
            (FlatTool::Rotate, 0) => Some((self.flat_own_angle().unwrap_or(self.flat_amount[0]), -360.0, 360.0, 1.0)),
            (FlatTool::Scale, a) if a < 2 => Some((self.flat_amount[1 + a] * 100.0, 1.0, 1000.0, 1.0)),
            (FlatTool::Options, 1) => Some((self.flat_amount[3] * 100.0, 1.0, 1000.0, 1.0)),
            (FlatTool::Options, 2) => self.flat_shapes().iter().find(|s| !matches!(s.kind, ShapeKind::Text(_))).map(|s| (s.width, 1.0, 20.0, 1.0)),
            (FlatTool::Align(_), a) if a < 2 => Some((self.flat_amount[a], -100.0, 100.0, 0.05)),
            _ => None,
        }
    }

    /// A typed position moves the picked things there together; a typed scale or size sets it.
    pub(super) fn flat_set(&mut self, axis: usize, value: f32) -> bool {
        let Some((number, items)) = self.flat_items() else { return false };
        match (self.flat_tool, axis) {
            (FlatTool::Move, a) if a < 2 && self.world_axis == Axis::Local => {
                // Local Axis, like the 3D: every picked thing goes to the typed place (0 is the centre of the view).
                for (item, at) in items {
                    let mut to = at;
                    to[a] = value;
                    self.flat_place(number, item, to);
                }
                true
            }
            (FlatTool::Move, a) if a < 2 => {
                let Some(average) = Self::flat_average(&items) else { return false };
                let mut delta = Vec2::ZERO;
                delta[a] = value - average[a];
                self.flat_shift(number, &items, delta);
                true
            }
            (FlatTool::Scale, a) if a < 2 => {
                let factor = value / 100.0 / self.flat_amount[1 + a];
                self.flat_amount[1 + a] = value / 100.0;
                self.flat_scale(number, &items, Some(a), factor);
                true
            }
            (FlatTool::Align(_), a) if a < 2 => {
                let steps = (value - self.flat_amount[a]) / 0.05;
                self.flat_turn(a, steps);
                true
            }
            (FlatTool::Options, 1) => {
                let factor = value / 100.0 / self.flat_amount[3];
                self.flat_amount[3] = value / 100.0;
                self.flat_scale(number, &items, None, factor);
                true
            }
            _ => false,
        }
    }

    pub(super) fn flat_tool_select(&mut self, tool: FlatTool) {
        if self.flat_tool != tool {
            self.checkpoint();
            self.flat_amount = FLAT_START;
            let items = self.flat_items();
            if let FlatTool::Align(_) = tool {
                // Going from one align to another starts again from where the things were before aligning.
                if let (FlatTool::Align(_), Some((base, _)), Some((number, now))) = (self.flat_tool, self.flat_align.clone(), &items)
                    && base.iter().map(|(item, _)| *item).eq(now.iter().map(|(item, _)| *item))
                {
                    for (item, at) in &base {
                        self.flat_place(*number, *item, *at);
                    }
                }
                self.flat_amount = [0.0; 4];
                self.flat_align = self.flat_items().map(|(_, items)| (items, [false; 2]));
            } else {
                self.flat_align = None;
            }
        }
        self.flat_tool = tool;
    }

    /// Puts the centre of one picked thing at `at` meters.
    fn flat_place(&mut self, number: u16, item: StageItem, at: Pos2) {
        let Some(view) = self.show.views.get_mut(&number) else { return };
        match item {
            StageItem::Fixture(id) => {
                view.fixtures.insert(id, from_meters(at));
            }
            StageItem::Shape(i) => {
                if let Some(shape) = view.shapes.get_mut(i) {
                    let now = shape_bounds(shape).center();
                    shape.pos += from_meters(at) - now;
                }
            }
            StageItem::Pool(i) => {
                if let Some(button) = view.pool_items.get_mut(i) {
                    button.pos = from_meters(at);
                }
            }
        }
    }

    pub(super) fn flat_turn(&mut self, axis: usize, steps: f32) {
        let Some((number, items)) = self.flat_items() else { return };
        if items.is_empty() {
            self.message = Err("Pick fixtures or shapes of this 2D view first".into());
            return;
        }
        let local = self.world_axis == Axis::Local;
        match (self.flat_tool, axis) {
            (FlatTool::Move, a) if a < 2 => {
                let mut delta = Vec2::ZERO;
                delta[a] = steps * 0.05;
                self.flat_shift(number, &items, delta);
            }
            (FlatTool::Rotate, 0) => {
                let shapes = items.iter().any(|(item, _)| matches!(item, StageItem::Shape(_)));
                if local && !shapes {
                    self.message = Ok("Local Axis: a fixture in 2D has no direction to turn. Group Axis turns the selection around its centre".into());
                    return;
                }
                self.flat_amount[0] += steps;
                let centre = Self::flat_average(&items).unwrap_or_default();
                let view = self.show.views.get_mut(&number).unwrap();
                for (item, at) in items {
                    // Group Axis carries everything around the centre of the selection; Local turns each shape where it is.
                    let to = if local { at } else { turn(at, centre, steps) };
                    match item {
                        StageItem::Fixture(id) => {
                            view.fixtures.insert(id, from_meters(to));
                        }
                        StageItem::Shape(i) => {
                            let shape = &mut view.shapes[i];
                            shape.rotation = (shape.rotation + steps).rem_euclid(360.0);
                            shape.pos += from_meters(to) - from_meters(at);
                        }
                        StageItem::Pool(i) => view.pool_items[i].pos = from_meters(to),
                    }
                }
            }
            (FlatTool::Scale, a) if a < 2 => {
                let factor = (1.0 + steps * 0.01).max(0.05);
                self.flat_amount[1 + a] *= factor;
                self.flat_scale(number, &items, Some(a), factor);
            }
            (FlatTool::Options, 0) => {
                let count = PALETTE.len() as i32;
                let next = (self.shape_colour as i32 + steps.signum() as i32).rem_euclid(count);
                self.flat_colour(next as usize);
            }
            (FlatTool::Options, 1) => {
                let factor = (1.0 + steps * 0.01).max(0.05);
                self.flat_amount[3] *= factor;
                self.flat_scale(number, &items, None, factor);
            }
            (FlatTool::Align(mode), a) if a < 2 => {
                if self.flat_align.as_ref().is_none_or(|(base, _)| !base.iter().map(|(item, _)| *item).eq(items.iter().map(|(item, _)| *item))) {
                    self.flat_align = Some((items.clone(), [false; 2]));
                }
                self.flat_amount[a] += steps * 0.05;
                let Some((base, touched)) = self.flat_align.as_mut() else { return };
                touched[a] = true;
                let (base, touched, amount) = (base.clone(), *touched, self.flat_amount);
                let count = base.len();
                let origin = base[0].1;
                let start = super::stage3d::align_factor(mode, 0, count);
                for (index, (item, from)) in base.iter().enumerate() {
                    let t = super::stage3d::align_factor(mode, index, count) - start;
                    let mut to = *from;
                    for k in 0..2 {
                        if touched[k] {
                            to[k] = origin[k] + amount[k] * t;
                        }
                    }
                    self.flat_place(number, *item, to);
                }
            }
            (FlatTool::Options, 2) => {
                let view = self.show.views.get_mut(&number).unwrap();
                for (item, _) in items {
                    if let StageItem::Shape(i) = item
                        && !matches!(view.shapes[i].kind, ShapeKind::Text(_))
                    {
                        view.shapes[i].width = (view.shapes[i].width + steps).clamp(1.0, 20.0);
                    }
                }
            }
            _ => return,
        }
        self.show.fresh = true;
    }

    /// Moves everything picked by `delta` meters.
    fn flat_shift(&mut self, number: u16, items: &[(StageItem, Pos2)], delta: Vec2) {
        let step = vec2(delta.x / STAGE_WIDTH, delta.y / STAGE_DEPTH);
        let Some(view) = self.show.views.get_mut(&number) else { return };
        for (item, _) in items {
            match *item {
                StageItem::Fixture(id) => {
                    if let Some(at) = view.fixtures.get_mut(&id) {
                        *at += step;
                    }
                }
                StageItem::Shape(i) => {
                    if let Some(shape) = view.shapes.get_mut(i) {
                        shape.pos += step;
                    }
                }
                StageItem::Pool(i) => {
                    if let Some(button) = view.pool_items.get_mut(i) {
                        button.pos += step;
                    }
                }
            }
        }
    }

    /// Scales the picked shapes by `factor` along one axis (or both, keeping their proportion).
    /// On Group Axis a scale along one axis also spreads everything from the centre of the selection.
    fn flat_scale(&mut self, number: u16, items: &[(StageItem, Pos2)], axis: Option<usize>, factor: f32) {
        let group = axis.is_some() && self.world_axis != Axis::Local;
        let centre = Self::flat_average(items).unwrap_or_default();
        let Some(view) = self.show.views.get_mut(&number) else { return };
        for (item, at) in items {
            let mut to = *at;
            if let (true, Some(a)) = (group, axis) {
                to[a] = centre[a] + (at[a] - centre[a]) * factor;
            }
            match *item {
                StageItem::Fixture(id) => {
                    if group {
                        view.fixtures.insert(id, from_meters(to));
                    }
                }
                StageItem::Pool(i) => {
                    if group && let Some(button) = view.pool_items.get_mut(i) {
                        button.pos = from_meters(to);
                    }
                }
                StageItem::Shape(i) => {
                    let Some(shape) = view.shapes.get_mut(i) else { continue };
                    match axis {
                        Some(a) => scale_shape(shape, a, factor),
                        None => {
                            scale_shape(shape, 0, factor);
                            scale_shape(shape, 1, factor);
                        }
                    }
                    shape.pos += from_meters(to) - from_meters(*at);
                }
            }
        }
    }
}

/// From the 2D view (0 to 1 across the stage) to meters around its centre, like the stage view.
fn to_meters(p: Pos2) -> Pos2 {
    pos2((p.x - 0.5) * STAGE_WIDTH, (p.y - 0.5) * STAGE_DEPTH)
}

fn from_meters(p: Pos2) -> Pos2 {
    pos2(p.x / STAGE_WIDTH + 0.5, p.y / STAGE_DEPTH + 0.5)
}

/// One option of the 2D view options: its name over its control.
fn field<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.set_width(150.0);
        ui.label(RichText::new(name).size(12.0).color(DIM()));
        add(ui)
    })
    .inner
}

fn toggle_field(ui: &mut Ui, name: &str, value: &mut bool) {
    field(ui, name, |ui| {
        let response = super::option_button(ui, *value, if *value { "On" } else { "Off" }, vec2(140.0, 40.0));
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *value, name));
        if response.clicked() {
            *value = !*value;
        }
    });
}

fn number_field(ui: &mut Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    field(ui, name, |ui| {
        let response = ui.add_sized(vec2(140.0, 40.0), egui::DragValue::new(value).range(range).speed(0.05).fixed_decimals(2));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
    });
}

fn colour_field(ui: &mut Ui, name: &str, value: &mut [u8; 3]) {
    field(ui, name, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size = vec2(44.0, 40.0);
            ui.color_edit_button_srgb(value).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            ui.label(RichText::new(format!("{} {} {}", value[0], value[1], value[2])).monospace().size(12.0));
        });
    });
}

fn choice_field(ui: &mut Ui, name: &str, names: &[&str], current: Option<usize>) -> Option<usize> {
    field(ui, name, |ui| {
        let text = current.and_then(|i| names.get(i)).copied().unwrap_or("");
        let response = ui.add(egui::Button::new(RichText::new(format!("{text}      ")).size(14.0).color(TEXT())).fill(BG()).min_size(vec2(140.0, 40.0)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
        super::dropdown_arrow(ui.painter(), response.rect, ACCENT);
        let choices: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        super::hold_menu(ui, &response, &choices, current, 160.0)
    })
}

/// The look of the fixtures (or of the pool objects) of a 2D view.
fn element_options(ui: &mut Ui, look: &mut ElementLook, fixtures: bool) {
    ui.horizontal(|ui| {
        number_field(ui, "Size X", &mut look.size[0], 0.1..=10.0);
        number_field(ui, "Size Y", &mut look.size[1], 0.1..=10.0);
        let names: Vec<&str> = FontSize::ALL.iter().map(|f| f.name()).collect();
        if let Some(i) = choice_field(ui, "Font Size", &names, FontSize::ALL.iter().position(|f| *f == look.font)) {
            look.font = FontSize::ALL[i];
        }
        toggle_field(ui, if fixtures { "Show Fixture ID" } else { "Show ID" }, &mut look.show_id);
    });
    ui.horizontal(|ui| {
        toggle_field(ui, "Show Name", &mut look.show_name);
        toggle_field(ui, "Show Type", &mut look.show_type);
        if fixtures {
            toggle_field(ui, "Show Channel ID", &mut look.show_channel);
        }
    });
    ui.horizontal(|ui| {
        colour_field(ui, "Background Color", &mut look.background);
        colour_field(ui, "Border Color", &mut look.border);
        colour_field(ui, "Text Color", &mut look.text);
    });
    if fixtures {
        ui.horizontal(|ui| {
            toggle_field(ui, "Show Dimmer Bar", &mut look.dimmer_bar);
            toggle_field(ui, "Show Dimmer Value", &mut look.dimmer_value);
            let names: Vec<&str> = Visualization::ALL.iter().map(|v| v.name()).collect();
            if let Some(i) = choice_field(ui, "Visualization", &names, Visualization::ALL.iter().position(|v| *v == look.visualization)) {
                look.visualization = Visualization::ALL[i];
            }
        });
        ui.label(RichText::new("Sizes are in meters. Simple: a box with its dimmer bar, value and color strip. Filled: the box fills with its color at its dimmer. Symbol: the drawing of its kind or its icon. The value is red when the programmer holds the dimmer.").size(12.0).color(DIM()));
    } else {
        ui.label(RichText::new("Pool objects go on the view with Assign: tap a group, preset, effect… then tap the view. Assign Preset 4.1 Thru 4.8 and a tap puts a row.").size(12.0).color(DIM()));
    }
}

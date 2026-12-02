use egui::{Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, vec2};

use super::Console;
use crate::show::{Kind, Look};
use crate::theme::{ACCENT, BG, DIM, LINE};

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(a: V3) -> V3 {
    let length = dot(a, a).sqrt().max(1e-6);
    scale(a, 1.0 / length)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct View3d {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub wide: bool,
    pub cones: bool,
    pub gobos: bool,
    pub haze: u8,
    pub mode: u8,
    pub target: V3,
}

impl Default for View3d {
    fn default() -> Self {
        Self { yaw: 0.5, pitch: 0.32, distance: 14.0, wide: false, cones: true, gobos: false, haze: 1, mode: 0, target: [0.0, 2.5, 0.0] }
    }
}

struct Camera {
    eye: V3,
    right: V3,
    up: V3,
    forward: V3,
    focal: f32,
    center: Pos2,
}

impl Camera {
    fn new(view: &View3d, rect: Rect) -> Self {
        let target = view.target;
        let eye = add(target, scale([view.pitch.cos() * view.yaw.sin(), view.pitch.sin(), view.pitch.cos() * view.yaw.cos()], view.distance));
        let forward = normalize(sub(target, eye));
        let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let focal = rect.height() / (2.0 * 25f32.to_radians().tan());
        Self { eye, right, up, forward, focal, center: rect.center() }
    }

    fn project(&self, point: V3) -> Option<Pos2> {
        let d = sub(point, self.eye);
        let z = dot(d, self.forward);
        (z > 0.1).then(|| self.center + vec2(dot(d, self.right), -dot(d, self.up)) * (self.focal / z))
    }

    fn depth(&self, point: V3) -> f32 {
        dot(sub(point, self.eye), self.forward)
    }
}

pub(super) fn fixture_position(look: &Look) -> V3 {
    let height = if look.kind == Kind::Blinder { 4.5 } else { 6.0 };
    [(look.stage.x - 0.5) * 12.0, height, (look.stage.y - 0.5) * 10.0]
}

pub(super) fn beam_direction(look: &Look) -> V3 {
    match look.kind {
        Kind::Spot => {
            let pan = (look.pan - 0.5) * std::f32::consts::PI * 3.0;
            let tilt = (look.tilt - 0.5) * std::f32::consts::PI * 1.5;
            [tilt.sin() * pan.sin(), -tilt.cos(), tilt.sin() * pan.cos()]
        }
        Kind::Wash => normalize([0.0, -0.9, 0.42]),
        Kind::Blinder => normalize([0.0, -0.15, 1.0]),
    }
}

fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    if points.len() < 3 {
        return points;
    }
    let turn = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<Pos2> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Pos2> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn ring(center: V3, normal: V3, radius: f32, steps: usize) -> Vec<V3> {
    let helper = if normal[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let a = normalize(cross(normal, helper));
    let b = cross(normal, a);
    (0..steps)
        .map(|i| {
            let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
            add(center, add(scale(a, angle.cos() * radius), scale(b, angle.sin() * radius)))
        })
        .collect()
}

fn box_corners(center: V3, size: V3) -> [V3; 8] {
    let [x, y, z] = scale(size, 0.5);
    let c = center;
    [
        add(c, [-x, -y, -z]),
        add(c, [x, -y, -z]),
        add(c, [x, y, -z]),
        add(c, [-x, y, -z]),
        add(c, [-x, -y, z]),
        add(c, [x, -y, z]),
        add(c, [x, y, z]),
        add(c, [-x, y, z]),
    ]
}

impl Console {
    pub(super) fn stage3d(&mut self, ui: &mut Ui) {
        let mut view = self.view3d;
        ui.horizontal(|ui| {
            let toggle = |ui: &mut Ui, on: bool, text: &str| ui.add(egui::Button::selectable(on, RichText::new(text).size(13.0)).min_size(vec2(64.0, 32.0))).clicked();
            if toggle(ui, view.wide, if view.wide { "Wide beam" } else { "Narrow beam" }) {
                view.wide = !view.wide;
            }
            if toggle(ui, view.cones, "Cone") {
                view.cones = !view.cones;
            }
            if toggle(ui, view.gobos, "Gobo") {
                view.gobos = !view.gobos;
            }
            let haze = ["Haze off", "Haze light", "Haze heavy"][view.haze as usize];
            if toggle(ui, view.haze > 0, haze) {
                view.haze = (view.haze + 1) % 3;
            }
            ui.separator();
            for (mode, name) in ["Orbit", "Pan", "Zoom"].into_iter().enumerate() {
                if toggle(ui, view.mode == mode as u8, name) {
                    view.mode = mode as u8;
                }
            }
            if ui.add(egui::Button::new(RichText::new("Reset").size(13.0)).min_size(vec2(60.0, 32.0))).clicked() {
                view = View3d { wide: view.wide, cones: view.cones, gobos: view.gobos, haze: view.haze, mode: view.mode, ..View3d::default() };
            }
            ui.label(RichText::new("1 square = 1 m").size(11.0).color(DIM));
        });
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "3D view"));
        let rect = response.rect;
        let painter = painter.with_clip_rect(rect);
        painter.rect(rect, 4.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
        if response.dragged() {
            let delta = response.drag_delta();
            match view.mode {
                0 => {
                    view.yaw -= delta.x * 0.01;
                    view.pitch = (view.pitch + delta.y * 0.01).clamp(0.05, 1.5);
                }
                1 => {
                    let camera = Camera::new(&view, rect);
                    let meters = view.distance / camera.focal;
                    view.target = add(view.target, add(scale(camera.right, -delta.x * meters), scale(camera.up, delta.y * meters)));
                }
                _ => view.distance = (view.distance * (1.0 + delta.y * 0.005)).clamp(4.0, 60.0),
            }
        }
        if response.hovered() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            view.distance = (view.distance * (1.0 - scroll * 0.001) / zoom).clamp(4.0, 60.0);
        }
        let camera = Camera::new(&view, rect);

        for i in -10i32..=10 {
            let colour = Color32::from_gray(if i % 5 == 0 { 55 } else { 32 });
            let line = |a: V3, b: V3| {
                if let (Some(a), Some(b)) = (camera.project(a), camera.project(b)) {
                    painter.line_segment([a, b], Stroke::new(1.0, colour));
                }
            };
            line([i as f32, 0.0, -8.0], [i as f32, 0.0, 8.0]);
            if i.abs() <= 8 {
                line([-10.0, 0.0, i as f32], [10.0, 0.0, i as f32]);
            }
        }
        for (_, y) in crate::show::TRUSSES {
            let z = (y - 0.5) * 10.0;
            if let (Some(a), Some(b)) = (camera.project([-7.0, 6.2, z]), camera.project([7.0, 6.2, z])) {
                painter.line_segment([a, b], Stroke::new(3.0, Color32::from_gray(90)));
            }
        }

        let now = ui.input(|i| i.time);
        let mut looks = self.live(now);
        looks.sort_by(|a, b| camera.depth(fixture_position(b)).total_cmp(&camera.depth(fixture_position(a))));
        let haze = [0.0, 0.10, 0.26][view.haze as usize];
        let mut nearest: Option<(u32, f32)> = None;
        let pointer = response.interact_pointer_pos();
        for look in &looks {
            let position = fixture_position(look);
            let direction = beam_direction(look);
            let base = match (look.kind, view.wide) {
                (Kind::Spot, false) => 4.0,
                (Kind::Spot, true) => 12.0,
                (Kind::Wash, false) => 12.0,
                (Kind::Wash, true) => 25.0,
                (Kind::Blinder, false) => 25.0,
                (Kind::Blinder, true) => 35.0,
            };
            let angle = (base * (0.5 + look.zoom)).to_radians();
            let length = if direction[1] < -0.05 { (position[1] / -direction[1]).min(25.0) } else { 15.0 };
            let end = add(position, scale(direction, length));
            let radius = length * angle.tan();
            let lit = look.dimmer;
            if lit > 0.01 {
                if view.cones && haze > 0.0 {
                    let mut outline: Vec<Pos2> = ring(end, direction, radius, 20).into_iter().filter_map(|p| camera.project(p)).collect();
                    if let Some(apex) = camera.project(position) {
                        outline.push(apex);
                    }
                    let outline = hull(outline);
                    if outline.len() >= 3 {
                        painter.add(Shape::convex_polygon(outline, look.colour.gamma_multiply(haze * lit), Stroke::NONE));
                    }
                }
                if direction[1] < -0.05 && length < 25.0 {
                    let floor_radius = radius / (-direction[1]).max(0.3);
                    let spot: Vec<Pos2> = ring(end, [0.0, 1.0, 0.0], floor_radius, 28).into_iter().filter_map(|p| camera.project(p)).collect();
                    if spot.len() >= 3 {
                        painter.add(Shape::convex_polygon(spot, look.colour.gamma_multiply(0.55 * lit), Stroke::NONE));
                    }
                    if view.gobos && look.kind == Kind::Spot {
                        for hole in ring(end, [0.0, 1.0, 0.0], floor_radius * 0.55, 6) {
                            let points: Vec<Pos2> = ring(hole, [0.0, 1.0, 0.0], floor_radius * 0.22, 10).into_iter().filter_map(|p| camera.project(p)).collect();
                            if points.len() >= 3 {
                                painter.add(Shape::convex_polygon(points, BG.gamma_multiply(0.85), Stroke::NONE));
                            }
                        }
                    }
                }
            }
            self.draw_fixture(&painter, &camera, look, position, direction);
            if let (Some(pointer), Some(head)) = (pointer, camera.project(position)) {
                let distance = head.distance(pointer);
                if distance < 16.0 && nearest.is_none_or(|(_, best)| distance < best) {
                    nearest = Some((look.id, distance));
                }
            }
        }
        if response.clicked()
            && let Some((id, _)) = nearest
        {
            self.show.toggle(id);
        }
        self.view3d = view;
    }

    fn draw_fixture(&self, painter: &egui::Painter, camera: &Camera, look: &Look, position: V3, direction: V3) {
        let selected = self.show.is_selected(look.id);
        let outline = Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else { Color32::from_gray(110) });
        let body = Color32::from_gray(42);
        let draw_box = |center: V3, size: V3, fill: Color32| {
            let corners = box_corners(center, size);
            let faces = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 5], [0, 3, 7, 4]];
            for face in faces {
                let points: Vec<Pos2> = face.iter().filter_map(|&i| camera.project(corners[i])).collect();
                if points.len() == 4 {
                    painter.add(Shape::convex_polygon(hull(points), fill, outline));
                }
            }
        };
        let glow = look.colour.gamma_multiply(0.2 + 0.8 * look.dimmer);
        match look.kind {
            Kind::Spot => {
                draw_box(add(position, [0.0, 0.18, 0.0]), [0.45, 0.14, 0.32], body);
                let head = add(position, scale(direction, 0.12));
                if let Some(center) = camera.project(head) {
                    let size = (camera.focal / camera.depth(head).max(0.5)) * 0.16;
                    painter.circle(center, size.max(3.0), body, outline);
                    if let Some(lens) = camera.project(add(head, scale(direction, 0.14))) {
                        painter.circle_filled(lens, (size * 0.55).max(2.0), glow);
                    }
                }
            }
            Kind::Wash => {
                draw_box(add(position, [0.0, 0.16, 0.0]), [0.36, 0.1, 0.26], body);
                let can = add(position, scale(direction, 0.1));
                if let Some(center) = camera.project(can) {
                    let size = (camera.focal / camera.depth(can).max(0.5)) * 0.18;
                    painter.circle(center, size.max(3.0), body, outline);
                    painter.circle_filled(center, (size * 0.7).max(2.0), glow);
                }
            }
            Kind::Blinder => {
                draw_box(position, [0.6, 0.3, 0.12], body);
                for x in [-0.15, 0.15] {
                    if let Some(cell) = camera.project(add(position, [x, 0.0, 0.07])) {
                        let size = (camera.focal / camera.depth(position).max(0.5)) * 0.06;
                        painter.circle_filled(cell, size.max(2.0), glow);
                    }
                }
            }
        }
        if let Some(label) = camera.project(add(position, [0.0, 0.5, 0.0])) {
            painter.text(label, egui::Align2::CENTER_BOTTOM, look.id.to_string(), egui::FontId::monospace(10.0), if selected { ACCENT } else { DIM });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn spots_point_down_at_home_and_hulls_are_convex() {
        let look = Look { id: 1, kind: Kind::Spot, dimmer: 1.0, pan: 0.5, tilt: 0.5, colour: Color32::WHITE, zoom: 0.5, shutter: 0.0, focus: 0.5, gobo: 0.0, stage: pos2(0.5, 0.5), extra: Default::default() };
        let down = beam_direction(&look);
        assert!(down[1] < -0.99);
        assert_eq!(fixture_position(&look), [0.0, 6.0, 0.0]);
        let square = hull(vec![pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(0.5, 0.5), pos2(1.0, 1.0), pos2(0.0, 1.0)]);
        assert_eq!(square.len(), 4);
        let view = View3d::default();
        let camera = Camera::new(&view, Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)));
        assert!(camera.project([0.0, 0.0, 0.0]).is_some());
    }
}

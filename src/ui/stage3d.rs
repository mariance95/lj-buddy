use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, vec2};

use super::Console;
use crate::show::{Kind, Look};
use crate::theme::{ACCENT, DIM, LINE};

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
    pub bloom: bool,
    pub grid: bool,
    pub target: V3,
}

impl Default for View3d {
    fn default() -> Self {
        Self { yaw: 0.5, pitch: 0.32, distance: 14.0, wide: false, cones: true, gobos: false, haze: 1, bloom: true, grid: true, target: [0.0, 2.5, 0.0] }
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

fn additive(colour: Color32, strength: f32) -> Color32 {
    let k = strength.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied((colour.r() as f32 * k) as u8, (colour.g() as f32 * k) as u8, (colour.b() as f32 * k) as u8, 0)
}

fn shade(base: u8, normal: V3) -> Color32 {
    let light = normalize([0.4, 0.8, 0.45]);
    let lambert = dot(normalize(normal), light).max(0.0);
    Color32::from_gray((base as f32 * (0.45 + 0.75 * lambert)).min(255.0) as u8)
}

fn soft_disc(painter: &egui::Painter, camera: &Camera, center: V3, normal: V3, radius: f32, colour: Color32, strength: f32) {
    for step in 0..8 {
        let factor = 1.0 - step as f32 * 0.1;
        let part = 0.14;
        let points: Vec<Pos2> = ring(center, normal, radius * factor, 32).into_iter().filter_map(|p| camera.project(p)).collect();
        if points.len() >= 3 {
            painter.add(Shape::convex_polygon(hull(points), additive(colour, strength * part), Stroke::NONE));
        }
    }
}

fn glow(painter: &egui::Painter, at: Pos2, radius: f32, colour: Color32, strength: f32) {
    for (factor, part) in [(4.0, 0.06), (2.6, 0.1), (1.7, 0.18), (1.2, 0.3)] {
        painter.circle_filled(at, radius * factor, additive(colour, strength * part));
    }
}

impl Console {
    pub(super) fn view3d_options(&mut self, ui: &mut Ui) {
        let view = &mut self.view3d;
        let row = |ui: &mut Ui, label: &str, options: &[&str], current: usize| -> Option<usize> {
            let mut chosen = None;
            ui.label(egui::RichText::new(label).size(13.0).color(DIM));
            ui.horizontal(|ui| {
                for (index, option) in options.iter().enumerate() {
                    let response = ui.add(egui::Button::selectable(index == current, egui::RichText::new(*option).size(15.0)).min_size(vec2(112.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label} {option}")));
                    if response.clicked() {
                        chosen = Some(index);
                    }
                }
            });
            chosen
        };
        if let Some(i) = row(ui, "Beam", &["Narrow", "Wide"], view.wide as usize) {
            view.wide = i == 1;
        }
        if let Some(i) = row(ui, "Haze", &["Off", "Light", "Heavy"], view.haze as usize) {
            view.haze = i as u8;
        }
        if let Some(i) = row(ui, "Cones", &["Hide", "Show"], view.cones as usize) {
            view.cones = i == 1;
        }
        if let Some(i) = row(ui, "Gobos", &["Hide", "Show"], view.gobos as usize) {
            view.gobos = i == 1;
        }
        if let Some(i) = row(ui, "Bloom", &["Off", "On"], view.bloom as usize) {
            view.bloom = i == 1;
        }
        if let Some(i) = row(ui, "Grid", &["Hide", "Show"], view.grid as usize) {
            view.grid = i == 1;
        }
        ui.add_space(6.0);
        if ui.add(egui::Button::new(egui::RichText::new("Reset camera").size(15.0)).min_size(vec2(160.0, 44.0))).clicked() {
            *view = View3d { yaw: View3d::default().yaw, pitch: View3d::default().pitch, distance: View3d::default().distance, target: View3d::default().target, ..*view };
        }
        ui.label(egui::RichText::new("Left drag orbits, right drag pans, middle drag or the wheel zooms. 1 square = 1 m").size(12.0).color(DIM));
    }

    pub(super) fn stage3d(&mut self, ui: &mut Ui) {
        let mut view = self.view3d;
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "3D view"));
        let rect = response.rect;
        let painter = painter.with_clip_rect(rect);
        painter.rect(rect, 4.0, Color32::from_rgb(6, 7, 10), Stroke::new(1.0, LINE), StrokeKind::Inside);
        let delta = response.drag_delta();
        let (primary, middle, secondary, touches) = ui.input(|i| (i.pointer.primary_down(), i.pointer.middle_down(), i.pointer.secondary_down(), i.multi_touch()));
        if let Some(touch) = touches {
            view.distance = (view.distance / touch.zoom_delta).clamp(4.0, 60.0);
            let camera = Camera::new(&view, rect);
            let meters = view.distance / camera.focal;
            view.target = add(view.target, add(scale(camera.right, -touch.translation_delta.x * meters), scale(camera.up, touch.translation_delta.y * meters)));
        } else if response.dragged() {
            if secondary {
                let camera = Camera::new(&view, rect);
                let meters = view.distance / camera.focal;
                view.target = add(view.target, add(scale(camera.right, -delta.x * meters), scale(camera.up, delta.y * meters)));
            } else if middle {
                view.distance = (view.distance * (1.0 + delta.y * 0.005)).clamp(4.0, 60.0);
            } else if primary {
                view.yaw -= delta.x * 0.01;
                view.pitch = (view.pitch + delta.y * 0.01).clamp(0.05, 1.5);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            view.distance = (view.distance * (1.0 - scroll * 0.001)).clamp(4.0, 60.0);
        }
        let camera = Camera::new(&view, rect);

        if view.grid {
            for i in -10i32..=10 {
                let colour = Color32::from_gray(if i % 5 == 0 { 55 } else { 30 });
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
        }
        for (_, y) in crate::show::TRUSSES {
            let z = (y - 0.5) * 10.0;
            for offset in [[0.0, 0.12], [0.0, -0.12]] {
                if let (Some(a), Some(b)) = (camera.project([-7.0, 6.35 + offset[1], z - 0.12]), camera.project([7.0, 6.35 + offset[1], z - 0.12])) {
                    painter.line_segment([a, b], Stroke::new(2.0, Color32::from_gray(100)));
                }
                if let (Some(a), Some(b)) = (camera.project([-7.0, 6.35 + offset[1], z + 0.12]), camera.project([7.0, 6.35 + offset[1], z + 0.12])) {
                    painter.line_segment([a, b], Stroke::new(2.0, Color32::from_gray(80)));
                }
            }
        }

        let now = ui.input(|i| i.time);
        let mut looks = self.live(now);
        looks.sort_by(|a, b| camera.depth(fixture_position(b)).total_cmp(&camera.depth(fixture_position(a))));
        let haze = [0.0, 0.55, 1.0][view.haze as usize];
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
            let lit = look.dimmer;
            let mouth = add(position, scale(direction, 0.3));
            if lit > 0.01 {
                if direction[1] < -0.05 && length < 25.0 {
                    let end = add(position, scale(direction, length));
                    let floor_radius = length * angle.tan() / (-direction[1]).max(0.3);
                    soft_disc(&painter, &camera, end, [0.0, 1.0, 0.0], floor_radius, look.colour, 0.9 * lit);
                    if view.gobos && look.kind == Kind::Spot {
                        for hole in ring(end, [0.0, 1.0, 0.0], floor_radius * 0.55, 6) {
                            let points: Vec<Pos2> = ring(hole, [0.0, 1.0, 0.0], floor_radius * 0.2, 12).into_iter().filter_map(|p| camera.project(p)).collect();
                            if points.len() >= 3 {
                                painter.add(Shape::convex_polygon(points, Color32::from_rgb(6, 7, 10).gamma_multiply(0.85), Stroke::NONE));
                            }
                        }
                    }
                }
                if view.cones && haze > 0.0 {
                    let segments = 10;
                    for k in 0..segments {
                        let (t0, t1) = (k as f32 / segments as f32, (k + 1) as f32 / segments as f32);
                        let fade = (1.0 - t0).powf(1.6);
                        for (width, part) in [(1.0, 0.05), (0.7, 0.07), (0.4, 0.1)] {
                            let near = add(position, scale(direction, 0.3 + t0 * length));
                            let far = add(position, scale(direction, 0.3 + t1 * length));
                            let r0 = (0.3 + t0 * length) * angle.tan() * width + 0.06;
                            let r1 = (0.3 + t1 * length) * angle.tan() * width + 0.06;
                            let mut outline: Vec<Pos2> = ring(near, direction, r0, 16).into_iter().filter_map(|p| camera.project(p)).collect();
                            outline.extend(ring(far, direction, r1, 16).into_iter().filter_map(|p| camera.project(p)));
                            let outline = hull(outline);
                            if outline.len() >= 3 {
                                painter.add(Shape::convex_polygon(outline, additive(look.colour, haze * lit * fade * part * 2.0), Stroke::NONE));
                            }
                        }
                    }
                }
            }
            self.draw_fixture(&painter, &camera, look, position, direction);
            if lit > 0.01
                && view.bloom
                && dot(direction, sub(camera.eye, mouth)) > 0.0
                && let Some(lens) = camera.project(mouth)
            {
                let size = (camera.focal / camera.depth(mouth).max(0.5)) * 0.12;
                glow(&painter, lens, size.max(2.0), look.colour, lit);
            }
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
        let edge = Stroke::new(if selected { 1.6 } else { 0.6 }, if selected { ACCENT } else { Color32::from_gray(20) });
        let parts: std::cell::RefCell<Vec<(f32, Shape)>> = std::cell::RefCell::new(Vec::new());
        let mean = |points: &[V3]| points.iter().map(|p| camera.depth(*p)).sum::<f32>() / points.len().max(1) as f32;
        let draw_box = |center: V3, size: V3, base: u8| {
            let corners = box_corners(center, size);
            let faces: [([usize; 4], V3); 6] = [
                ([0, 1, 2, 3], [0.0, 0.0, -1.0]),
                ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
                ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
                ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
                ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
                ([0, 3, 7, 4], [-1.0, 0.0, 0.0]),
            ];
            for (face, normal) in faces {
                let toward = dot(normal, normalize(sub(camera.eye, add(center, [normal[0] * size[0] * 0.5, normal[1] * size[1] * 0.5, normal[2] * size[2] * 0.5])))) > 0.0;
                if !toward {
                    continue;
                }
                let points: Vec<Pos2> = face.iter().filter_map(|&i| camera.project(corners[i])).collect();
                if points.len() == 4 {
                    let depth = mean(&face.map(|i| corners[i]));
                    parts.borrow_mut().push((depth, Shape::convex_polygon(hull(points), shade(base, normal), edge)));
                }
            }
        };
        let cylinder = |from: V3, to: V3, back: f32, front: f32, base: u8| {
            let axis = normalize(sub(to, from));
            let mut points: Vec<Pos2> = ring(from, axis, back, 18).into_iter().filter_map(|p| camera.project(p)).collect();
            points.extend(ring(to, axis, front, 18).into_iter().filter_map(|p| camera.project(p)));
            let outline = hull(points);
            let body = mean(&[from, to]);
            if outline.len() >= 3 {
                parts.borrow_mut().push((body, Shape::convex_polygon(outline, shade(base, [axis[0], 0.4, axis[2]]), edge)));
            }
            let facing = dot(axis, normalize(sub(camera.eye, to))) > 0.0;
            let cap = if facing { (to, front) } else { (from, back) };
            let disc: Vec<Pos2> = ring(cap.0, axis, cap.1, 18).into_iter().filter_map(|p| camera.project(p)).collect();
            if disc.len() >= 3 {
                parts.borrow_mut().push((camera.depth(cap.0) - 0.01, Shape::convex_polygon(disc, shade(base.saturating_sub(10), axis), edge)));
            }
            facing
        };
        let lens_colour = |amount: f32| {
            let lit = look.dimmer;
            let c = look.colour;
            let mix = |v: u8| (18.0 + (v as f32 - 18.0) * lit * amount) as u8;
            Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
        };
        let lens = |at: V3, normal: V3, radius: f32| {
            if dot(normal, normalize(sub(camera.eye, at))) <= 0.0 {
                return;
            }
            let disc: Vec<Pos2> = ring(at, normal, radius, 20).into_iter().filter_map(|p| camera.project(p)).collect();
            if disc.len() >= 3 {
                parts.borrow_mut().push((camera.depth(at) - 0.02, Shape::convex_polygon(disc, lens_colour(1.0), Stroke::new(1.0, Color32::from_gray(60)))));
            }
        };
        match look.kind {
            Kind::Spot => {
                draw_box(add(position, [0.0, 0.26, 0.0]), [0.5, 0.14, 0.36], 70);
                let pan = (look.pan - 0.5) * std::f32::consts::PI * 3.0;
                let side = [pan.cos(), 0.0, -pan.sin()];
                for sign in [-1.0, 1.0] {
                    let arm = add(position, scale(side, 0.24 * sign));
                    draw_box(add(arm, [0.0, 0.08, 0.0]), [0.06 + side[0].abs() * 0.0, 0.26, 0.06], 80);
                }
                let back = add(position, scale(direction, -0.12));
                let front = add(position, scale(direction, 0.28));
                if cylinder(back, front, 0.13, 0.17, 90) {
                    lens(add(front, scale(direction, 0.005)), direction, 0.12);
                }
            }
            Kind::Wash => {
                draw_box(add(position, [0.0, 0.24, 0.0]), [0.44, 0.12, 0.32], 70);
                let back = add(position, scale(direction, -0.08));
                let front = add(position, scale(direction, 0.24));
                if cylinder(back, front, 0.17, 0.2, 85) {
                    let face = add(front, scale(direction, 0.005));
                    lens(face, direction, 0.17);
                    for cell in ring(face, direction, 0.1, 6) {
                        if let Some(at) = camera.project(cell) {
                            let size = (camera.focal / camera.depth(cell).max(0.5)) * 0.025;
                            parts.borrow_mut().push((camera.depth(cell) - 0.03, Shape::circle_filled(at, size.max(1.0), lens_colour(1.2))));
                        }
                    }
                }
            }
            Kind::Blinder => {
                draw_box(position, [0.62, 0.34, 0.14], 60);
                for x in [-0.15, 0.15] {
                    for y in [-0.08, 0.08] {
                        let cell = add(position, [x, y, 0.075]);
                        lens(cell, [0.0, 0.0, 1.0], 0.065);
                    }
                }
            }
        }
        let mut parts = parts.into_inner();
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        painter.extend(parts.into_iter().map(|(_, shape)| shape));
        if let Some(label) = camera.project(add(position, [0.0, 0.6, 0.0])) {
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

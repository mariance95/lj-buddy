use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use crate::show::{Kind, Look};
use crate::theme::{ACCENT, DIM, LINE, TEXT};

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
    pub beam: f32,
    pub cones: f32,
    pub gobos: f32,
    pub haze: f32,
    pub bloom: f32,
    pub grid: f32,
    pub target: V3,
}

impl Default for View3d {
    fn default() -> Self {
        Self { yaw: 0.5, pitch: 0.32, distance: 14.0, beam: 0.3, cones: 1.0, gobos: 0.0, haze: 0.5, bloom: 0.7, grid: 1.0, target: [0.0, 2.5, 0.0] }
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
    if look.place.absolute { look.place.offset } else { add(crate::show::stage_base(look.kind, look.stage), look.place.offset) }
}

pub(super) fn rotate(v: V3, degrees: [f32; 3]) -> V3 {
    let [x, y, z] = degrees.map(f32::to_radians);
    let v = [v[0] * z.cos() - v[1] * z.sin(), v[0] * z.sin() + v[1] * z.cos(), v[2]];
    let v = [v[0], v[1] * x.cos() - v[2] * x.sin(), v[1] * x.sin() + v[2] * x.cos()];
    [v[0] * y.cos() + v[2] * y.sin(), v[1], -v[0] * y.sin() + v[2] * y.cos()]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WorldTool {
    Move,
    Rotate,
    Align(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Axis {
    Local,
    Group,
    World,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Axis::Local => "Local Axis",
            Axis::Group => "Group Axis",
            Axis::World => "World Axis",
        }
    }
}

pub(super) const ALIGNS: [&str; 4] = [">", "<", "<>", "><"];

pub(super) fn align_factor(mode: u8, index: usize, count: usize) -> f32 {
    if count < 2 {
        return 0.0;
    }
    let t = index as f32 / (count - 1) as f32;
    let centre = (index as f32 - (count - 1) as f32 / 2.0) / ((count - 1) as f32 / 2.0);
    match mode {
        0 => t,
        1 => 1.0 - t,
        2 => centre,
        _ => centre.signum() * (1.0 - centre.abs()),
    }
}

pub(super) fn beam_direction(look: &Look) -> V3 {
    rotate(local_direction(look), look.place.rotation)
}

fn local_direction(look: &Look) -> V3 {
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

fn project_all(camera: &Camera, points: impl IntoIterator<Item = V3>) -> Vec<Pos2> {
    let mut out = Vec::new();
    for point in points {
        match camera.project(point) {
            Some(at) if (at - camera.center).length() < 20_000.0 => out.push(at),
            _ => return Vec::new(),
        }
    }
    out
}

fn soft_disc(painter: &egui::Painter, camera: &Camera, center: V3, normal: V3, radius: f32, colour: Color32, strength: f32) {
    for step in 0..8 {
        let factor = 1.0 - step as f32 * 0.1;
        let part = 0.14;
        let points: Vec<Pos2> = project_all(camera, ring(center, normal, radius * factor, 32));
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

fn unit(axis: usize) -> V3 {
    let mut v = [0.0; 3];
    v[axis] = 1.0;
    v
}

impl Console {
    pub(super) fn world_text(&self, axis: usize) -> (String, String) {
        let names = ["X", "Y", "Z"];
        let picked: Vec<&crate::show::Fixture> = self.show.fixtures.iter().filter(|f| self.show.is_selected(f.id)).collect();
        let average = |value: &dyn Fn(&crate::show::Fixture) -> f32| {
            if picked.is_empty() { None } else { Some(picked.iter().map(|f| value(f)).sum::<f32>() / picked.len() as f32) }
        };
        match (self.world_tool, axis) {
            (WorldTool::Align(_), 3) => ("Turn spread".into(), format!("{:.0}°", self.align_amount[3])),
            (_, 3) => ("—".into(), String::new()),
            (WorldTool::Move, a) => (format!("{} position", names[a]), average(&|f| f.place.offset[a]).map_or("—".into(), |v| format!("{v:.2} m"))),
            (WorldTool::Rotate, a) => (format!("{} rotate", names[a]), average(&|f| f.place.rotation[a]).map_or("—".into(), |v| format!("{v:.0}°"))),
            (WorldTool::Align(_), a) => (format!("{} spread", names[a]), format!("{:.2} m", self.align_amount[a])),
        }
    }

    pub(super) fn world_tool_select(&mut self, tool: WorldTool) {
        if let WorldTool::Align(_) = tool
            && self.world_tool != tool
        {
            self.checkpoint();
            let ids = self.show.selection.clone();
            if let Some(base) = &self.align_base
                && base.iter().map(|(id, _)| *id).eq(ids.iter().copied())
                && matches!(self.world_tool, WorldTool::Align(_))
            {
                for (id, place) in base.clone() {
                    if let Some(fixture) = self.show.fixtures.iter_mut().find(|f| f.id == id) {
                        fixture.place = place;
                    }
                }
            }
            self.align_base = Some(ids.iter().filter_map(|id| self.show.fixture(*id).map(|f| (*id, f.place))).collect());
            self.align_amount = [0.0; 4];
            self.align_touched = [false; 4];
        }
        self.world_tool = tool;
    }

    pub(super) fn world_number(&self, axis: usize) -> Option<(f32, f32, f32, f32)> {
        let picked: Vec<&crate::show::Fixture> = self.show.fixtures.iter().filter(|f| self.show.is_selected(f.id)).collect();
        let average = |value: &dyn Fn(&crate::show::Fixture) -> f32| (!picked.is_empty()).then(|| picked.iter().map(|f| value(f)).sum::<f32>() / picked.len() as f32);
        match (self.world_tool, axis) {
            (WorldTool::Align(_), 3) => Some((self.align_amount[3], -360.0, 360.0, 1.0)),
            (_, 3) => None,
            (WorldTool::Move, a) => average(&|f| f.place.offset[a]).map(|v| (v, -100.0, 100.0, 0.05)),
            (WorldTool::Rotate, a) => average(&|f| f.place.rotation[a]).map(|v| (v, 0.0, 360.0, 1.0)),
            (WorldTool::Align(_), a) => Some((self.align_amount[a], -100.0, 100.0, 0.05)),
        }
    }

    /// A typed X, Y or Z position is where every selected fixture goes, on any axis mode:
    /// the same number the fixture sheet shows.
    pub(super) fn world_set(&mut self, axis: usize, value: f32) -> bool {
        if self.world_tool != WorldTool::Move || axis >= 3 {
            return false;
        }
        let ids = self.show.selection.clone();
        for fixture in self.show.fixtures.iter_mut().filter(|f| ids.contains(&f.id)) {
            fixture.place.offset[axis] = value;
        }
        self.show.fresh |= !ids.is_empty();
        true
    }

    pub(super) fn world_turn(&mut self, axis: usize, steps: f32) {
        let ids = self.show.selection.clone();
        if ids.is_empty() {
            self.message = Err("Select fixtures to place them in 3D".into());
            return;
        }
        self.show.fresh = true;
        match self.world_tool {
            WorldTool::Move if axis < 3 => {
                let distance = steps * 0.05;
                let mode = self.world_axis;
                for fixture in self.show.fixtures.iter_mut().filter(|f| ids.contains(&f.id)) {
                    let along = if mode == Axis::Local { rotate(unit(axis), fixture.place.rotation) } else { unit(axis) };
                    fixture.place.offset = add(fixture.place.offset, scale(along, distance));
                }
            }
            WorldTool::Rotate if axis < 3 => {
                let degrees = steps;
                let mut turn = [0.0; 3];
                turn[axis] = degrees;
                let picked: Vec<V3> = self.show.fixtures.iter().filter(|f| ids.contains(&f.id)).map(|f| f.place.offset).collect();
                let centre = match self.world_axis {
                    Axis::Local => None,
                    Axis::Group => Some(scale(picked.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / picked.len() as f32)),
                    Axis::World => Some([0.0, 0.0, 0.0]),
                };
                for fixture in self.show.fixtures.iter_mut().filter(|f| ids.contains(&f.id)) {
                    if let Some(centre) = centre {
                        fixture.place.offset = add(centre, rotate(sub(fixture.place.offset, centre), turn));
                    }
                    fixture.place.rotation[axis] = (fixture.place.rotation[axis] + degrees).rem_euclid(360.0);
                }
            }
            WorldTool::Align(mode) => {
                self.align_amount[axis] += steps * if axis == 3 { 1.0 } else { 0.05 };
                self.align_touched[axis] = true;
                let (amount, touched) = (self.align_amount, self.align_touched);
                let count = ids.len();
                let base = self.align_base.clone().unwrap_or_default();
                let place_of = |id: &u32, show: &crate::show::Show| base.iter().find(|(b, _)| b == id).map(|(_, p)| *p).or_else(|| show.fixture(*id).map(|f| f.place));
                let Some(origin) = ids.first().and_then(|id| place_of(id, &self.show)) else { return };
                let start = align_factor(mode, 0, count);
                for (index, id) in ids.iter().enumerate() {
                    let t = align_factor(mode, index, count) - start;
                    let from = place_of(id, &self.show);
                    if let (Some(from), Some(fixture)) = (from, self.show.fixtures.iter_mut().find(|f| f.id == *id)) {
                        for a in 0..3 {
                            fixture.place.offset[a] = if touched[a] { origin.offset[a] + amount[a] * t } else { from.offset[a] };
                        }
                        fixture.place.rotation[1] = if touched[3] { (origin.rotation[1] + amount[3] * t).rem_euclid(360.0) } else { from.rotation[1] };
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn view3d_options(&mut self, ui: &mut Ui) {
        let view = &mut self.view3d;
        let slider = |ui: &mut Ui, label: &str, value: &mut f32| {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(80.0, 40.0), egui::Label::new(egui::RichText::new(label).size(15.0)));
                let (rect, response) = ui.allocate_exact_size(vec2(220.0, 40.0), Sense::click_and_drag());
                response.widget_info(|| egui::WidgetInfo::slider(true, *value as f64, format!("{label} slider")));
                let track = rect.shrink2(vec2(8.0, 14.0));
                if let Some(pos) = response.interact_pointer_pos() {
                    *value = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                }
                let painter = ui.painter();
                painter.rect_filled(track, crate::theme::round(4.0), Color32::from_gray(20));
                painter.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * *value, track.height())), crate::theme::round(4.0), ACCENT.gamma_multiply(0.8));
                painter.circle(pos2(track.left() + track.width() * *value, track.center().y), 11.0, Color32::from_gray(60), Stroke::new(2.0, ACCENT));
                ui.label(egui::RichText::new(format!("{:.0}%", *value * 100.0)).monospace().color(DIM()));
            });
        };
        slider(ui, "Beam", &mut view.beam);
        slider(ui, "Haze", &mut view.haze);
        slider(ui, "Cones", &mut view.cones);
        slider(ui, "Gobos", &mut view.gobos);
        slider(ui, "Bloom", &mut view.bloom);
        slider(ui, "Grid", &mut view.grid);
        ui.add_space(6.0);
        if ui.add(egui::Button::new(egui::RichText::new("Reset camera").size(15.0)).min_size(vec2(160.0, 44.0))).clicked() {
            *view = View3d { yaw: View3d::default().yaw, pitch: View3d::default().pitch, distance: View3d::default().distance, target: View3d::default().target, ..*view };
        }
        ui.label(egui::RichText::new("Left drag orbits, right drag pans, middle drag or the wheel zooms. 1 square = 1 m").size(12.0).color(DIM()));
    }

    /// The active Stage View: the one chosen in the pool, or the first.
    pub(super) fn current_stage(&self) -> Option<u16> {
        self.show.active_stage()
    }

    pub(super) fn stage3d(&mut self, ui: &mut Ui, link: u16) {
        let current = self.current_stage();
        let pinned = (link > 0 && current != Some(link)).then(|| self.show.stages.get(&link).map(|s| s.places.clone())).flatten();
        let mut view = self.view3d;
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Stage view"));
        let rect = response.rect;
        let painter = painter.with_clip_rect(rect);
        painter.rect(rect, crate::theme::round(4.0), Color32::from_rgb(6, 7, 10), Stroke::new(1.0, LINE()), StrokeKind::Inside);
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
                view.pitch = (view.pitch + delta.y * 0.01).clamp(-1.55, 1.55);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            view.distance = (view.distance * (1.0 - scroll * 0.001)).clamp(4.0, 60.0);
        }
        let camera = Camera::new(&view, rect);

        if view.grid > 0.01 {
            for i in -10i32..=10 {
                let colour = Color32::from_gray(if i % 5 == 0 { 70 } else { 40 }).gamma_multiply(view.grid);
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
        let now = ui.input(|i| i.time);
        let mut looks = self.live(now);
        match (&pinned, current) {
            (Some(places), _) => {
                looks.retain(|l| places.contains_key(&l.id));
                for look in &mut looks {
                    look.place = places[&look.id];
                }
            }
            (None, Some(number)) => looks.retain(|l| self.show.in_stage(number, l.id)),
            (None, None) => looks.clear(),
        }
        looks.sort_by(|a, b| camera.depth(fixture_position(b)).total_cmp(&camera.depth(fixture_position(a))));
        let haze = view.haze;
        let mut nearest: Option<(u32, f32)> = None;
        let pointer = response.interact_pointer_pos();
        for look in &looks {
            let position = fixture_position(look);
            let direction = beam_direction(look);
            let (narrow, wide) = match look.kind {
                Kind::Spot => (2.0, 14.0),
                Kind::Wash => (8.0, 28.0),
                Kind::Blinder => (20.0, 38.0),
            };
            let base = narrow + (wide - narrow) * view.beam;
            let angle = (base * (0.5 + look.zoom)).to_radians();
            let length = if direction[1] < -0.05 { (position[1] / -direction[1]).min(25.0) } else { 15.0 };
            let lit = look.dimmer;
            let mouth = add(position, scale(direction, 0.3));
            if lit > 0.01 {
                if direction[1] < -0.05 && length < 25.0 {
                    let end = add(position, scale(direction, length));
                    let floor_radius = length * angle.tan() / (-direction[1]).max(0.3);
                    soft_disc(&painter, &camera, end, [0.0, 1.0, 0.0], floor_radius, look.colour, 0.9 * lit);
                    if view.gobos > 0.01 && look.kind == Kind::Spot {
                        for hole in ring(end, [0.0, 1.0, 0.0], floor_radius * 0.55, 6) {
                            let points: Vec<Pos2> = project_all(&camera, ring(hole, [0.0, 1.0, 0.0], floor_radius * 0.2, 12));
                            if points.len() >= 3 {
                                painter.add(Shape::convex_polygon(points, Color32::from_rgb(6, 7, 10).gamma_multiply(0.9 * view.gobos), Stroke::NONE));
                            }
                        }
                    }
                }
                if view.cones > 0.01 && haze > 0.01 {
                    let segments = 10;
                    for k in 0..segments {
                        let (t0, t1) = (k as f32 / segments as f32, (k + 1) as f32 / segments as f32);
                        let fade = (1.0 - t0).powf(1.6);
                        for (width, part) in [(1.0, 0.05), (0.7, 0.07), (0.4, 0.1)] {
                            let near = add(position, scale(direction, 0.3 + t0 * length));
                            let far = add(position, scale(direction, 0.3 + t1 * length));
                            let r0 = (0.3 + t0 * length) * angle.tan() * width + 0.06;
                            let r1 = (0.3 + t1 * length) * angle.tan() * width + 0.06;
                            let mut outline: Vec<Pos2> = project_all(&camera, ring(near, direction, r0, 16));
                            let far_points = project_all(&camera, ring(far, direction, r1, 16));
                            if outline.is_empty() || far_points.is_empty() {
                                continue;
                            }
                            outline.extend(far_points);
                            let outline = hull(outline);
                            if outline.len() >= 3 {
                                painter.add(Shape::convex_polygon(outline, additive(look.colour, haze * view.cones * lit * fade * part * 2.2), Stroke::NONE));
                            }
                        }
                    }
                }
            }
            self.draw_fixture(&painter, &camera, look, position, direction);
            if lit > 0.01
                && view.bloom > 0.01
                && dot(direction, sub(camera.eye, mouth)) > 0.0
                && let Some(lens) = camera.project(mouth)
            {
                let size = (camera.focal / camera.depth(mouth).max(0.5)) * 0.12;
                glow(&painter, lens, size.max(2.0), look.colour, lit * view.bloom * 1.4);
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
            self.tap_fixture(id, ui.input(|i| i.modifiers.command));
        }
        // Drawn last so the fixtures never cover it.
        let button = Rect::from_min_size(rect.left_top() + vec2(6.0, 6.0), vec2(96.0, 26.0));
        let picker = ui.put(button, egui::Button::new(egui::RichText::new("Camera     ").size(13.0).color(TEXT())).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, Color32::from_gray(110))));
        super::caret(ui.painter(), egui::pos2(button.right() - 16.0, button.center().y), TEXT());
        picker.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Camera presets"));
        let cameras = [
            ("Front", 0.0, 0.15),
            ("Back", std::f32::consts::PI, 0.15),
            ("Left", -std::f32::consts::FRAC_PI_2, 0.15),
            ("Right", std::f32::consts::FRAC_PI_2, 0.15),
            ("Top", 0.0, 1.55),
            ("Bottom", 0.0, -1.55),
        ];
        let names: Vec<String> = cameras.iter().map(|(name, _, _)| name.to_string()).collect();
        if let Some(i) = super::hold_menu(ui, &picker, &names, None, 120.0) {
            (view.yaw, view.pitch) = (cameras[i].1, cameras[i].2);
        }
        self.view3d = view;
    }

    fn draw_fixture(&self, painter: &egui::Painter, camera: &Camera, look: &Look, position: V3, direction: V3) {
        let selected = self.show.is_selected(look.id);
        let edge = Stroke::new(if selected { 1.6 } else { 0.6 }, if selected { ACCENT } else { Color32::from_gray(20) });
        let parts: std::cell::RefCell<Vec<(f32, Shape)>> = std::cell::RefCell::new(Vec::new());
        let mean = |points: &[V3]| points.iter().map(|p| camera.depth(*p)).sum::<f32>() / points.len().max(1) as f32;
        let rot = look.place.rotation;
        let turn = |p: V3| add(position, rotate(sub(p, position), rot));
        let draw_box = |center: V3, size: V3, base: u8| {
            let corners = box_corners(center, size).map(turn);
            let faces: [([usize; 4], V3); 6] = [
                ([0, 1, 2, 3], [0.0, 0.0, -1.0]),
                ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
                ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
                ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
                ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
                ([0, 3, 7, 4], [-1.0, 0.0, 0.0]),
            ];
            for (face, local) in faces {
                let normal = rotate(local, rot);
                let toward = dot(normal, normalize(sub(camera.eye, turn(add(center, [local[0] * size[0] * 0.5, local[1] * size[1] * 0.5, local[2] * size[2] * 0.5]))))) > 0.0;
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
            let mut points: Vec<Pos2> = project_all(camera, ring(from, axis, back, 18));
            let front_points = project_all(camera, ring(to, axis, front, 18));
            if points.is_empty() || front_points.is_empty() {
                return false;
            }
            points.extend(front_points);
            let outline = hull(points);
            let body = mean(&[from, to]);
            if outline.len() >= 3 {
                parts.borrow_mut().push((body, Shape::convex_polygon(outline, shade(base, [axis[0], 0.4, axis[2]]), edge)));
            }
            let facing = dot(axis, normalize(sub(camera.eye, to))) > 0.0;
            let cap = if facing { (to, front) } else { (from, back) };
            let disc: Vec<Pos2> = project_all(camera, ring(cap.0, axis, cap.1, 18));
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
            let disc: Vec<Pos2> = project_all(camera, ring(at, normal, radius, 20));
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
                        let cell = turn(add(position, [x, y, 0.075]));
                        lens(cell, rotate([0.0, 0.0, 1.0], rot), 0.065);
                    }
                }
            }
        }
        let mut parts = parts.into_inner();
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        painter.extend(parts.into_iter().map(|(_, shape)| shape));
        if let Some(label) = camera.project(add(position, [0.0, 0.6, 0.0])) {
            painter.text(label, egui::Align2::CENTER_BOTTOM, look.id.to_string(), egui::FontId::monospace(10.0), if selected { ACCENT } else { DIM() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn spots_point_down_at_home_and_hulls_are_convex() {
        let look = Look { id: 1, kind: Kind::Spot, dimmer: 1.0, pan: 0.5, tilt: 0.5, colour: Color32::WHITE, zoom: 0.5, shutter: 0.0, focus: 0.5, gobo: 0.0, stage: pos2(0.5, 0.5), extra: Default::default(), place: Default::default() };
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

use std::f32::consts::{PI, TAU};

use egui::{Align2, Color32, FontId, Layout, Painter, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::Console;
use crate::effects::Channel;
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL, PANEL2, PANEL3, TEXT, INK};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Feature {
    Dimmer,
    Position,
    Colour,
    Gobo,
    Beam,
    Focus,
    Control,
}

impl Feature {
    pub const ALL: [Feature; 7] = [Feature::Dimmer, Feature::Position, Feature::Colour, Feature::Gobo, Feature::Beam, Feature::Focus, Feature::Control];

    pub fn name(self) -> &'static str {
        match self {
            Feature::Dimmer => "Dimmer",
            Feature::Position => "Pan/Tilt",
            Feature::Colour => "Colour",
            Feature::Gobo => "Gobo",
            Feature::Beam => "Beam",
            Feature::Focus => "Focus",
            Feature::Control => "Control",
        }
    }

    fn raw_channels(self) -> &'static [Channel] {
        match self {
            Feature::Dimmer => &[Channel::Dimmer, Channel::Shutter],
            Feature::Position => &[Channel::Pan, Channel::Tilt],
            Feature::Colour => &[Channel::Red, Channel::Green, Channel::Blue, Channel::White, Channel::ColourWheel],
            Feature::Gobo => &[Channel::Gobo, Channel::GoboRotation],
            Feature::Beam => &[Channel::Prism, Channel::PrismRotation, Channel::Frost, Channel::Iris],
            Feature::Focus => &[Channel::Focus, Channel::Zoom],
            Feature::Control => &[Channel::Speed, Channel::Control],
        }
    }

    fn elements(self) -> &'static [Element] {
        match self {
            Feature::Dimmer => &[Element::Fader(Channel::Dimmer, "Dimmer"), Element::Fader(Channel::Shutter, "Strobe")],
            Feature::Position => &[Element::Pad, Element::Fader(Channel::Pan, "Pan"), Element::Fader(Channel::Tilt, "Tilt")],
            Feature::Colour => &[
                Element::Wheel(Wheel::Colour),
                Element::Picker,
                Element::Fader(Channel::Red, "Red"),
                Element::Fader(Channel::Green, "Green"),
                Element::Fader(Channel::Blue, "Blue"),
                Element::Fader(Channel::White, "White"),
            ],
            Feature::Gobo => &[Element::Wheel(Wheel::Gobo), Element::Fader(Channel::GoboRotation, "Gobo Rot")],
            Feature::Beam => &[
                Element::Wheel(Wheel::Prism),
                Element::Fader(Channel::PrismRotation, "Prism Rot"),
                Element::Wheel(Wheel::Frost),
                Element::Fader(Channel::Iris, "Iris"),
            ],
            Feature::Focus => &[Element::Fader(Channel::Focus, "Focus"), Element::Fader(Channel::Zoom, "Zoom")],
            Feature::Control => &[Element::Commands, Element::Fader(Channel::Speed, "PT Speed")],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Element {
    Fader(Channel, &'static str),
    Pad,
    Picker,
    Wheel(Wheel),
    Commands,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wheel {
    Colour,
    Gobo,
    Prism,
    Frost,
}

const COLOURS: [(&str, [u8; 3]); 14] = [
    ("White", [255, 255, 255]),
    ("Red", [255, 40, 40]),
    ("Blue", [40, 80, 255]),
    ("Green", [40, 220, 90]),
    ("Yellow", [255, 230, 60]),
    ("Magenta", [255, 60, 200]),
    ("Light Blue", [120, 200, 255]),
    ("Orange", [255, 150, 30]),
    ("Pink", [255, 150, 190]),
    ("Light Green", [160, 255, 140]),
    ("CTO 3200K", [255, 200, 140]),
    ("UV", [120, 40, 255]),
    ("Dark Blue", [20, 30, 160]),
    ("Lavender", [190, 160, 255]),
];
const GOBOS: [&str; 14] = ["Open", "Dots", "Star", "Bars", "Ring", "Triangle", "Cross", "Flower", "Half", "Grid", "Spokes", "Breakup", "Square", "Tunnel"];
const PRISMS: [&str; 4] = ["Open", "3-Facet", "6-Linear", "8-Facet"];
const FROSTS: [&str; 4] = ["Open", "Light", "Medium", "Heavy"];
const SWATCHES: [[u8; 3]; 12] = [
    [255, 255, 255],
    [255, 0, 0],
    [255, 128, 0],
    [255, 220, 0],
    [128, 255, 0],
    [0, 255, 0],
    [0, 255, 200],
    [0, 160, 255],
    [0, 0, 255],
    [128, 0, 255],
    [255, 0, 255],
    [255, 0, 100],
];
const BODY_HEIGHT: f32 = 280.0;
const COMMANDS: [(&str, f32); 4] = [("Idle", 0.0), ("Lamp On", 0.2), ("Lamp Off", 0.4), ("Reset", 0.8)];

impl Wheel {
    fn name(self) -> &'static str {
        match self {
            Wheel::Colour => "Colour wheel",
            Wheel::Gobo => "Gobo wheel",
            Wheel::Prism => "Prism wheel",
            Wheel::Frost => "Frost wheel",
        }
    }

    fn channel(self) -> Channel {
        match self {
            Wheel::Colour => Channel::ColourWheel,
            Wheel::Gobo => Channel::Gobo,
            Wheel::Prism => Channel::Prism,
            Wheel::Frost => Channel::Frost,
        }
    }

    fn slots(self) -> Vec<&'static str> {
        match self {
            Wheel::Colour => COLOURS.iter().map(|c| c.0).collect(),
            Wheel::Gobo => GOBOS.to_vec(),
            Wheel::Prism => PRISMS.to_vec(),
            Wheel::Frost => FROSTS.to_vec(),
        }
    }

    fn draw_slot(self, painter: &Painter, centre: Pos2, radius: f32, index: usize) {
        let ink = Color32::from_gray(230);
        let thin = Stroke::new((radius * 0.14).max(1.0), ink);
        match self {
            Wheel::Colour => {
                let [r, g, b] = COLOURS[index].1;
                painter.circle(centre, radius, Color32::from_rgb(r, g, b), Stroke::new(1.0, Color32::BLACK));
            }
            Wheel::Gobo => {
                painter.circle_filled(centre, radius, Color32::from_gray(12));
                draw_gobo(painter, centre, radius * 0.8, index, ink);
                painter.circle_stroke(centre, radius, Stroke::new(1.0, LINE()));
            }
            Wheel::Prism => {
                painter.circle(centre, radius, Color32::from_gray(16), Stroke::new(1.0, LINE()));
                let facets = [0, 3, 6, 8][index];
                match facets {
                    0 => {}
                    6 => {
                        for k in 0..3 {
                            let x = centre.x + (k as f32 - 1.0) * radius * 0.5;
                            painter.line_segment([pos2(x, centre.y - radius * 0.7), pos2(x, centre.y + radius * 0.7)], thin);
                        }
                    }
                    n => {
                        let points: Vec<Pos2> = (0..n).map(|k| centre + Vec2::angled(k as f32 / n as f32 * TAU - PI / 2.0) * radius * 0.75).collect();
                        painter.add(egui::Shape::closed_line(points.clone(), thin));
                        for p in points {
                            painter.line_segment([centre, p], Stroke::new(1.0, ink.gamma_multiply(0.6)));
                        }
                    }
                }
            }
            Wheel::Frost => {
                let haze = [0.0, 0.25, 0.5, 0.8][index];
                painter.circle(centre, radius, Color32::from_white_alpha((haze * 200.0) as u8), Stroke::new(1.0, LINE()));
                if index == 0 {
                    painter.circle_stroke(centre, radius * 0.6, Stroke::new(1.0, ink.gamma_multiply(0.5)));
                }
            }
        }
    }
}

fn draw_gobo(painter: &Painter, c: Pos2, r: f32, index: usize, ink: Color32) {
    let line = Stroke::new((r * 0.16).max(1.0), ink);
    let at = |angle: f32, distance: f32| c + Vec2::angled(angle) * distance;
    match index {
        0 => {}
        1 => {
            for k in 0..6 {
                painter.circle_filled(at(k as f32 / 6.0 * TAU, r * 0.6), r * 0.16, ink);
            }
            painter.circle_filled(c, r * 0.16, ink);
        }
        2 => {
            let points: Vec<Pos2> = (0..10).map(|k| at(k as f32 / 10.0 * TAU - PI / 2.0, if k % 2 == 0 { r } else { r * 0.42 })).collect();
            painter.add(egui::Shape::closed_line(points, line));
        }
        3 => {
            for k in 0..4 {
                let x = c.x + (k as f32 - 1.5) * r * 0.45;
                painter.line_segment([pos2(x, c.y - r * 0.8), pos2(x, c.y + r * 0.8)], line);
            }
        }
        4 => {
            painter.circle_stroke(c, r * 0.75, line);
        }
        5 => {
            let points: Vec<Pos2> = (0..3).map(|k| at(k as f32 / 3.0 * TAU - PI / 2.0, r * 0.85)).collect();
            painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
        }
        6 => {
            painter.line_segment([at(0.0, r * 0.85), at(PI, r * 0.85)], line);
            painter.line_segment([at(PI / 2.0, r * 0.85), at(-PI / 2.0, r * 0.85)], line);
        }
        7 => {
            for k in 0..5 {
                painter.circle_stroke(at(k as f32 / 5.0 * TAU, r * 0.45), r * 0.35, Stroke::new(1.0, ink));
            }
        }
        8 => {
            painter.add(egui::Shape::convex_polygon(vec![pos2(c.x, c.y - r * 0.85), pos2(c.x + r * 0.85, c.y), pos2(c.x, c.y + r * 0.85)], ink, Stroke::NONE));
        }
        9 => {
            for k in 0..3 {
                let d = (k as f32 - 1.0) * r * 0.5;
                painter.line_segment([pos2(c.x + d, c.y - r * 0.75), pos2(c.x + d, c.y + r * 0.75)], Stroke::new(1.0, ink));
                painter.line_segment([pos2(c.x - r * 0.75, c.y + d), pos2(c.x + r * 0.75, c.y + d)], Stroke::new(1.0, ink));
            }
        }
        10 => {
            for k in 0..8 {
                painter.line_segment([c, at(k as f32 / 8.0 * TAU, r * 0.9)], Stroke::new(1.5, ink));
            }
        }
        11 => {
            for k in 0..9 {
                let angle = k as f32 * 2.4;
                painter.circle_filled(at(angle, r * (0.2 + (k % 4) as f32 * 0.2)), r * (0.08 + (k % 3) as f32 * 0.05), ink);
            }
        }
        12 => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(r * 1.2, r * 1.2)), crate::theme::round(0.0), line, StrokeKind::Middle);
        }
        _ => {
            for k in 1..4 {
                painter.circle_stroke(c, r * k as f32 * 0.28, Stroke::new(1.0, ink));
            }
        }
    }
}

fn fader(ui: &mut Ui, size: Vec2, vertical: bool, label: &str, value: Option<f32>) -> Option<f32> {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{label} fader")));
    let painter = ui.painter();
    painter.rect(rect, crate::theme::round(6.0), PANEL2(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    let level = value.unwrap_or(0.0);
    let text = value.map_or("--".to_string(), crate::show::value_text);
    let mut job = egui::text::LayoutJob::simple(label.to_string(), FontId::proportional(12.0), TEXT(), rect.width() - 6.0);
    job.halign = egui::Align::Center;
    let title = painter.layout_job(job);
    let track = if vertical {
        Rect::from_min_max(pos2(rect.center().x - 7.0, rect.top() + title.size().y + 14.0), pos2(rect.center().x + 7.0, rect.bottom() - 24.0))
    } else {
        Rect::from_min_max(pos2(rect.left() + 90.0, rect.center().y - 7.0), pos2(rect.right() - 56.0, rect.center().y + 7.0))
    };
    painter.rect_filled(track, crate::theme::round(4.0), Color32::BLACK);
    let filled = if vertical {
        Rect::from_min_max(pos2(track.left(), track.bottom() - track.height() * level), track.max)
    } else {
        Rect::from_min_max(track.min, pos2(track.left() + track.width() * level, track.bottom()))
    };
    let tint = if value.is_some() { ACCENT } else { DIM() };
    painter.rect_filled(filled, crate::theme::round(4.0), tint.gamma_multiply(0.8));
    let knob = if vertical { Rect::from_center_size(pos2(track.center().x, filled.top()), vec2(track.width() + 18.0, 10.0)) } else { Rect::from_center_size(pos2(filled.right(), track.center().y), vec2(10.0, track.height() + 18.0)) };
    painter.rect(knob, crate::theme::round(3.0), PANEL3(), Stroke::new(1.5, tint), StrokeKind::Inside);
    if vertical {
        painter.galley(rect.center_top() + vec2(0.0, 6.0), title, TEXT());
        painter.text(rect.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, text, FontId::monospace(11.0), tint);
    } else {
        painter.text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), TEXT());
        painter.text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, text, FontId::monospace(11.0), tint);
    }
    let pos = response.interact_pointer_pos()?;
    Some(if vertical { (track.bottom() - pos.y) / track.height() } else { (pos.x - track.left()) / track.width() }.clamp(0.0, 1.0))
}

fn wheel(ui: &mut Ui, side: f32, wheel: Wheel, current: Option<usize>) -> Option<usize> {
    let slots = wheel.slots();
    let count = slots.len();
    let (rect, response) = ui.allocate_exact_size(vec2(side, side + 20.0), Sense::click_and_drag());
    let disc = Rect::from_min_size(rect.min, vec2(side, side));
    let centre = disc.center();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, wheel.name()));
    let id = response.id.with("turn");
    let step = TAU / count as f32;
    let selected = current.unwrap_or(0);
    let mut turn: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    if response.dragged()
        && let (Some(pos), Some(previous)) = (response.interact_pointer_pos(), ui.input(|i| i.pointer.interact_pos().map(|p| p - i.pointer.delta())))
    {
        let a = (pos - centre).angle();
        let b = (previous - centre).angle();
        let mut delta = a - b;
        if delta > PI {
            delta -= TAU;
        } else if delta < -PI {
            delta += TAU;
        }
        turn += delta;
    }
    let mut chosen = None;
    if response.drag_stopped() {
        let moved = (-turn / step).round() as i64;
        chosen = Some((selected as i64 + moved).rem_euclid(count as i64) as usize);
        turn = 0.0;
    }
    ui.data_mut(|d| d.insert_temp(id, turn));
    let painter = ui.painter_at(rect);
    let radius = side / 2.0 - 2.0;
    painter.circle(centre, radius, Color32::from_gray(34), Stroke::new(2.0, LINE()));
    painter.circle(centre, radius * 0.28, PANEL(), Stroke::new(1.0, LINE()));
    let hole = (radius * 0.62 * (PI / count as f32).sin()).min(radius * 0.2);
    for (index, name) in slots.iter().enumerate() {
        let angle = -PI / 2.0 + (index as f32 - selected as f32) * step + turn;
        let at = centre + Vec2::angled(angle) * radius * 0.68;
        wheel.draw_slot(&painter, at, hole, index);
        let hit = Rect::from_center_size(at, Vec2::splat(hole * 2.0));
        let slot = ui.interact(hit, response.id.with(("slot", index)), Sense::click());
        slot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} slot {name}", wheel.name())));
        if slot.clicked() {
            chosen = Some(index);
        }
    }
    let stop = centre + vec2(0.0, -radius * 0.68 - hole - 4.0);
    painter.add(egui::Shape::convex_polygon(vec![stop, stop + vec2(-7.0, -10.0), stop + vec2(7.0, -10.0)], ACCENT, Stroke::NONE));
    let name = current.map_or("--", |i| slots[i]);
    painter.text(centre, Align2::CENTER_CENTER, (selected + 1).to_string(), FontId::monospace((radius * 0.18).clamp(10.0, 20.0)), if current.is_some() { ACCENT } else { DIM() });
    ui.painter().text(rect.center_bottom(), Align2::CENTER_BOTTOM, format!("{} · {name}", wheel.name()), FontId::proportional(12.0), TEXT());
    if turn != 0.0 {
        ui.ctx().request_repaint();
    }
    chosen
}

fn pad(ui: &mut Ui, side: f32, value: Option<(f32, f32)>) -> Option<(f32, f32)> {
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Pan tilt pad"));
    let painter = ui.painter();
    painter.rect(rect, crate::theme::round(6.0), Color32::BLACK, Stroke::new(1.0, LINE()), StrokeKind::Inside);
    for k in 1..4 {
        let t = k as f32 / 4.0;
        painter.line_segment([pos2(rect.left() + rect.width() * t, rect.top()), pos2(rect.left() + rect.width() * t, rect.bottom())], Stroke::new(1.0, Color32::from_gray(30)));
        painter.line_segment([pos2(rect.left(), rect.top() + rect.height() * t), pos2(rect.right(), rect.top() + rect.height() * t)], Stroke::new(1.0, Color32::from_gray(30)));
    }
    if let Some((pan, tilt)) = value {
        let at = pos2(rect.left() + pan * rect.width(), rect.bottom() - tilt * rect.height());
        painter.circle(at, 9.0, ACCENT.gamma_multiply(0.4), Stroke::new(2.0, ACCENT));
    }
    painter.text(rect.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, "Pan / Tilt", FontId::proportional(12.0), DIM());
    let pos = response.interact_pointer_pos()?;
    Some((((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0), ((rect.bottom() - pos.y) / rect.height()).clamp(0.0, 1.0)))
}

impl Console {
    fn slot_of(&self, wheel: Wheel) -> Option<usize> {
        let count = wheel.slots().len();
        self.control_value(wheel.channel()).map(|v| ((v * count as f32) as usize).min(count - 1))
    }

    pub(super) fn set_colour(&mut self, colour: Color32) {
        for (channel, byte) in [(Channel::Red, colour.r()), (Channel::Green, colour.g()), (Channel::Blue, colour.b())] {
            self.set_control(channel, byte as f32 / 255.0);
        }
    }

    fn element(&mut self, ui: &mut Ui, element: Element, vertical: bool, extent: f32) {
        let selected = self.can_control();
        match element {
            Element::Fader(channel, label) => {
                let size = if vertical { vec2(extent, 48.0) } else { vec2(64.0, extent) };
                let value = self.control_value(channel);
                if let Some(level) = fader(ui, size, !vertical, label, value)
                    && selected
                {
                    self.set_control(channel, level);
                }
            }
            Element::Pad => {
                let value = self.control_value(Channel::Pan).zip(self.control_value(Channel::Tilt));
                if let Some((pan, tilt)) = pad(ui, extent, value)
                    && selected
                {
                    self.set_control(Channel::Pan, pan);
                    self.set_control(Channel::Tilt, tilt);
                }
            }
            Element::Wheel(kind) => {
                let current = self.slot_of(kind);
                if let Some(index) = wheel(ui, (extent - 20.0).max(120.0), kind, current)
                    && selected
                {
                    let count = kind.slots().len() as f32;
                    self.set_control(kind.channel(), (index as f32 + 0.5) / count);
                    self.message = Ok(format!("{} {}", kind.name(), kind.slots()[index]));
                }
            }
            Element::Picker => self.colour_picker_body(ui, extent),
            Element::Commands => {
                let current = self.control_value(Channel::Control);
                let size = if vertical { vec2(extent, 44.0) } else { vec2(110.0, 44.0) };
                ui.allocate_ui_with_layout(vec2(size.x, extent), Layout::top_down(egui::Align::Min), |ui| {
                    for (name, value) in COMMANDS {
                        let on = current.is_some_and(|c| (c - value).abs() < 0.05);
                        let button = egui::Button::new(RichText::new(name).size(14.0).color(if on { INK } else { TEXT() })).fill(if on { ACCENT } else { PANEL2() }).min_size(size);
                        if ui.add(button).clicked() && selected {
                            self.set_control(Channel::Control, value);
                            self.message = Ok(format!("Control: {name}"));
                        }
                    }
                });
            }
        }
    }

    fn colour_picker_body(&mut self, ui: &mut Ui, side: f32) {
        let selected = self.can_control();
        let colour = match self.draft() {
            Some(draft) => draft.colour.as_ref().map_or(Color32::WHITE, |c| c.rgb),
            None if self.show.selection.is_empty() => self.show.universal.colour.as_ref().map_or(Color32::WHITE, |c| c.rgb),
            None => self.show.fixtures.iter().find(|f| self.show.is_selected(f.id) && f.has(Channel::Red)).map_or(Color32::WHITE, |f| f.colour.rgb),
        };
        ui.allocate_ui_with_layout(vec2(side + 44.0, side + 70.0), Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.horizontal(|ui| {
                let picked = super::pools::colour_field_sized(ui, colour, side);
                if picked != colour && selected {
                    self.set_colour(picked);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(side + 40.0);
                for (index, [r, g, b]) in SWATCHES.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Swatch colour {}", index + 1)));
                    let swatch = Color32::from_rgb(*r, *g, *b);
                    ui.painter().rect(rect, crate::theme::round(4.0), swatch, Stroke::new(1.0, if swatch == colour { ACCENT } else { LINE() }), StrokeKind::Inside);
                    if response.clicked() && selected {
                        self.set_colour(swatch);
                    }
                }
            });
        });
    }

    fn feature_channels(&self) -> Vec<Channel> {
        let picked: Vec<&crate::show::Fixture> = self.show.fixtures.iter().filter(|f| self.show.is_selected(f.id)).collect();
        let fixtures = if picked.is_empty() { self.show.fixtures.iter().collect() } else { picked };
        let mut channels: Vec<Channel> = fixtures.iter().flat_map(|f| f.channel_list()).collect();
        channels.sort();
        channels.dedup();
        channels
    }

    fn elements_for(&self, feature: Feature) -> Vec<Element> {
        let channels = self.feature_channels();
        feature
            .elements()
            .iter()
            .copied()
            .filter(|element| match element {
                Element::Fader(channel, _) => channels.contains(channel),
                Element::Pad => channels.contains(&Channel::Pan),
                Element::Picker => channels.contains(&Channel::Red),
                Element::Wheel(wheel) => channels.contains(&wheel.channel()),
                Element::Commands => channels.contains(&Channel::Control),
            })
            .collect()
    }

    fn body_elements(&self, feature: Feature) -> Vec<Element> {
        if !self.controls_raw {
            return self.elements_for(feature);
        }
        let channels = self.feature_channels();
        feature.raw_channels().iter().filter(|c| channels.contains(c)).map(|c| Element::Fader(*c, c.name())).collect()
    }

    fn body_width(elements: &[Element]) -> f32 {
        let widths: f32 = elements
            .iter()
            .map(|element| match element {
                Element::Fader(..) => 64.0,
                Element::Pad => BODY_HEIGHT,
                Element::Wheel(_) => BODY_HEIGHT - 20.0,
                Element::Picker => 254.0,
                Element::Commands => 110.0,
            })
            .sum();
        widths + 8.0 * elements.len().saturating_sub(1) as f32
    }

    fn feature_body(&mut self, ui: &mut Ui, elements: Vec<Element>) {
        if elements.is_empty() {
            ui.label(RichText::new("No fixture has these attributes").color(DIM()));
            return;
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for element in elements.into_iter().rev() {
                let extent = match element {
                    Element::Picker => 210.0,
                    _ => BODY_HEIGHT,
                };
                self.element(ui, element, false, extent);
            }
        });
    }

    fn feature_button(&mut self, ui: &mut Ui, feature: Feature, size: Vec2, label: String) -> bool {
        let on = self.controls_open == Some(feature);
        let (fill, ink) = if on { (ACCENT, BG()) } else { (PANEL2(), TEXT()) };
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
        let stroke = Stroke::new(1.0, if response.hovered() { ACCENT } else { LINE() });
        ui.painter().rect(rect, crate::theme::round(6.0), if response.is_pointer_button_down_on() && !on { PANEL3() } else { fill }, stroke, StrokeKind::Inside);
        ui.painter().with_clip_rect(rect).text(rect.center(), Align2::CENTER_CENTER, feature.name(), FontId::proportional(14.0), ink);
        if response.clicked() {
            self.controls_anchor = Some(rect);
        }
        response.clicked()
    }

    fn toggle_feature(&mut self, feature: Feature) {
        self.controls_open = if self.controls_open == Some(feature) { None } else { Some(feature) };
        if self.controls_open.is_some() {
            self.programmer_open = false;
            self.pages_open = false;
            self.open_effects(false);
        }
    }

    pub(super) fn attributes_list(&mut self, ctx: &egui::Context) {
        if !self.attributes_open {
            self.attributes_rect = Rect::NOTHING;
            return;
        }
        let anchor = self.attributes_button;
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(8));
        let shown = egui::Area::new(egui::Id::unique("attributes-list")).pivot(Align2::RIGHT_TOP).fixed_pos(pos2(anchor.left() - 6.0, anchor.top())).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for feature in Feature::ALL {
                    if self.feature_button(ui, feature, vec2(110.0, 46.0), format!("Attribute {}", feature.name())) {
                        self.controls_left = true;
                        self.toggle_feature(feature);
                    }
                }
            });
        });
        self.attributes_rect = shown.response.rect;
    }

    pub(super) fn controls_drawer(&mut self, ctx: &egui::Context) {
        let Some(feature) = self.controls_open else { return };
        let anchor = self.command_button;
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(12));
        let left = if self.attributes_rect.is_positive() { self.attributes_rect.left() } else { anchor.left() };
        let pivot = pos2(left - 6.0, self.drawer_bottom(anchor));
        let area = match self.controls_anchor {
            Some(button) if self.controls_left => egui::Area::new(egui::Id::unique(("controls-beside", feature.name()))).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(button.left_top() - vec2(16.0, 0.0)).constrain(true),
            Some(button) => egui::Area::new(egui::Id::unique(("controls-below", feature.name()))).order(egui::Order::Foreground).fixed_pos(button.left_bottom() + vec2(0.0, 4.0)).constrain(true),
            None => Self::drawer_area(ctx, &format!("controls-{}", feature.name()), pivot),
        };
        let floating = self.controls_anchor.is_some();
        let shown = area.show(ctx, |ui| {
            super::unclip(ui);
            frame.show(ui, |ui| {
                let elements = self.body_elements(feature);
                ui.set_width(Self::body_width(&elements).max(330.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(feature.name().to_uppercase()).monospace().color(ACCENT));
                    ui.label(RichText::new(format!("{} selected", self.show.selection.len())).color(DIM()));
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::close_x(ui) {
                            self.controls_open = None;
                        }
                        let raw = self.controls_raw;
                        let button = egui::Button::new(RichText::new("RAW").size(15.0).strong().color(if raw { INK } else { TEXT() })).fill(if raw { ACCENT } else { PANEL2() }).min_size(vec2(64.0, 44.0));
                        if ui.add(button).clicked() {
                            self.controls_raw = !raw;
                        }
                    });
                });
                if self.draft().is_none() && self.show.selection.is_empty() {
                    ui.label(RichText::new("No selection: the values stay in the programmer and store as universal").color(DIM()));
                }
                self.feature_body(ui, elements);
            });
        });
        if !floating {
            Self::fit_drawer(ctx, &shown.response, pivot);
        }
    }

    pub(super) fn controls_window(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        let vertical = area.height() >= area.width();
        let count = Feature::ALL.len() as f32;
        let gap = 4.0;
        let size = if vertical {
            vec2(area.width(), ((area.height() - gap * (count - 1.0)) / count).max(24.0))
        } else {
            vec2(((area.width() - gap * (count - 1.0)) / count).max(40.0), area.height())
        };
        let layout = if vertical { Layout::top_down(egui::Align::Min) } else { Layout::left_to_right(egui::Align::Min) };
        ui.with_layout(layout, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for feature in Feature::ALL {
                if self.feature_button(ui, feature, size, format!("Window {}", feature.name())) {
                    self.controls_left = false;
                    self.toggle_feature(feature);
                }
            }
        });
    }

    pub(super) fn colour_picker_window(&mut self, ui: &mut Ui) {
        let room = ui.available_size();
        let side = (room.y - 80.0).min(room.x - 50.0).max(80.0);
        if self.draft().is_none() && self.show.selection.is_empty() {
            ui.label(RichText::new("No selection: the colour stays in the programmer as universal").color(DIM()));
        }
        self.colour_picker_body(ui, side);
    }
}

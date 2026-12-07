use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::show::{Attribute, Kind};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Channel {
    Dimmer,
    Pan,
    Tilt,
    Red,
    Green,
    Blue,
    Shutter,
    Zoom,
    Focus,
    Gobo,
    ColourWheel,
    White,
    GoboRotation,
    Prism,
    PrismRotation,
    Frost,
    Iris,
    Speed,
    Control,
}

impl Channel {
    pub const ALL_CHANNELS: [Channel; 19] = [
        Channel::Dimmer,
        Channel::Pan,
        Channel::Tilt,
        Channel::Red,
        Channel::Green,
        Channel::Blue,
        Channel::Shutter,
        Channel::Zoom,
        Channel::Focus,
        Channel::Gobo,
        Channel::ColourWheel,
        Channel::White,
        Channel::GoboRotation,
        Channel::Prism,
        Channel::PrismRotation,
        Channel::Frost,
        Channel::Iris,
        Channel::Speed,
        Channel::Control,
    ];

    pub const EXTRA: [Channel; 9] = [
        Channel::ColourWheel,
        Channel::White,
        Channel::GoboRotation,
        Channel::Prism,
        Channel::PrismRotation,
        Channel::Frost,
        Channel::Iris,
        Channel::Speed,
        Channel::Control,
    ];

    pub fn rest(self) -> f32 {
        match self {
            Channel::Pan | Channel::Tilt | Channel::Zoom | Channel::Focus => 0.5,
            Channel::Red | Channel::Green | Channel::Blue | Channel::Iris => 1.0,
            _ => 0.0,
        }
    }

    pub const PROGRAMMER: [Channel; 3] = [Channel::Dimmer, Channel::Pan, Channel::Tilt];

    pub fn name(self) -> &'static str {
        match self {
            Channel::Dimmer => "Intensity",
            Channel::Pan => "Pan",
            Channel::Tilt => "Tilt",
            Channel::Red => "Red",
            Channel::Green => "Green",
            Channel::Blue => "Blue",
            Channel::Shutter => "StrobeIntensity",
            Channel::Zoom => "Zoom",
            Channel::Focus => "Focus",
            Channel::Gobo => "Gobo",
            Channel::ColourWheel => "Color Wheel",
            Channel::White => "White",
            Channel::GoboRotation => "Gobo Rotation",
            Channel::Prism => "Prism",
            Channel::PrismRotation => "Prism Rotation",
            Channel::Frost => "Frost",
            Channel::Iris => "Iris",
            Channel::Speed => "PT Speed",
            Channel::Control => "Control",
        }
    }

    pub fn group(self) -> Attribute {
        match self {
            Channel::Dimmer | Channel::Shutter => Attribute::Dimmer,
            Channel::Pan | Channel::Tilt => Attribute::Position,
            Channel::Red | Channel::Green | Channel::Blue => Attribute::Colour,
            Channel::Zoom => Attribute::Beam,
            Channel::Focus => Attribute::Focus,
            Channel::Gobo | Channel::GoboRotation => Attribute::Gobo,
            Channel::ColourWheel | Channel::White => Attribute::Colour,
            Channel::Prism | Channel::PrismRotation | Channel::Frost | Channel::Iris => Attribute::Beam,
            Channel::Speed | Channel::Control => Attribute::Control,
        }
    }

    pub fn applies(self, kind: Kind) -> bool {
        kind.channels().contains(&self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Target {
    Channel(Channel),
    Position,
    ColourMix,
}

impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Target::Channel(channel) => channel.name(),
            Target::Position => "Pan / Tilt",
            Target::ColourMix => "Colour Mix",
        }
    }

    pub fn applies_to(self, fixture: &crate::show::Fixture) -> bool {
        match self {
            Target::Channel(channel) => fixture.has(channel),
            Target::Position => fixture.has(Channel::Pan),
            Target::ColourMix => fixture.has(Channel::Red),
        }
    }

    pub fn group(self) -> Attribute {
        match self {
            Target::Channel(channel) => channel.group(),
            Target::Position => Attribute::Position,
            Target::ColourMix => Attribute::Colour,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stop {
    pub at: f32,
    pub colour: [u8; 3],
    pub soft_left: f32,
    pub soft_right: f32,
}

pub const PALETTES: [(&str, &[[u8; 3]]); 5] = [
    ("Red - Blue", &[[255, 30, 30], [40, 70, 255]]),
    ("Blue - Green", &[[40, 70, 255], [30, 220, 90]]),
    ("Rainbow", &[[255, 0, 0], [255, 128, 0], [255, 230, 0], [60, 220, 0], [0, 220, 200], [0, 90, 255], [120, 40, 255], [255, 0, 200]]),
    ("Warm - Cold", &[[255, 170, 70], [170, 210, 255]]),
    ("Fire", &[[255, 30, 0], [255, 120, 0], [255, 210, 40]]),
];

pub fn palette_stops(colours: &[[u8; 3]], softness: f32) -> Vec<Stop> {
    let count = colours.len().max(1) as f32;
    colours.iter().enumerate().map(|(i, c)| Stop { at: i as f32 / count, colour: *c, soft_left: softness, soft_right: softness }).collect()
}

pub fn ramp_colour(stops: &[Stop], x: f32) -> [u8; 3] {
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else { return [255, 255, 255] };
    let x = x.rem_euclid(1.0);
    let (a, b, span_start, span) = match stops.windows(2).find(|w| x >= w[0].at && x < w[1].at) {
        Some(w) => (w[0], w[1], w[0].at, w[1].at - w[0].at),
        None if x >= last.at => (*last, *first, last.at, first.at + 1.0 - last.at),
        None => (*last, *first, last.at - 1.0, first.at + 1.0 - last.at),
    };
    if span <= 0.0 {
        return a.colour;
    }
    let t = (x - span_start) / span;
    let soft = ((a.soft_right + b.soft_left) / 2.0).clamp(0.0, 1.0);
    let f = if soft <= 0.0 { if t < 0.5 { 0.0 } else { 1.0 } } else { ((t - (0.5 - soft / 2.0)) / soft).clamp(0.0, 1.0) };
    let mix = |p: u8, q: u8| (p as f32 + (q as f32 - p as f32) * f).round() as u8;
    [mix(a.colour[0], b.colour[0]), mix(a.colour[1], b.colour[1]), mix(a.colour[2], b.colour[2])]
}

fn default_ramp() -> Vec<Stop> {
    palette_stops(PALETTES[0].1, 1.0)
}

fn default_palette() -> String {
    PALETTES[0].0.into()
}

fn full() -> Range {
    Range::single(100.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Scope {
    Universal,
    Selective,
}

impl Scope {
    pub const ALL: [Scope; 2] = [Scope::Universal, Scope::Selective];

    pub fn name(self) -> &'static str {
        match self {
            Scope::Universal => "Universal",
            Scope::Selective => "Selective",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CustomForm {
    pub id: u32,
    pub name: String,
    pub points: Vec<Point>,
    #[serde(default)]
    pub path: bool,
}

impl CustomForm {
    pub fn new(id: u32, path: bool) -> Self {
        let points = if path {
            vec![Point { x: -60.0, y: 60.0 }, Point { x: 60.0, y: 60.0 }, Point { x: 0.0, y: -60.0 }]
        } else {
            vec![Point { x: 0.0, y: -100.0 }, Point { x: 90.0, y: 100.0 }, Point { x: 180.0, y: -100.0 }]
        };
        Self { id, name: format!("Custom {id}"), points, path }
    }

    pub fn add_point(&mut self, point: Point) -> usize {
        let index = if self.path {
            nearest_segment(&self.points, point)
        } else {
            self.points.iter().position(|p| p.x > point.x).unwrap_or(self.points.len())
        };
        self.points.insert(index, point);
        index
    }

    pub fn move_point(&mut self, index: usize, point: Point) -> usize {
        if self.path {
            self.points[index] = point;
            return index;
        }
        self.points.remove(index);
        self.add_point(point)
    }
}

fn nearest_segment(points: &[Point], point: Point) -> usize {
    if points.len() < 2 {
        return points.len();
    }
    let distance = |a: Point, b: Point| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx * dx + dy * dy;
        let t = if length == 0.0 { 0.0 } else { (((point.x - a.x) * dx + (point.y - a.y) * dy) / length).clamp(0.0, 1.0) };
        let (x, y) = (a.x + dx * t - point.x, a.y + dy * t - point.y);
        x * x + y * y
    };
    (0..points.len()).min_by(|&i, &j| distance(points[i], points[(i + 1) % points.len()]).total_cmp(&distance(points[j], points[(j + 1) % points.len()]))).unwrap() + 1
}

fn custom_wave(points: &[Point], x: f32) -> f32 {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return 0.0 };
    let (a, b) = match points.windows(2).find(|w| x >= w[0].x && x <= w[1].x) {
        Some(w) => (w[0], w[1]),
        None if x < first.x => (Point { x: last.x - 360.0, y: last.y }, first),
        None => (last, Point { x: first.x + 360.0, y: first.y }),
    };
    if b.x - a.x <= f32::EPSILON { b.y } else { a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x) }
}

fn custom_path(points: &[Point], t: f32) -> (f32, f32) {
    match points {
        [] => (0.0, 0.0),
        [only] => (only.x, only.y),
        _ => {
            let segment = |i: usize| (points[i], points[(i + 1) % points.len()]);
            let lengths: Vec<f32> = (0..points.len()).map(|i| {
                let (a, b) = segment(i);
                ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
            }).collect();
            let total: f32 = lengths.iter().sum();
            if total <= 0.0 {
                return (points[0].x, points[0].y);
            }
            let mut left = t.rem_euclid(1.0) * total;
            for (i, length) in lengths.iter().enumerate() {
                if left <= *length || i == lengths.len() - 1 {
                    let (a, b) = segment(i);
                    let f = if *length > 0.0 { (left / length).min(1.0) } else { 0.0 };
                    return (a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
                }
                left -= length;
            }
            (points[0].x, points[0].y)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Form {
    Sine,
    SawUp,
    SawDown,
    Triangle,
    Square,
    Pwm,
    Custom(u32),
}

fn form_name(id: u32, forms: &[CustomForm]) -> String {
    forms.iter().find(|f| f.id == id).map_or_else(|| "Missing form".into(), |f| f.name.clone())
}

impl Form {
    pub const BUILT_IN: [Form; 6] = [Form::Sine, Form::SawUp, Form::SawDown, Form::Triangle, Form::Square, Form::Pwm];

    pub fn name(self, forms: &[CustomForm]) -> String {
        match self {
            Form::Sine => "Sine".into(),
            Form::SawUp => "Saw up".into(),
            Form::SawDown => "Saw down".into(),
            Form::Triangle => "Triangle".into(),
            Form::Square => "Square".into(),
            Form::Pwm => "PWM".into(),
            Form::Custom(id) => form_name(id, forms),
        }
    }

    pub fn sample(self, t: f32, duty: f32, forms: &[CustomForm]) -> f32 {
        match self {
            Form::Sine => (t * TAU).sin() * 100.0,
            Form::SawUp => -100.0 + 200.0 * t,
            Form::SawDown => 100.0 - 200.0 * t,
            Form::Triangle => {
                if t < 0.5 {
                    -100.0 + 400.0 * t
                } else {
                    300.0 - 400.0 * t
                }
            }
            Form::Square => {
                if t < 0.5 {
                    100.0
                } else {
                    -100.0
                }
            }
            Form::Pwm => {
                if t * 100.0 < duty {
                    100.0
                } else {
                    -100.0
                }
            }
            Form::Custom(id) => match forms.iter().find(|f| f.id == id && !f.path) {
                Some(form) => custom_wave(&form.points, t * 360.0),
                None => Form::Sine.sample(t, duty, forms),
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Path {
    Circle,
    Eight,
    Square,
    Custom(u32),
}

impl Path {
    pub const BUILT_IN: [Path; 3] = [Path::Circle, Path::Eight, Path::Square];

    pub fn name(self, forms: &[CustomForm]) -> String {
        match self {
            Path::Circle => "Circle".into(),
            Path::Eight => "Figure 8".into(),
            Path::Square => "Square".into(),
            Path::Custom(id) => form_name(id, forms),
        }
    }

    pub fn sample(self, t: f32, forms: &[CustomForm]) -> (f32, f32) {
        let t = t.rem_euclid(1.0);
        match self {
            Path::Circle => ((t * TAU).sin() * 100.0, (t * TAU).cos() * 100.0),
            Path::Eight => ((t * TAU).sin() * 100.0, (t * 2.0 * TAU).sin() * 50.0),
            Path::Square => {
                let corners = [(-100.0, 100.0), (100.0, 100.0), (100.0, -100.0), (-100.0, -100.0)];
                let side = (t * 4.0).floor() as usize % 4;
                let f = t * 4.0 - (t * 4.0).floor();
                let (a, b) = (corners[side], corners[(side + 1) % 4]);
                (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
            }
            Path::Custom(id) => match forms.iter().find(|f| f.id == id && f.path) {
                Some(form) => custom_path(&form.points, t),
                None => Path::Circle.sample(t, forms),
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Phasing {
    LowToHigh,
    HighToLow,
    CenterOut,
    OutsideIn,
}

impl Phasing {
    pub const ALL: [Phasing; 4] = [Phasing::HighToLow, Phasing::LowToHigh, Phasing::CenterOut, Phasing::OutsideIn];

    pub fn name(self) -> &'static str {
        match self {
            Phasing::LowToHigh => "Low to high",
            Phasing::HighToLow => "High to low",
            Phasing::CenterOut => "Center out",
            Phasing::OutsideIn => "Outside in",
        }
    }

    pub fn fraction(self, index: usize, count: usize, closed: bool) -> f32 {
        if count < 2 {
            return 0.0;
        }
        let step = |level: usize, levels: usize| {
            let divisor = if closed { levels.saturating_sub(1).max(1) } else { levels };
            level as f32 / divisor as f32
        };
        match self {
            Phasing::LowToHigh => step(index, count),
            Phasing::HighToLow => step(count - 1 - index, count),
            Phasing::CenterOut | Phasing::OutsideIn => {
                let levels = count.div_ceil(2);
                let level = (2 * index).abs_diff(count - 1) / 2;
                step(if self == Phasing::CenterOut { level } else { levels - 1 - level }, levels)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Range {
    pub from: f32,
    pub to: f32,
}

impl Range {
    pub const fn single(value: f32) -> Self {
        Self { from: value, to: value }
    }

    pub const fn span(from: f32, to: f32) -> Self {
        Self { from, to }
    }

    pub fn is_single(self) -> bool {
        self.from == self.to
    }

    pub fn at(self, fraction: f32) -> f32 {
        self.from + (self.to - self.from) * fraction
    }

    pub fn shift(self, delta: f32, min: f32, max: f32) -> Range {
        let delta = delta.clamp(min - self.from.min(self.to), max - self.from.max(self.to));
        Range { from: self.from + delta, to: self.to + delta }
    }

    pub fn parse(text: &str) -> Option<Range> {
        let lower = text.to_ascii_lowercase();
        let mut parts = lower.split("thru").map(str::trim);
        let from: f32 = parts.next()?.parse().ok()?;
        let to: f32 = match parts.next() {
            Some(part) => part.parse().ok()?,
            None => from,
        };
        parts.next().is_none().then_some(Range { from, to })
    }

    pub fn label(self, unit: &str) -> String {
        let number = |v: f32| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") };
        if self.is_single() { format!("{}{unit}", number(self.from)) } else { format!("{} Thru {}{unit}", number(self.from), number(self.to)) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Params {
    pub speed: f32,
    pub phase: f32,
    pub width: f32,
    pub size: f32,
    pub high: f32,
    pub low: f32,
    pub attack: f32,
    pub release: f32,
    pub duty: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub target: Target,
    pub form: Form,
    pub path: Path,
    pub center: Point,
    #[serde(default)]
    pub rotation: f32,
    pub phasing: Phasing,
    pub speed: Range,
    pub phase: Range,
    pub width: Range,
    pub size: Range,
    pub high: Range,
    pub low: Range,
    pub attack: Range,
    pub release: Range,
    pub duty: Range,
    #[serde(default = "default_ramp")]
    pub ramp: Vec<Stop>,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default = "full")]
    pub softness: Range,
    #[serde(default)]
    pub custom_softness: bool,
    #[serde(default = "one_count")]
    pub groups: u16,
    #[serde(default = "one_count")]
    pub blocks: u16,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixtures: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative: Option<bool>,
}

fn one_count() -> u16 {
    1
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Forward,
    Backward,
    Bounce,
}

impl Direction {
    pub const ALL: [Direction; 3] = [Direction::Forward, Direction::Backward, Direction::Bounce];

    pub fn name(self) -> &'static str {
        match self {
            Direction::Forward => "Forward",
            Direction::Backward => "Backward",
            Direction::Bounce => "Bounce",
        }
    }
}

impl Layer {
    pub fn set_palette(&mut self, index: usize) {
        let (name, colours) = PALETTES[index % PALETTES.len()];
        self.palette = name.into();
        self.ramp = palette_stops(colours, self.softness.from / 100.0);
        self.custom_softness = false;
    }

    pub fn set_softness(&mut self, softness: Range) {
        self.softness = softness;
        self.custom_softness = false;
        for stop in &mut self.ramp {
            stop.soft_left = softness.from / 100.0;
            stop.soft_right = softness.from / 100.0;
        }
    }

    pub fn colour_at(&self, params: &Params, degrees: f32) -> [u8; 3] {
        let x = degrees.rem_euclid(360.0);
        let span = 3.6 * params.width;
        let t = if span <= 0.0 { 0.999 } else { (x / span).min(0.999) };
        ramp_colour(&self.ramp, t)
    }

    pub fn new(target: Target) -> Self {
        Self {
            target,
            form: Form::Sine,
            path: Path::Circle,
            center: Point { x: 0.0, y: 0.0 },
            rotation: 0.0,
            phasing: Phasing::LowToHigh,
            speed: Range::single(if target == Target::Position { 3.0 } else { 60.0 }),
            phase: Range::span(0.0, 360.0),
            width: Range::single(100.0),
            size: Range::single(50.0),
            high: Range::single(100.0),
            low: Range::single(-100.0),
            attack: Range::single(0.0),
            release: Range::single(0.0),
            duty: Range::single(25.0),
            ramp: default_ramp(),
            palette: default_palette(),
            softness: full(),
            custom_softness: false,
            groups: 1,
            blocks: 1,
            direction: Direction::Forward,
            scope: None,
            fixtures: Vec::new(),
            relative: None,
        }
    }

    pub fn params(&self, index: usize, count: usize) -> Params {
        let blocks = self.blocks.max(1) as usize;
        let (index, count) = (index / blocks, count.div_ceil(blocks).max(1));
        let size = count.div_ceil(self.groups.max(1) as usize).max(1);
        let (index, count) = (index % size, size);
        let linear = if count < 2 { 0.0 } else { index as f32 / (count - 1) as f32 };
        let turns = (self.phase.to - self.phase.from) / 360.0;
        let full_circle = turns != 0.0 && turns.fract() == 0.0;
        Params {
            speed: self.speed.at(linear),
            phase: self.phase.at(self.phasing.fraction(index, count, !full_circle)),
            width: self.width.at(linear),
            size: self.size.at(linear),
            high: self.high.at(linear),
            low: self.low.at(linear),
            attack: self.attack.at(linear),
            release: self.release.at(linear),
            duty: self.duty.at(linear),
        }
    }

    pub fn value(&self, params: &Params, degrees: f32, forms: &[CustomForm]) -> f32 {
        let x = degrees.rem_euclid(360.0);
        let span = 3.6 * params.width;
        let t = if span <= 0.0 { 1.0 } else { (x / span).min(1.0) };
        scale(params, self.form.sample(t, params.duty, forms))
    }

    pub fn point(&self, params: &Params, degrees: f32, forms: &[CustomForm]) -> (f32, f32) {
        let (x, y) = self.path.sample(degrees.rem_euclid(360.0) / 360.0, forms);
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let (x, y) = (x * cos - y * sin, x * sin + y * cos);
        (x * params.size / 100.0 + self.center.x, y * params.size / 100.0 + self.center.y)
    }
}

type Offsets = std::collections::BTreeMap<(usize, usize), (f32, f64, f32, f64)>;

#[derive(Clone, Debug, Default)]
pub struct Pace(std::cell::RefCell<(f64, Offsets)>);

impl PartialEq for Pace {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Run {
    pub fixtures: Vec<u32>,
    pub started: f64,
    pub released: Option<f64>,
    /// The LJTrick active when it started: how its phase spreads over the fixtures.
    pub trick: Trick,
}

/// An LJTrick: how a selection is thinned out (Interleave) and how effects spread over it (Blocks, Groups, Wings).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Trick {
    /// Keep one fixture of every so many (0 or 1: all).
    pub interleave: u16,
    /// Which one of each Interleave is kept, from 1.
    pub offset: u16,
    /// So many fixtures in a row take the same phase.
    pub blocks: u16,
    /// The phase repeats every so many fixtures.
    pub groups: u16,
    /// The fixtures split in so many wings, every other one mirrored.
    pub wings: u16,
}

impl Trick {
    /// Where a fixture sits in the spread, and of how many, after Blocks, Groups and Wings.
    pub fn map(self, index: usize, count: usize) -> (usize, usize) {
        let (mut i, mut n) = (index, count.max(1));
        if self.blocks > 1 {
            let b = self.blocks as usize;
            i /= b;
            n = n.div_ceil(b);
        }
        if self.groups > 1 {
            let g = self.groups as usize;
            i %= g;
            n = n.min(g);
        }
        if self.wings > 1 {
            let per = n.div_ceil(self.wings as usize).max(1);
            let (wing, at) = (i / per, i % per);
            i = if wing % 2 == 1 { per - 1 - at.min(per - 1) } else { at };
            n = per;
        }
        (i, n)
    }

    /// Whether the fixture at this place of the selection stays after Interleave.
    pub fn keeps(self, position: usize) -> bool {
        let k = self.interleave as usize;
        k < 2 || position % k == (self.offset.max(1) as usize - 1) % k
    }
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Effect {
    pub id: u32,
    pub name: String,
    pub scope: Scope,
    pub fixtures: Vec<u32>,
    pub layers: Vec<Layer>,
    #[serde(skip)]
    pub run: Option<Run>,
    #[serde(skip, default = "one")]
    pub master: f32,
    #[serde(skip, default = "one")]
    pub rate: f32,
    #[serde(skip)]
    pub pace: Pace,
    #[serde(default)]
    pub relative: bool,
    /// The master speed (1 is the first) that sets its BPM; None runs at its own speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mspeed: Option<u8>,
    /// The BPM of that master right now, set by the show every frame.
    #[serde(skip)]
    pub master_bpm: Option<f32>,
}

fn fade(elapsed: f64, ms: f32) -> f32 {
    if ms <= 0.0 { 1.0 } else { (elapsed * 1000.0 / ms as f64).clamp(0.0, 1.0) as f32 }
}

impl Effect {
    pub fn new(id: u32, target: Target, fixtures: Vec<u32>) -> Self {
        Self { id, name: format!("Effect {id}"), scope: Scope::Universal, fixtures, layers: vec![Layer::new(target)], run: None, master: 1.0, rate: 1.0, pace: Pace::default(), relative: target == Target::Position, mspeed: None, master_bpm: None }
    }

    pub fn scope_of(&self, layer: &Layer) -> Scope {
        layer.scope.unwrap_or(self.scope)
    }

    pub fn relative_of(&self, layer: &Layer) -> bool {
        layer.relative.unwrap_or(self.relative)
    }

    pub fn fixtures_of<'a>(&'a self, layer: &'a Layer) -> &'a [u32] {
        if layer.scope.is_some() { &layer.fixtures } else { &self.fixtures }
    }

    pub fn set_layer_mode(&mut self, index: usize, scope: Option<Scope>, relative: Option<bool>, fixtures: Option<Vec<u32>>) {
        let resolved: Vec<(Scope, bool, Vec<u32>)> = self.layers.iter().map(|l| (self.scope_of(l), self.relative_of(l), self.fixtures_of(l).to_vec())).collect();
        for (layer, (s, r, f)) in self.layers.iter_mut().zip(resolved) {
            layer.scope = Some(s);
            layer.relative = Some(r);
            layer.fixtures = f;
        }
        if let Some(layer) = self.layers.get_mut(index) {
            if let Some(scope) = scope {
                layer.scope = Some(scope);
            }
            if let Some(relative) = relative {
                layer.relative = Some(relative);
            }
            if let Some(fixtures) = fixtures {
                layer.fixtures = fixtures;
            }
        }
        let selective = self.layers.iter().all(|l| l.scope == Some(Scope::Selective));
        self.scope = if selective { Scope::Selective } else { Scope::Universal };
        self.relative = self.layers.iter().all(|l| l.relative == Some(true));
        let mut union: Vec<u32> = Vec::new();
        for id in self.layers.iter().filter(|l| l.scope == Some(Scope::Selective)).flat_map(|l| l.fixtures.iter()) {
            if !union.contains(id) {
                union.push(*id);
            }
        }
        self.fixtures = union;
    }

    pub fn applies_to(&self, fixture: &crate::show::Fixture) -> bool {
        self.layers.iter().any(|l| l.target.applies_to(fixture))
    }

    pub fn level(&self, layer: &Layer, index: usize, count: usize, now: f64) -> f32 {
        let Some(run) = &self.run else { return 0.0 };
        let params = layer.params(index, count);
        let attack = fade(now - run.started, params.attack);
        let release = run.released.map_or(1.0, |at| 1.0 - fade(now - at, params.release));
        attack * release * self.master
    }

    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.released.is_none())
    }

    pub fn degrees(&self, layer: &Layer, params: &Params, index: usize, now: f64) -> f32 {
        let slot = self.layers.iter().position(|l| std::ptr::eq(l, layer)).or_else(|| self.layers.iter().position(|l| l.target == layer.target)).unwrap_or(0);
        let origin = self.run.as_ref().map_or(0.0, |r| r.started);
        let elapsed = now - origin;
        let pace = self.master_bpm.unwrap_or(params.speed) * self.rate;
        let mut state = self.pace.0.borrow_mut();
        if state.0 != origin {
            *state = (origin, Default::default());
        }
        let entry = state.1.entry((slot, index)).or_insert((pace, 0.0, params.phase, now));
        if entry.0 != pace {
            entry.1 += elapsed * (entry.0 - pace) as f64 / 60.0;
            entry.0 = pace;
        }
        let gap = (params.phase - entry.2 + 540.0).rem_euclid(360.0) - 180.0;
        let reach = (pace.abs().max(1.0) * 6.0 * (now - entry.3).max(0.0) as f32).max(0.0);
        entry.2 = if gap.abs() <= reach { params.phase } else { entry.2 + reach * gap.signum() };
        entry.3 = now;
        let cycle = (elapsed * pace as f64 / 60.0 + entry.1).rem_euclid(1.0) as f32;
        let cycle = match layer.direction {
            Direction::Forward => cycle,
            Direction::Backward => 1.0 - cycle,
            Direction::Bounce => 1.0 - (2.0 * cycle - 1.0).abs(),
        };
        (cycle * 360.0 - entry.2).rem_euclid(360.0)
    }

    pub fn finished(&self, now: f64) -> bool {
        let longest = self.layers.iter().map(|l| l.release.from.max(l.release.to)).fold(0.0, f32::max);
        self.run.as_ref().and_then(|r| r.released).is_some_and(|at| (now - at) * 1000.0 >= longest as f64)
    }
}

pub fn scale(params: &Params, y: f32) -> f32 {
    params.low + (y + 100.0) / 200.0 * (params.high - params.low)
}

pub fn unscale(params: &Params, value: f32) -> f32 {
    if (params.high - params.low).abs() < f32::EPSILON {
        return 0.0;
    }
    ((value - params.low) / (params.high - params.low) * 200.0 - 100.0).clamp(-100.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    fn value(layer: &Layer, degrees: f32, forms: &[CustomForm]) -> f32 {
        layer.value(&layer.params(0, 1), degrees, forms)
    }

    #[test]
    fn forms() {
        let mut layer = Layer::new(Target::Channel(Channel::Dimmer));
        assert!(close(value(&layer, 90.0, &[]), 100.0));
        assert!(close(value(&layer, 270.0, &[]), -100.0));
        layer.form = Form::SawUp;
        assert!(close(value(&layer, 180.0, &[]), 0.0));
        layer.form = Form::Triangle;
        assert!(close(value(&layer, 180.0, &[]), 100.0));
        layer.form = Form::Pwm;
        assert!(close(value(&layer, 80.0, &[]), 100.0));
        assert!(close(value(&layer, 100.0, &[]), -100.0));
        let forms = [CustomForm::new(3, false)];
        layer.form = Form::Custom(3);
        assert!(close(value(&layer, 45.0, &forms), 0.0));
        assert!(close(value(&layer, 270.0, &forms), -100.0));
        layer.form = Form::Custom(9);
        assert!(close(value(&layer, 90.0, &forms), 100.0), "a deleted form falls back to sine");
    }

    #[test]
    fn narrow_width_holds_the_last_value_of_the_form() {
        let mut layer = Layer::new(Target::Channel(Channel::Dimmer));
        layer.width = Range::single(50.0);
        assert!(close(value(&layer, 45.0, &[]), 100.0));
        assert!(close(value(&layer, 200.0, &[]), 0.0), "sine ends at 0");
        layer.form = Form::SawUp;
        assert!(close(value(&layer, 300.0, &[]), 100.0), "saw up ends at 100");
        layer.high = Range::single(50.0);
        layer.low = Range::single(0.0);
        assert!(close(value(&layer, 300.0, &[]), 50.0));
        assert!(close(unscale(&layer.params(0, 1), 25.0), 0.0));
    }

    #[test]
    fn custom_points_wrap_around() {
        let mut form = CustomForm::new(1, false);
        form.points = vec![Point { x: 90.0, y: 100.0 }, Point { x: 270.0, y: -100.0 }];
        assert!(close(custom_wave(&form.points, 0.0), 0.0));
        assert!(close(custom_wave(&form.points, 180.0), 0.0));
        assert_eq!(form.add_point(Point { x: 180.0, y: 50.0 }), 1);
        assert!(close(custom_wave(&form.points, 180.0), 50.0));
        assert_eq!(form.move_point(1, Point { x: 300.0, y: 0.0 }), 2);
        assert!(close(custom_wave(&[], 10.0), 0.0));
    }

    #[test]
    fn colour_ramps() {
        let ramp = palette_stops(&[[255, 0, 0], [0, 0, 255]], 1.0);
        assert_eq!(ramp_colour(&ramp, 0.0), [255, 0, 0]);
        assert_eq!(ramp_colour(&ramp, 0.25), [128, 0, 128]);
        assert_eq!(ramp_colour(&ramp, 0.5), [0, 0, 255]);
        assert_eq!(ramp_colour(&ramp, 0.75), [128, 0, 128], "the ramp wraps back to the first colour");
        let hard = palette_stops(&[[255, 0, 0], [0, 0, 255]], 0.0);
        assert_eq!(ramp_colour(&hard, 0.2), [255, 0, 0]);
        assert_eq!(ramp_colour(&hard, 0.3), [0, 0, 255], "no softness switches at the middle");
        let mut layer = Layer::new(Target::ColourMix);
        layer.set_palette(2);
        assert_eq!(layer.ramp.len(), 8);
        layer.ramp[0].soft_right = 0.2;
        layer.custom_softness = true;
        layer.set_softness(Range::single(40.0));
        assert!(!layer.custom_softness && layer.ramp.iter().all(|s| s.soft_left == 0.4));
    }

    #[test]
    fn position_paths() {
        let forms = [CustomForm { id: 2, name: "Line".into(), points: vec![Point { x: -100.0, y: 0.0 }, Point { x: 100.0, y: 0.0 }], path: true }];
        let at = |path: Path, t: f32| path.sample(t, &forms);
        assert_eq!(at(Path::Circle, 0.0), (0.0, 100.0));
        assert!(close(at(Path::Circle, 0.25).0, 100.0));
        assert!(close(at(Path::Eight, 0.25).1, 0.0));
        assert_eq!(at(Path::Square, 0.0), (-100.0, 100.0));
        assert_eq!(at(Path::Square, 0.25), (100.0, 100.0));
        assert_eq!(at(Path::Custom(2), 0.25), (0.0, 0.0));
        assert_eq!(at(Path::Custom(2), 0.5), (100.0, 0.0));

        let mut layer = Layer::new(Target::Position);
        layer.center = Point { x: 10.0, y: -10.0 };
        let (x, y) = layer.point(&layer.params(0, 1), 0.0, &[]);
        assert!(close(x, 10.0) && close(y, 40.0), "size 50 around the center");
        layer.rotation = 90.0;
        let (x, y) = layer.point(&layer.params(0, 1), 0.0, &[]);
        assert!(close(x, -40.0) && close(y, -10.0), "rotated a quarter turn: {x} {y}");

        let mut path = CustomForm::new(5, true);
        assert_eq!(path.add_point(Point { x: 0.0, y: 70.0 }), 1, "a new point goes into the closest segment");
        assert_eq!(path.move_point(1, Point { x: 0.0, y: 80.0 }), 1);
    }

    #[test]
    fn phase_thru_spreads_over_the_fixtures() {
        let mut layer = Layer::new(Target::Channel(Channel::Dimmer));
        let phases = |layer: &Layer, count: usize| (0..count).map(|i| layer.params(i, count).phase).collect::<Vec<_>>();
        assert_eq!(phases(&layer, 4), vec![0.0, 90.0, 180.0, 270.0]);
        layer.phasing = Phasing::HighToLow;
        assert_eq!(phases(&layer, 4), vec![270.0, 180.0, 90.0, 0.0]);
        layer.phasing = Phasing::CenterOut;
        assert_eq!(phases(&layer, 4), vec![180.0, 0.0, 0.0, 180.0]);
        layer.phasing = Phasing::OutsideIn;
        assert_eq!(phases(&layer, 5), vec![0.0, 120.0, 240.0, 120.0, 0.0]);
        layer.phasing = Phasing::LowToHigh;
        layer.phase = Range::span(0.0, 90.0);
        assert_eq!(phases(&layer, 4), vec![0.0, 30.0, 60.0, 90.0]);
        layer.speed = Range::span(60.0, 120.0);
        assert_eq!(layer.params(2, 3).speed, 120.0);
    }

    #[test]
    fn ranges_parse_print_and_shift() {
        assert_eq!(Range::parse("0 Thru 360"), Some(Range::span(0.0, 360.0)));
        assert_eq!(Range::parse("-50"), Some(Range::single(-50.0)));
        assert_eq!(Range::parse("1 thru"), None);
        assert_eq!(Range::span(0.0, 360.0).label("°"), "0 Thru 360°");
        assert_eq!(Range::span(10.0, 30.0).shift(80.0, 0.0, 100.0), Range::span(80.0, 100.0));
        assert_eq!(Range::single(5.0).shift(-20.0, 0.0, 100.0), Range::single(0.0));
    }

    #[test]
    fn attack_release_master_and_rate() {
        let mut effect = Effect::new(1, Target::Channel(Channel::Dimmer), vec![]);
        effect.layers[0].attack = Range::single(1000.0);
        effect.layers[0].release = Range::single(500.0);
        let layer = effect.layers[0].clone();
        assert_eq!(effect.level(&layer, 0, 1, 0.0), 0.0);
        effect.run = Some(Run { fixtures: vec![1], started: 10.0, released: None, trick: Trick::default() });
        assert!(close(effect.level(&layer, 0, 1, 10.5), 0.5));
        effect.master = 0.5;
        assert!(close(effect.level(&layer, 0, 1, 12.0), 0.5));
        effect.run.as_mut().unwrap().released = Some(20.0);
        assert!(!effect.finished(20.25));
        assert!(effect.finished(20.5));
        let params = layer.params(0, 1);
        effect.run.as_mut().unwrap().released = None;
        assert!(close(effect.degrees(&layer, &params, 0, 10.25), 90.0));
        effect.rate = 2.0;
        assert!(close(effect.degrees(&layer, &params, 0, 10.25), 90.0), "changing the speed does not jump");
        assert!(close(effect.degrees(&layer, &params, 0, 10.375), 180.0), "it only runs faster");
    }
}

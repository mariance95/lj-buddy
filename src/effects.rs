use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::show::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Channel {
    Dimmer,
    Pan,
    Tilt,
}

impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Dimmer, Channel::Pan, Channel::Tilt];

    pub fn name(self) -> &'static str {
        match self {
            Channel::Dimmer => "Dimmer",
            Channel::Pan => "Pan",
            Channel::Tilt => "Tilt",
        }
    }

    pub fn applies(self, kind: Kind) -> bool {
        self == Channel::Dimmer || kind == Kind::Spot
    }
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
            Form::Custom(id) => forms.iter().find(|f| f.id == id).map_or_else(|| "Missing form".into(), |f| f.name.clone()),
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
            Form::Custom(id) => match forms.iter().find(|f| f.id == id) {
                Some(form) => custom(&form.points, t * 360.0),
                None => Form::Sine.sample(t, duty, forms),
            },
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
}

impl CustomForm {
    pub fn new(id: u32) -> Self {
        let points = vec![Point { x: 0.0, y: -100.0 }, Point { x: 90.0, y: 100.0 }, Point { x: 180.0, y: -100.0 }];
        Self { id, name: format!("Custom {id}"), points }
    }

    pub fn add_point(&mut self, point: Point) -> usize {
        let index = self.points.iter().position(|p| p.x > point.x).unwrap_or(self.points.len());
        self.points.insert(index, point);
        index
    }

    pub fn move_point(&mut self, index: usize, point: Point) -> usize {
        self.points.remove(index);
        self.add_point(point)
    }
}

fn custom(points: &[Point], x: f32) -> f32 {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return 0.0 };
    let (a, b) = match points.windows(2).find(|w| x >= w[0].x && x <= w[1].x) {
        Some(w) => (w[0], w[1]),
        None if x < first.x => (Point { x: last.x - 360.0, y: last.y }, first),
        None => (last, Point { x: first.x + 360.0, y: first.y }),
    };
    if b.x - a.x <= f32::EPSILON { b.y } else { a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x) }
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
    pub high: f32,
    pub low: f32,
    pub attack: f32,
    pub release: f32,
    pub duty: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Run {
    pub fixtures: Vec<u32>,
    pub started: f64,
    pub released: Option<f64>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Effect {
    pub id: u32,
    pub name: String,
    pub channel: Channel,
    pub scope: Scope,
    pub fixtures: Vec<u32>,
    pub form: Form,
    pub phasing: Phasing,
    pub speed: Range,
    pub phase: Range,
    pub width: Range,
    pub high: Range,
    pub low: Range,
    pub attack: Range,
    pub release: Range,
    pub duty: Range,
    #[serde(skip)]
    pub run: Option<Run>,
}

fn fade(elapsed: f64, ms: f32) -> f32 {
    if ms <= 0.0 { 1.0 } else { (elapsed * 1000.0 / ms as f64).clamp(0.0, 1.0) as f32 }
}

impl Effect {
    pub fn new(id: u32, channel: Channel, fixtures: Vec<u32>) -> Self {
        Self {
            id,
            name: format!("Effect {id}"),
            channel,
            scope: Scope::Universal,
            fixtures,
            form: Form::Sine,
            phasing: Phasing::LowToHigh,
            speed: Range::single(60.0),
            phase: Range::span(0.0, 360.0),
            width: Range::single(100.0),
            high: Range::single(100.0),
            low: Range::single(-100.0),
            attack: Range::single(0.0),
            release: Range::single(0.0),
            duty: Range::single(25.0),
            run: None,
        }
    }

    pub fn params(&self, index: usize, count: usize) -> Params {
        let linear = if count < 2 { 0.0 } else { index as f32 / (count - 1) as f32 };
        let turns = (self.phase.to - self.phase.from) / 360.0;
        let full_circle = turns != 0.0 && turns.fract() == 0.0;
        let phase = self.phase.at(self.phasing.fraction(index, count, !full_circle));
        Params {
            speed: self.speed.at(linear),
            phase,
            width: self.width.at(linear),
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
        let y = if span <= 0.0 || x >= span { -100.0 } else { self.form.sample(x / span, params.duty, forms) };
        scale(params, y)
    }

    pub fn position(&self, params: &Params, elapsed: f64) -> f32 {
        let turn = (elapsed * params.speed as f64 / 60.0).rem_euclid(1.0) as f32 * 360.0;
        (turn - params.phase).rem_euclid(360.0)
    }

    pub fn sample(&self, index: usize, count: usize, elapsed: f64, forms: &[CustomForm]) -> (f32, f32) {
        let params = self.params(index, count);
        let x = self.position(&params, elapsed);
        (x, self.value(&params, x, forms))
    }

    pub fn level(&self, index: usize, count: usize, now: f64) -> f32 {
        let Some(run) = &self.run else { return 0.0 };
        let params = self.params(index, count);
        let attack = fade(now - run.started, params.attack);
        let release = run.released.map_or(1.0, |at| 1.0 - fade(now - at, params.release));
        attack * release
    }

    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.released.is_none())
    }

    pub fn finished(&self, now: f64) -> bool {
        let longest = self.release.from.max(self.release.to);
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

    fn value(effect: &Effect, degrees: f32, forms: &[CustomForm]) -> f32 {
        effect.value(&effect.params(0, 1), degrees, forms)
    }

    #[test]
    fn forms() {
        let mut effect = Effect::new(1, Channel::Dimmer, vec![]);
        assert!(close(value(&effect, 90.0, &[]), 100.0));
        assert!(close(value(&effect, 270.0, &[]), -100.0));
        effect.form = Form::SawUp;
        assert!(close(value(&effect, 180.0, &[]), 0.0));
        effect.form = Form::Triangle;
        assert!(close(value(&effect, 180.0, &[]), 100.0));
        effect.form = Form::Pwm;
        assert!(close(value(&effect, 80.0, &[]), 100.0));
        assert!(close(value(&effect, 100.0, &[]), -100.0));
        let forms = [CustomForm::new(3)];
        effect.form = Form::Custom(3);
        assert!(close(value(&effect, 45.0, &forms), 0.0));
        assert!(close(value(&effect, 270.0, &forms), -100.0));
        effect.form = Form::Custom(9);
        assert!(close(value(&effect, 90.0, &forms), 100.0), "a deleted form falls back to sine");
    }

    #[test]
    fn width_high_and_low() {
        let mut effect = Effect::new(1, Channel::Dimmer, vec![]);
        effect.width = Range::single(50.0);
        assert!(close(value(&effect, 45.0, &[]), 100.0));
        assert!(close(value(&effect, 200.0, &[]), -100.0));
        effect.high = Range::single(50.0);
        effect.low = Range::single(0.0);
        assert!(close(value(&effect, 45.0, &[]), 50.0));
        assert!(close(value(&effect, 300.0, &[]), 0.0));
        assert!(close(unscale(&effect.params(0, 1), 25.0), 0.0));
    }

    #[test]
    fn custom_points_wrap_around() {
        let mut form = CustomForm::new(1);
        form.points = vec![Point { x: 90.0, y: 100.0 }, Point { x: 270.0, y: -100.0 }];
        assert!(close(custom(&form.points, 0.0), 0.0));
        assert!(close(custom(&form.points, 180.0), 0.0));
        assert_eq!(form.add_point(Point { x: 180.0, y: 50.0 }), 1);
        assert!(close(custom(&form.points, 180.0), 50.0));
        assert_eq!(form.move_point(1, Point { x: 300.0, y: 0.0 }), 2);
        assert!(close(custom(&[], 10.0), 0.0));
    }

    #[test]
    fn phase_thru_spreads_over_the_fixtures() {
        let mut effect = Effect::new(1, Channel::Dimmer, vec![]);
        let phases = |effect: &Effect, count: usize| (0..count).map(|i| effect.params(i, count).phase).collect::<Vec<_>>();
        assert_eq!(phases(&effect, 4), vec![0.0, 90.0, 180.0, 270.0]);
        effect.phasing = Phasing::HighToLow;
        assert_eq!(phases(&effect, 4), vec![270.0, 180.0, 90.0, 0.0]);
        effect.phasing = Phasing::CenterOut;
        assert_eq!(phases(&effect, 4), vec![180.0, 0.0, 0.0, 180.0]);
        effect.phasing = Phasing::OutsideIn;
        assert_eq!(phases(&effect, 5), vec![0.0, 120.0, 240.0, 120.0, 0.0]);
        effect.phasing = Phasing::LowToHigh;
        effect.phase = Range::span(0.0, 90.0);
        assert_eq!(phases(&effect, 4), vec![0.0, 30.0, 60.0, 90.0]);
        effect.phase = Range::single(45.0);
        assert_eq!(phases(&effect, 3), vec![45.0, 45.0, 45.0]);
        effect.speed = Range::span(60.0, 120.0);
        assert_eq!(effect.params(2, 3).speed, 120.0);
        assert_eq!(effect.params(0, 1).phase, 45.0);
    }

    #[test]
    fn ranges_parse_and_print() {
        assert_eq!(Range::parse("0 Thru 360"), Some(Range::span(0.0, 360.0)));
        assert_eq!(Range::parse("-50"), Some(Range::single(-50.0)));
        assert_eq!(Range::parse("1 thru"), None);
        assert_eq!(Range::parse("1 thru 2 thru 3"), None);
        assert_eq!(Range::span(0.0, 360.0).label("°"), "0 Thru 360°");
        assert_eq!(Range::single(60.0).label(" BPM"), "60 BPM");
    }

    #[test]
    fn attack_and_release() {
        let mut effect = Effect::new(1, Channel::Dimmer, vec![]);
        effect.attack = Range::single(1000.0);
        effect.release = Range::single(500.0);
        assert_eq!(effect.level(0, 1, 0.0), 0.0);
        effect.run = Some(Run { fixtures: vec![1], started: 10.0, released: None });
        assert!(close(effect.level(0, 1, 10.5), 0.5));
        assert!(close(effect.level(0, 1, 12.0), 1.0));
        effect.run.as_mut().unwrap().released = Some(20.0);
        assert!(close(effect.level(0, 1, 20.25), 0.5));
        assert!(!effect.finished(20.25));
        assert!(effect.finished(20.5));
        let params = effect.params(0, 1);
        assert!(close(effect.position(&params, 0.25), 90.0));
        assert!(close(effect.position(&effect.params(1, 4), 0.25), 0.0));
    }
}

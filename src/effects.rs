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
    Custom,
}

impl Form {
    pub const ALL: [Form; 7] = [Form::Sine, Form::SawUp, Form::SawDown, Form::Triangle, Form::Square, Form::Pwm, Form::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Form::Sine => "Sine",
            Form::SawUp => "Saw up",
            Form::SawDown => "Saw down",
            Form::Triangle => "Triangle",
            Form::Square => "Square",
            Form::Pwm => "PWM",
            Form::Custom => "Custom",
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
    pub const ALL: [Phasing; 4] = [Phasing::LowToHigh, Phasing::HighToLow, Phasing::CenterOut, Phasing::OutsideIn];

    pub fn name(self) -> &'static str {
        match self {
            Phasing::LowToHigh => "Low to high",
            Phasing::HighToLow => "High to low",
            Phasing::CenterOut => "Center out",
            Phasing::OutsideIn => "Outside in",
        }
    }

    pub fn phase(self, index: usize, count: usize) -> f32 {
        if count < 2 {
            return 0.0;
        }
        let steps = |level: usize, levels: usize| level as f32 / levels as f32 * 360.0;
        match self {
            Phasing::LowToHigh => steps(index, count),
            Phasing::HighToLow => steps(count - 1 - index, count),
            Phasing::CenterOut | Phasing::OutsideIn => {
                let levels = count.div_ceil(2);
                let level = (2 * index).abs_diff(count - 1) / 2;
                steps(if self == Phasing::CenterOut { level } else { levels - 1 - level }, levels)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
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
    pub points: Vec<Point>,
    pub duty: f32,
    pub phasing: Phasing,
    pub speed: f32,
    pub attack: u32,
    pub release: u32,
    pub width: f32,
    pub high: f32,
    pub low: f32,
    #[serde(skip)]
    pub run: Option<Run>,
}

fn fade(elapsed: f64, ms: u32) -> f32 {
    if ms == 0 { 1.0 } else { (elapsed * 1000.0 / ms as f64).clamp(0.0, 1.0) as f32 }
}

impl Effect {
    pub fn new(id: u32, fixtures: Vec<u32>) -> Self {
        Self {
            id,
            name: format!("Effect {id}"),
            channel: Channel::Dimmer,
            scope: Scope::Universal,
            fixtures,
            form: Form::Sine,
            points: vec![Point { x: 0.0, y: -100.0 }, Point { x: 90.0, y: 100.0 }, Point { x: 180.0, y: -100.0 }],
            duty: 25.0,
            phasing: Phasing::LowToHigh,
            speed: 60.0,
            attack: 0,
            release: 0,
            width: 100.0,
            high: 100.0,
            low: -100.0,
            run: None,
        }
    }

    pub fn shape(&self, t: f32) -> f32 {
        match self.form {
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
                if t * 100.0 < self.duty {
                    100.0
                } else {
                    -100.0
                }
            }
            Form::Custom => custom(&self.points, t * 360.0),
        }
    }

    pub fn value(&self, degrees: f32) -> f32 {
        let x = degrees.rem_euclid(360.0);
        let span = 3.6 * self.width;
        let y = if span <= 0.0 || x >= span { -100.0 } else { self.shape(x / span) };
        self.scale(y)
    }

    pub fn scale(&self, y: f32) -> f32 {
        self.low + (y + 100.0) / 200.0 * (self.high - self.low)
    }

    pub fn unscale(&self, value: f32) -> f32 {
        if (self.high - self.low).abs() < f32::EPSILON {
            return 0.0;
        }
        ((value - self.low) / (self.high - self.low) * 200.0 - 100.0).clamp(-100.0, 100.0)
    }

    pub fn position(&self, index: usize, count: usize, elapsed: f64) -> f32 {
        let turn = (elapsed * self.speed as f64 / 60.0).rem_euclid(1.0) as f32 * 360.0;
        (turn - self.phasing.phase(index, count)).rem_euclid(360.0)
    }

    pub fn level(&self, now: f64) -> f32 {
        let Some(run) = &self.run else { return 0.0 };
        let attack = fade(now - run.started, self.attack);
        let release = run.released.map_or(1.0, |at| 1.0 - fade(now - at, self.release));
        attack * release
    }

    pub fn finished(&self, now: f64) -> bool {
        self.run.as_ref().and_then(|r| r.released).is_some_and(|at| self.release == 0 || (now - at) * 1000.0 >= self.release as f64)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn forms() {
        let mut effect = Effect::new(1, vec![]);
        assert!(close(effect.value(90.0), 100.0));
        assert!(close(effect.value(270.0), -100.0));
        effect.form = Form::SawUp;
        assert!(close(effect.value(180.0), 0.0));
        effect.form = Form::Triangle;
        assert!(close(effect.value(180.0), 100.0));
        effect.form = Form::Pwm;
        assert!(close(effect.value(80.0), 100.0));
        assert!(close(effect.value(100.0), -100.0));
        effect.form = Form::Custom;
        assert!(close(effect.value(45.0), 0.0));
        assert!(close(effect.value(270.0), -100.0));
    }

    #[test]
    fn width_high_and_low() {
        let mut effect = Effect::new(1, vec![]);
        effect.width = 50.0;
        assert!(close(effect.value(45.0), 100.0));
        assert!(close(effect.value(200.0), -100.0));
        effect.high = 50.0;
        effect.low = 0.0;
        assert!(close(effect.value(45.0), 50.0));
        assert!(close(effect.value(300.0), 0.0));
        assert!(close(effect.unscale(25.0), 0.0));
    }

    #[test]
    fn custom_points_wrap_around() {
        let mut effect = Effect::new(1, vec![]);
        effect.form = Form::Custom;
        effect.points = vec![Point { x: 90.0, y: 100.0 }, Point { x: 270.0, y: -100.0 }];
        assert!(close(effect.value(0.0), 0.0));
        assert!(close(effect.value(180.0), 0.0));
        assert_eq!(effect.add_point(Point { x: 180.0, y: 50.0 }), 1);
        assert!(close(effect.value(180.0), 50.0));
        assert_eq!(effect.move_point(1, Point { x: 300.0, y: 0.0 }), 2);
        effect.points.clear();
        assert!(close(effect.value(10.0), 0.0));
    }

    #[test]
    fn phasing_follows_selection_order() {
        let phases = |phasing: Phasing, count: usize| (0..count).map(|i| phasing.phase(i, count)).collect::<Vec<_>>();
        assert_eq!(phases(Phasing::LowToHigh, 4), vec![0.0, 90.0, 180.0, 270.0]);
        assert_eq!(phases(Phasing::HighToLow, 4), vec![270.0, 180.0, 90.0, 0.0]);
        assert_eq!(phases(Phasing::CenterOut, 4), vec![180.0, 0.0, 0.0, 180.0]);
        assert_eq!(phases(Phasing::OutsideIn, 5), vec![0.0, 120.0, 240.0, 120.0, 0.0]);
        assert_eq!(phases(Phasing::CenterOut, 1), vec![0.0]);
    }

    #[test]
    fn attack_and_release() {
        let mut effect = Effect::new(1, vec![]);
        effect.attack = 1000;
        effect.release = 500;
        assert_eq!(effect.level(0.0), 0.0);
        effect.run = Some(Run { fixtures: vec![1], started: 10.0, released: None });
        assert!(close(effect.level(10.5), 0.5));
        assert!(close(effect.level(12.0), 1.0));
        effect.run.as_mut().unwrap().released = Some(20.0);
        assert!(close(effect.level(20.25), 0.5));
        assert!(!effect.finished(20.25));
        assert!(effect.finished(20.5));
        assert!(close(effect.position(0, 1, 0.25), 90.0));
        assert!(close(effect.position(1, 4, 0.25), 0.0));
    }
}

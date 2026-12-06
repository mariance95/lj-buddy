use std::collections::BTreeMap;

use egui::Color32;
use serde::{Deserialize, Serialize};

use crate::show::{Attribute, Colour};

pub const MAX_CUES: u32 = 99999;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Values {
    pub dimmer: Option<f32>,
    pub pan: Option<f32>,
    pub tilt: Option<f32>,
    pub colour: Option<Colour>,
    #[serde(default)]
    pub shutter: Option<f32>,
    #[serde(default)]
    pub zoom: Option<f32>,
    #[serde(default)]
    pub focus: Option<f32>,
    #[serde(default)]
    pub gobo: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<crate::effects::Channel, f32>,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| mix(x as f32, y as f32, t).round() as u8;
    Color32::from_rgb(channel(a.r(), b.r()), channel(a.g(), b.g()), channel(a.b(), b.b()))
}

impl Values {
    pub fn is_empty(&self) -> bool {
        self.dimmer.is_none() && self.pan.is_none() && self.tilt.is_none() && self.colour.is_none() && self.beam().iter().all(Option::is_none) && self.extra.is_empty()
    }

    pub fn merge(&mut self, other: &Values) {
        if other.dimmer.is_some() {
            self.dimmer = other.dimmer;
        }
        if other.pan.is_some() {
            self.pan = other.pan;
        }
        if other.tilt.is_some() {
            self.tilt = other.tilt;
        }
        if other.colour.is_some() {
            self.colour = other.colour.clone();
        }
        for (mine, theirs) in [(&mut self.shutter, other.shutter), (&mut self.zoom, other.zoom), (&mut self.focus, other.focus), (&mut self.gobo, other.gobo)] {
            if theirs.is_some() {
                *mine = theirs;
            }
        }
        self.extra.extend(other.extra.iter().map(|(c, v)| (*c, *v)));
    }

    pub fn clear(&mut self, channel: crate::effects::Channel) {
        use crate::effects::Channel;
        match channel {
            Channel::Dimmer => self.dimmer = None,
            Channel::Pan | Channel::Tilt => {
                self.pan = None;
                self.tilt = None;
            }
            Channel::Red | Channel::Green | Channel::Blue => self.colour = None,
            Channel::Shutter => self.shutter = None,
            Channel::Zoom => self.zoom = None,
            Channel::Focus => self.focus = None,
            Channel::Gobo => self.gobo = None,
            extra => {
                self.extra.remove(&extra);
            }
        }
    }

    pub fn get(&self, channel: crate::effects::Channel) -> Option<f32> {
        use crate::effects::Channel;
        match channel {
            Channel::Dimmer => self.dimmer,
            Channel::Pan => self.pan,
            Channel::Tilt => self.tilt,
            Channel::Red => self.colour.as_ref().map(|c| c.rgb.r() as f32 / 255.0),
            Channel::Green => self.colour.as_ref().map(|c| c.rgb.g() as f32 / 255.0),
            Channel::Blue => self.colour.as_ref().map(|c| c.rgb.b() as f32 / 255.0),
            Channel::Shutter => self.shutter,
            Channel::Zoom => self.zoom,
            Channel::Focus => self.focus,
            Channel::Gobo => self.gobo,
            other => self.extra.get(&other).copied(),
        }
    }

    pub fn set(&mut self, channel: crate::effects::Channel, level: f32) {
        use crate::effects::Channel;
        let byte = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
        let rgb = self.colour.as_ref().map_or(Color32::WHITE, |c| c.rgb);
        let mixed = |rgb: Color32| Some(Colour { name: "Mixed".into(), rgb });
        match channel {
            Channel::Dimmer => self.dimmer = Some(level),
            Channel::Pan => self.pan = Some(level),
            Channel::Tilt => self.tilt = Some(level),
            Channel::Red => self.colour = mixed(Color32::from_rgb(byte, rgb.g(), rgb.b())),
            Channel::Green => self.colour = mixed(Color32::from_rgb(rgb.r(), byte, rgb.b())),
            Channel::Blue => self.colour = mixed(Color32::from_rgb(rgb.r(), rgb.g(), byte)),
            Channel::Shutter => self.shutter = Some(level),
            Channel::Zoom => self.zoom = Some(level),
            Channel::Focus => self.focus = Some(level),
            Channel::Gobo => self.gobo = Some(level),
            other => {
                self.extra.insert(other, level);
            }
        }
    }

    pub fn beam(&self) -> [Option<f32>; 4] {
        [self.shutter, self.zoom, self.focus, self.gobo]
    }

    pub fn fade(from: Option<&Values>, to: &Values, t: f32) -> Values {
        let start = from.cloned().unwrap_or_default();
        Values {
            dimmer: to.dimmer.map(|d| mix(start.dimmer.unwrap_or(0.0), d, t)),
            pan: to.pan.map(|p| mix(start.pan.unwrap_or(p), p, t)),
            tilt: to.tilt.map(|p| mix(start.tilt.unwrap_or(p), p, t)),
            colour: to.colour.as_ref().map(|c| match &start.colour {
                Some(s) => Colour { name: c.name.clone(), rgb: mix_colour(s.rgb, c.rgb, t) },
                None => c.clone(),
            }),
            shutter: to.shutter,
            zoom: to.zoom.map(|z| mix(start.zoom.unwrap_or(z), z, t)),
            focus: to.focus.map(|f| mix(start.focus.unwrap_or(f), f, t)),
            gobo: to.gobo,
            extra: to.extra.iter().map(|(c, v)| (*c, mix(start.extra.get(c).copied().unwrap_or(*v), *v, t))).collect(),
        }
    }

    pub fn attributes(&self) -> Vec<Attribute> {
        let mut list = Vec::new();
        if self.dimmer.is_some() {
            list.push(Attribute::Dimmer);
        }
        if self.pan.is_some() || self.tilt.is_some() {
            list.push(Attribute::Position);
        }
        if self.colour.is_some() {
            list.push(Attribute::Colour);
        }
        if self.zoom.is_some() {
            list.push(Attribute::Beam);
        }
        if self.focus.is_some() {
            list.push(Attribute::Focus);
        }
        if self.gobo.is_some() {
            list.push(Attribute::Gobo);
        }
        for channel in self.extra.keys() {
            if !list.contains(&channel.group()) {
                list.push(channel.group());
            }
        }
        list
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(d) = self.dimmer {
            parts.push(format!("Dim {}", crate::show::value_text(d)));
        }
        if let (Some(p), Some(t)) = (self.pan, self.tilt) {
            parts.push(format!("Pan {} Tilt {}", crate::show::value_text(p), crate::show::value_text(t)));
        }
        if let Some(c) = &self.colour {
            parts.push(c.name.clone());
        }
        parts.join(" · ")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Trigger {
    Go,
    Follow,
    Time,
}

impl Trigger {
    pub fn name(self) -> &'static str {
        match self {
            Trigger::Go => "Go +",
            Trigger::Follow => "Follow",
            Trigger::Time => "Time",
        }
    }

    pub fn next(self) -> Trigger {
        match self {
            Trigger::Go => Trigger::Follow,
            Trigger::Follow => Trigger::Time,
            Trigger::Time => Trigger::Go,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Cue {
    pub number: u32,
    pub name: String,
    pub values: BTreeMap<u32, Values>,
    pub trigger: Trigger,
    pub time: f32,
    pub fade: f32,
    pub delay: f32,
    #[serde(default)]
    pub effects: Vec<u32>,
    /// Universal values: they go to every fixture that has those attributes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common: Option<Values>,
}

impl Cue {
    pub fn new(number: u32, values: BTreeMap<u32, Values>) -> Self {
        Self { number, name: format!("Cue {number}"), values, trigger: Trigger::Go, time: 1.0, fade: 0.0, delay: 0.0, effects: Vec::new(), common: None }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sequence {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub cues: Vec<Cue>,
}

impl Sequence {
    pub fn add_cue(&mut self, values: BTreeMap<u32, Values>) -> Option<u32> {
        let number = self.cues.iter().map(|c| c.number).max().unwrap_or(0) + 1;
        (number <= MAX_CUES).then(|| {
            self.cues.push(Cue::new(number, values));
            number
        })
    }

    pub fn cue_index(&self, number: u32) -> Option<usize> {
        self.cues.iter().position(|c| c.number == number)
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Assignment {
    #[default]
    Empty,
    Group(u32),
    Sequence(u32),
    Effect(u32),
    Preset { attribute: Attribute, number: u16, fixtures: Vec<u32> },
    /// A master speed (1 is the first): the fader sets its BPM.
    MSpeed(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FaderMode {
    Crossfade,
    Temp,
}

impl FaderMode {
    pub const ALL: [FaderMode; 2] = [FaderMode::Crossfade, FaderMode::Temp];

    pub fn name(self) -> &'static str {
        match self {
            FaderMode::Crossfade => "Crossfader",
            FaderMode::Temp => "Temp fader",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Mid,
    High,
    Otp,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::Low, Priority::Mid, Priority::High, Priority::Otp];

    pub fn name(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Mid => "Mid",
            Priority::High => "High",
            Priority::Otp => "OTP",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Priority::Low => "LO",
            Priority::Mid => "MD",
            Priority::High => "HI",
            Priority::Otp => "OTP",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Action {
    None,
    GoPlus,
    GoMinus,
    Temp,
    Flash,
    Toggle,
    Rate1,
    Learn,
    Full,
    Black,
}

impl Action {
    pub const ALL: [Action; 10] =
        [Action::None, Action::GoPlus, Action::GoMinus, Action::Temp, Action::Flash, Action::Toggle, Action::Rate1, Action::Learn, Action::Full, Action::Black];

    pub fn name(self) -> &'static str {
        match self {
            Action::None => "—",
            Action::GoPlus => "Go +",
            Action::GoMinus => "Go -",
            Action::Temp => "Temp",
            Action::Flash => "Flash",
            Action::Toggle => "Toggle",
            Action::Rate1 => "Rate 1",
            Action::Learn => "Learn",
            Action::Full => "Full",
            Action::Black => "Black",
        }
    }

    pub fn held(self) -> bool {
        matches!(self, Action::Temp | Action::Flash | Action::Full | Action::Black)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Executor {
    pub assignment: Assignment,
    pub mode: FaderMode,
    pub priority: Priority,
    pub actions: [Action; 5],
}

impl Executor {
    pub fn fader() -> Self {
        Self {
            assignment: Assignment::Empty,
            mode: FaderMode::Crossfade,
            priority: Priority::Mid,
            actions: [Action::GoPlus, Action::GoMinus, Action::Flash, Action::Toggle, Action::Temp],
        }
    }

    pub fn button() -> Self {
        Self { actions: [Action::Toggle, Action::None, Action::None, Action::None, Action::None], ..Self::fader() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Hold {
    Flash,
    Temp,
    Full,
    Black,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ExecState {
    pub active: bool,
    pub cue: usize,
    pub started: f64,
    pub from: BTreeMap<u32, Values>,
    pub hold: Option<Hold>,
    pub rate: f32,
    pub taps: Vec<f64>,
}

impl Default for ExecState {
    fn default() -> Self {
        Self { active: false, cue: 0, started: 0.0, from: BTreeMap::new(), hold: None, rate: 1.0, taps: Vec::new() }
    }
}

impl ExecState {
    pub fn go_to(&mut self, cue: usize, now: f64, current: BTreeMap<u32, Values>) {
        self.from = current;
        self.cue = cue;
        self.started = now;
        self.active = true;
    }

    pub fn instant(&self) -> bool {
        self.hold == Some(Hold::Flash)
    }

    pub fn shown(&self) -> bool {
        self.active || matches!(self.hold, Some(Hold::Flash | Hold::Temp | Hold::Full))
    }

    pub fn level(&self, fader: Option<f32>) -> f32 {
        match self.hold {
            Some(Hold::Flash | Hold::Full | Hold::Temp) => 1.0,
            Some(Hold::Black) => 0.0,
            None => fader.unwrap_or(1.0),
        }
    }

    pub fn values(&self, sequence: &Sequence, now: f64) -> BTreeMap<u32, Values> {
        let Some(cue) = sequence.cues.get(self.cue) else { return BTreeMap::new() };
        let elapsed = (now - self.started) as f32 * self.rate - cue.delay;
        let progress = if self.instant() || cue.fade <= 0.0 { if elapsed >= 0.0 || self.instant() { 1.0 } else { 0.0 } } else { (elapsed / cue.fade).clamp(0.0, 1.0) };
        cue.values.iter().map(|(id, target)| (*id, Values::fade(self.from.get(id), target, progress))).collect()
    }

    pub fn auto_advance(&mut self, sequence: &Sequence, now: f64) -> bool {
        if !self.shown() || sequence.cues.len() < 2 || self.cue >= sequence.cues.len() {
            return false;
        }
        let next = (self.cue + 1) % sequence.cues.len();
        let (current, coming) = (&sequence.cues[self.cue], &sequence.cues[next]);
        let elapsed = (now - self.started) as f32 * self.rate;
        let due = match coming.trigger {
            Trigger::Go => return false,
            Trigger::Follow => current.delay + current.fade,
            Trigger::Time => coming.time,
        };
        if elapsed < due.max(0.05) {
            return false;
        }
        let shown = self.values(sequence, now);
        let active = self.active;
        self.go_to(next, now, shown);
        self.active = active;
        true
    }

    pub fn tap(&mut self, now: f64, base_bpm: f32) -> Option<f32> {
        self.taps.retain(|&t| now - t < 3.0);
        self.taps.push(now);
        if self.taps.len() < 2 {
            return None;
        }
        let intervals: Vec<f64> = self.taps.windows(2).map(|w| w[1] - w[0]).collect();
        let average = intervals.iter().sum::<f64>() / intervals.len() as f64;
        let bpm = (60.0 / average) as f32;
        self.rate = bpm / base_bpm.max(1.0);
        Some(bpm)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Contribution {
    pub priority: Priority,
    pub mode: FaderMode,
    pub level: f32,
    pub values: BTreeMap<u32, Values>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dim(level: f32) -> Values {
        Values { dimmer: Some(level), ..Default::default() }
    }

    fn sequence() -> Sequence {
        let mut sequence = Sequence { id: 1, name: "Seq".into(), cues: Vec::new() };
        sequence.add_cue(BTreeMap::from([(1, dim(1.0))]));
        sequence.add_cue(BTreeMap::from([(1, dim(0.5))]));
        sequence
    }

    #[test]
    fn cues_fade_from_what_was_shown() {
        let mut sequence = sequence();
        sequence.cues[1].fade = 2.0;
        sequence.cues[1].delay = 1.0;
        let mut state = ExecState::default();
        state.go_to(0, 0.0, BTreeMap::new());
        assert_eq!(state.values(&sequence, 0.0)[&1].dimmer, Some(1.0));
        let shown = state.values(&sequence, 5.0);
        state.go_to(1, 10.0, shown);
        assert_eq!(state.values(&sequence, 10.5)[&1].dimmer, Some(1.0), "still in the delay");
        assert_eq!(state.values(&sequence, 12.0)[&1].dimmer, Some(0.75));
        assert_eq!(state.values(&sequence, 13.0)[&1].dimmer, Some(0.5));
        state.hold = Some(Hold::Flash);
        state.go_to(1, 20.0, BTreeMap::from([(1, dim(0.0))]));
        assert_eq!(state.values(&sequence, 20.0)[&1].dimmer, Some(0.5), "flash ignores fades");
    }

    #[test]
    fn follow_and_time_advance_by_themselves() {
        let mut sequence = sequence();
        sequence.add_cue(BTreeMap::from([(1, dim(0.2))]));
        sequence.cues[0].fade = 1.0;
        sequence.cues[1].trigger = Trigger::Follow;
        sequence.cues[2].trigger = Trigger::Time;
        sequence.cues[2].time = 3.0;
        let mut state = ExecState::default();
        state.go_to(0, 0.0, BTreeMap::new());
        assert!(!state.auto_advance(&sequence, 0.5));
        assert!(state.auto_advance(&sequence, 1.0));
        assert_eq!(state.cue, 1);
        assert!(!state.auto_advance(&sequence, 3.0));
        assert!(state.auto_advance(&sequence, 4.0));
        assert_eq!(state.cue, 2);
        assert!(!state.auto_advance(&sequence, 100.0), "cue 1 waits for Go +");
        state.rate = 2.0;
        state.go_to(0, 200.0, BTreeMap::new());
        assert!(state.auto_advance(&sequence, 200.5), "rate doubles the speed");
        state.active = false;
        state.hold = Some(Hold::Flash);
        assert!(state.auto_advance(&sequence, 300.0));
        assert!(!state.active, "following while flashed does not leave it on");
    }

    #[test]
    fn learn_sets_the_rate_from_taps() {
        let mut state = ExecState::default();
        assert_eq!(state.tap(0.0, 60.0), None);
        assert_eq!(state.tap(0.5, 60.0), Some(120.0));
        assert_eq!(state.rate, 2.0);
        assert_eq!(state.tap(10.0, 60.0), None, "old taps are forgotten");
    }

    #[test]
    fn holds_override_the_fader() {
        let mut state = ExecState::default();
        assert_eq!(state.level(Some(0.4)), 0.4);
        state.hold = Some(Hold::Black);
        assert_eq!(state.level(Some(0.4)), 0.0);
        state.hold = Some(Hold::Full);
        assert!(state.shown());
        assert_eq!(state.level(Some(0.4)), 1.0);
        let mut sequence = sequence();
        assert_eq!(sequence.add_cue(BTreeMap::new()), Some(3));
        sequence.cues.last_mut().unwrap().number = MAX_CUES;
        assert_eq!(sequence.add_cue(BTreeMap::new()), None);
    }
}

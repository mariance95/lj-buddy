//! The Timers, Agenda, DMX Profiles, Images, Gels and Timecode pools.

use serde::{Deserialize, Serialize};

/// A stopwatch, or a countdown from its duration.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Timer {
    pub name: String,
    pub countdown: bool,
    /// Seconds a countdown starts from.
    pub duration: f64,
    /// Seconds run while it was stopped.
    #[serde(default)]
    pub elapsed: f64,
    /// When it was started (console time); only while running, never saved.
    #[serde(skip)]
    pub started: Option<f64>,
}

impl Timer {
    pub fn new(name: String) -> Self {
        Self { name, countdown: false, duration: 60.0, elapsed: 0.0, started: None }
    }

    pub fn run_time(&self, now: f64) -> f64 {
        self.elapsed + self.started.map_or(0.0, |s| (now - s).max(0.0))
    }

    /// What it shows: the time run, or the time left of a countdown.
    pub fn shown(&self, now: f64) -> f64 {
        if self.countdown { (self.duration - self.run_time(now)).max(0.0) } else { self.run_time(now) }
    }

    pub fn finished(&self, now: f64) -> bool {
        self.countdown && self.run_time(now) >= self.duration
    }

    pub fn start(&mut self, now: f64) {
        if self.finished(now) {
            self.elapsed = 0.0;
        }
        self.started.get_or_insert(now);
    }

    pub fn stop(&mut self, now: f64) {
        self.elapsed = self.run_time(now);
        self.started = None;
    }

    pub fn reset(&mut self, now: f64) {
        self.elapsed = 0.0;
        if self.started.is_some() {
            self.started = Some(now);
        }
    }
}

/// Minutes and seconds (and hours when there are).
pub fn clock_text(seconds: f64) -> String {
    let total = seconds.max(0.0);
    let whole = total as u64;
    let tenth = ((total - whole as f64) * 10.0) as u64;
    if whole >= 3600 { format!("{}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60) } else { format!("{:02}:{:02}.{tenth}", whole / 60, whole % 60) }
}

/// A command run at a time of day: on some days of the week, or on one date.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AgendaItem {
    pub name: String,
    /// "HH:MM", 24 hours.
    pub time: String,
    /// Monday to Sunday.
    pub days: [bool; 7],
    /// "YYYY-MM-DD": only that day (the days are not used).
    pub date: String,
    /// A command line, as typed in the command line.
    pub command: String,
    pub enabled: bool,
}

impl Default for AgendaItem {
    fn default() -> Self {
        Self { name: "Agenda".into(), time: "20:00".into(), days: [true; 7], date: String::new(), command: String::new(), enabled: true }
    }
}

impl AgendaItem {
    /// Whether it runs at this minute ("YYYY-MM-DD", "HH:MM", 0 for Monday).
    pub fn due(&self, date: &str, time: &str, weekday: usize) -> bool {
        self.enabled && !self.command.trim().is_empty() && self.time.trim() == time && if self.date.trim().is_empty() { self.days.get(weekday).copied().unwrap_or(false) } else { self.date.trim() == date }
    }
}

/// The shape of a DMX profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    Linear,
    Square,
    Root,
    SCurve,
    Switch,
}

impl Curve {
    pub const ALL: [Curve; 5] = [Curve::Linear, Curve::Square, Curve::Root, Curve::SCurve, Curve::Switch];

    pub fn name(self) -> &'static str {
        match self {
            Curve::Linear => "Linear",
            Curve::Square => "Square",
            Curve::Root => "Root",
            Curve::SCurve => "S-Curve",
            Curve::Switch => "Switch",
        }
    }
}

/// A DMX profile: how the dimmer of the fixtures linked to it goes out.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub curve: Curve,
    /// What 0 and full become on the output.
    pub low: f32,
    pub high: f32,
    pub invert: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self { name: "Profile".into(), curve: Curve::Linear, low: 0.0, high: 1.0, invert: false }
    }
}

impl Profile {
    pub fn apply(&self, level: f32) -> f32 {
        let v = level.clamp(0.0, 1.0);
        let mut t = match self.curve {
            Curve::Linear => v,
            Curve::Square => v * v,
            Curve::Root => v.sqrt(),
            Curve::SCurve => v * v * (3.0 - 2.0 * v),
            Curve::Switch => {
                if v > 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        if self.invert {
            t = 1.0 - t;
        }
        (self.low + (self.high - self.low) * t).clamp(0.0, 1.0)
    }
}

/// A picture kept in the show (the background of a 2D view…).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ImageItem {
    pub name: String,
    pub image: crate::show::IconImage,
}

/// A color filter.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Gel {
    pub name: String,
    pub maker: String,
    pub rgb: [u8; 3],
}

/// Common filters with the color they give a white source, approximately.
pub const GEL_LIBRARY: [(&str, &str, [u8; 3]); 40] = [
    ("L002", "Rose Pink", [255, 61, 166]),
    ("L010", "Medium Yellow", [255, 225, 0]),
    ("L019", "Fire", [255, 60, 0]),
    ("L026", "Bright Red", [218, 0, 40]),
    ("L036", "Medium Pink", [255, 140, 190]),
    ("L048", "Rose Purple", [200, 90, 220]),
    ("L053", "Paler Lavender", [220, 215, 255]),
    ("L058", "Lavender", [170, 120, 230]),
    ("L079", "Just Blue", [0, 72, 180]),
    ("L089", "Moss Green", [90, 200, 90]),
    ("L101", "Yellow", [255, 232, 0]),
    ("L106", "Primary Red", [230, 0, 30]),
    ("L115", "Peacock Blue", [0, 190, 180]),
    ("L116", "Medium Blue-Green", [0, 160, 140]),
    ("L117", "Steel Blue", [180, 230, 255]),
    ("L119", "Dark Blue", [0, 30, 160]),
    ("L120", "Deep Blue", [0, 40, 190]),
    ("L124", "Dark Green", [0, 140, 60]),
    ("L126", "Mauve", [160, 0, 140]),
    ("L132", "Medium Blue", [0, 110, 220]),
    ("L135", "Deep Golden Amber", [255, 90, 0]),
    ("L139", "Primary Green", [0, 150, 40]),
    ("L141", "Bright Blue", [0, 140, 230]),
    ("L147", "Apricot", [255, 160, 110]),
    ("L151", "Gold Tint", [255, 200, 180]),
    ("L158", "Deep Orange", [255, 110, 0]),
    ("L164", "Flame Red", [255, 40, 0]),
    ("L179", "Chrome Orange", [255, 150, 0]),
    ("L180", "Dark Lavender", [130, 80, 220]),
    ("L181", "Congo Blue", [40, 0, 140]),
    ("L195", "Zenith Blue", [20, 60, 200]),
    ("L200", "Double CT Blue", [140, 180, 255]),
    ("L201", "Full CT Blue", [180, 205, 255]),
    ("L202", "Half CT Blue", [215, 228, 255]),
    ("L203", "Quarter CT Blue", [235, 242, 255]),
    ("L204", "Full CT Orange", [255, 190, 120]),
    ("L205", "Half CT Orange", [255, 215, 170]),
    ("L206", "Quarter CT Orange", [255, 232, 205]),
    ("L328", "Follies Pink", [255, 40, 170]),
    ("L332", "Special Rose Pink", [255, 60, 140]),
];

/// What a timecode show does at a time.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum TcAction {
    /// A command line.
    Command(String),
    /// Go+ (or Go- with a negative step) on an executor.
    Go { page: u16, index: u32, step: i32 },
}

impl TcAction {
    pub fn text(&self) -> String {
        match self {
            TcAction::Command(line) => line.clone(),
            TcAction::Go { page, index, step } => format!("Go{} Exec {page}.{index}", if *step < 0 { "-" } else { "+" }),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TcEvent {
    /// Seconds from the start.
    pub time: f64,
    pub action: TcAction,
}

/// A timecode show: events on a time line, played by the console clock.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TimecodeShow {
    pub name: String,
    pub events: Vec<TcEvent>,
}

impl TimecodeShow {
    pub fn add(&mut self, time: f64, action: TcAction) {
        let at = self.events.iter().position(|e| e.time > time).unwrap_or(self.events.len());
        self.events.insert(at, TcEvent { time, action });
    }

    pub fn length(&self) -> f64 {
        self.events.last().map_or(0.0, |e| e.time)
    }
}

/// Where a remote input comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum RemoteSource {
    Analog,
    #[default]
    Midi,
    Dmx,
}

impl RemoteSource {
    pub const ALL: [RemoteSource; 3] = [RemoteSource::Analog, RemoteSource::Midi, RemoteSource::Dmx];

    pub fn name(self) -> &'static str {
        match self {
            RemoteSource::Analog => "Analog Remotes",
            RemoteSource::Midi => "MIDI Remotes",
            RemoteSource::Dmx => "DMX Remotes",
        }
    }

    /// What its input number is called.
    pub fn input(self) -> &'static str {
        match self {
            RemoteSource::Analog => "Input",
            RemoteSource::Midi => "Note",
            RemoteSource::Dmx => "DMX Address",
        }
    }
}

/// What a remote input does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum RemoteType {
    #[default]
    None,
    /// Plays an executor: its fader or one of its buttons.
    Exec,
    /// Runs a command line.
    Cmd,
    /// Presses a console key.
    Hardkey,
}

impl RemoteType {
    pub const ALL: [RemoteType; 4] = [RemoteType::None, RemoteType::Exec, RemoteType::Cmd, RemoteType::Hardkey];

    pub fn name(self) -> &'static str {
        match self {
            RemoteType::None => "None",
            RemoteType::Exec => "Exec",
            RemoteType::Cmd => "CMD",
            RemoteType::Hardkey => "Hardkey",
        }
    }
}

/// The executor parts a remote input can play.
pub const REMOTE_BUTTONS: [&str; 4] = ["Fader", "Button 1", "Button 2", "Button 3"];

/// One line of Remote Inputs Setup.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteInput {
    pub source: RemoteSource,
    pub name: String,
    /// The MIDI note, the DMX address or the analog input.
    pub input: u16,
    /// MIDI channel 1 to 16; 0 listens to all.
    pub channel: u8,
    pub kind: RemoteType,
    /// 0 is the current page.
    pub page: u16,
    pub executor: u32,
    /// Its place in REMOTE_BUTTONS.
    pub button: u8,
    /// The console key a Hardkey presses.
    pub keycode: String,
    pub command: String,
    pub info: String,
}

impl Default for RemoteInput {
    fn default() -> Self {
        Self { source: RemoteSource::Midi, name: "MIDI Input".into(), input: 0, channel: 0, kind: RemoteType::None, page: 0, executor: 1, button: 1, keycode: String::new(), command: String::new(), info: String::new() }
    }
}

impl RemoteInput {
    pub fn new(source: RemoteSource, input: u16, executor: u32) -> Self {
        let name = match source {
            RemoteSource::Analog => "Analog Input",
            RemoteSource::Midi => "MIDI Input",
            RemoteSource::Dmx => "DMX Input",
        };
        Self { source, name: name.into(), input, executor, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_shape_the_dimmer() {
        let mut profile = Profile::default();
        assert_eq!(profile.apply(0.5), 0.5);
        profile.curve = Curve::Square;
        assert_eq!(profile.apply(0.5), 0.25);
        profile.curve = Curve::Switch;
        assert_eq!(profile.apply(0.01), 1.0);
        profile.curve = Curve::Linear;
        profile.invert = true;
        profile.low = 0.2;
        assert!((profile.apply(1.0) - 0.2).abs() < 1e-6);
    }

    #[test]
    fn agenda_and_timers() {
        let item = AgendaItem { command: "Go".into(), days: [true, false, false, false, false, false, false], ..Default::default() };
        assert!(item.due("2026-12-07", "20:00", 0));
        assert!(!item.due("2026-12-08", "20:00", 1));
        let mut timer = Timer::new("T".into());
        timer.countdown = true;
        timer.duration = 10.0;
        timer.start(0.0);
        assert_eq!(timer.shown(4.0), 6.0);
        assert!(timer.finished(12.0));
        assert_eq!(clock_text(75.5), "01:15.5");
    }
}

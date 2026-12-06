use std::collections::BTreeMap;

use egui::{Color32, Pos2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::effects::{Channel, CustomForm, Effect, Form, Path, Run, Scope, Target};
use crate::playback::{Contribution, FaderMode, Priority, Sequence, Values};

pub const UNIVERSE_SIZE: u16 = 512;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Spot,
    Wash,
    Blinder,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Spot, Kind::Wash, Kind::Blinder];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Spot => "Moving spot",
            Kind::Wash => "LED wash",
            Kind::Blinder => "Blinder",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Kind::Spot => "Spot",
            Kind::Wash => "Wash",
            Kind::Blinder => "Blinder",
        }
    }

    pub fn channels(self) -> &'static [Channel] {
        match self {
            Kind::Spot => &[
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
                Channel::GoboRotation,
                Channel::Prism,
                Channel::PrismRotation,
                Channel::Frost,
                Channel::Iris,
                Channel::Speed,
                Channel::Control,
            ],
            Kind::Wash => &[Channel::Dimmer, Channel::Red, Channel::Green, Channel::Blue, Channel::White, Channel::Shutter, Channel::Zoom, Channel::Control],
            Kind::Blinder => &[Channel::Dimmer],
        }
    }

    pub fn footprint(self) -> u16 {
        match self {
            Kind::Spot => 16,
            Kind::Wash => 8,
            Kind::Blinder => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Patch {
    pub universe: u16,
    pub address: u16,
}

impl Patch {
    pub fn new(universe: u16, address: u16) -> Self {
        Self { universe, address }
    }

    pub fn parse(text: &str) -> Option<Patch> {
        let (universe, address) = match text.split_once('.') {
            Some((u, a)) => (u.trim().parse().ok()?, a.trim().parse().ok()?),
            None => (1, text.trim().parse().ok()?),
        };
        (universe >= 1 && (1..=UNIVERSE_SIZE).contains(&address)).then_some(Patch { universe, address })
    }

    pub fn last(self, footprint: u16) -> u16 {
        self.address + footprint - 1
    }

    pub fn fits(self, footprint: u16) -> bool {
        self.universe >= 1 && self.address >= 1 && self.last(footprint) <= UNIVERSE_SIZE
    }

    fn next(self, footprint: u16, following: u16) -> Patch {
        let address = self.address + footprint;
        if address + following - 1 > UNIVERSE_SIZE { Patch::new(self.universe + 1, 1) } else { Patch::new(self.universe, address) }
    }

    pub fn label(self) -> String {
        format!("{}.{:03}", self.universe, self.address)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Group {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Attribute {
    All,
    Dimmer,
    Position,
    Gobo,
    Colour,
    Beam,
    Focus,
    Control,
    Shapers,
    Video,
}

impl Attribute {
    pub const ALL: [Attribute; 10] = [
        Attribute::All,
        Attribute::Dimmer,
        Attribute::Position,
        Attribute::Gobo,
        Attribute::Colour,
        Attribute::Beam,
        Attribute::Focus,
        Attribute::Control,
        Attribute::Shapers,
        Attribute::Video,
    ];

    pub fn index(self) -> u8 {
        Attribute::ALL.iter().position(|&a| a == self).unwrap() as u8
    }

    pub fn from_index(index: u8) -> Option<Attribute> {
        Attribute::ALL.get(index as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Attribute::All => "All",
            Attribute::Dimmer => "Dimmer",
            Attribute::Position => "Position",
            Attribute::Gobo => "Gobo",
            Attribute::Colour => "Colour",
            Attribute::Beam => "Beam",
            Attribute::Focus => "Focus",
            Attribute::Control => "Control",
            Attribute::Shapers => "Shapers",
            Attribute::Video => "Video",
        }
    }

    pub fn tint(self) -> Color32 {
        match self {
            Attribute::All => Color32::from_rgb(190, 190, 196),
            Attribute::Dimmer => Color32::from_rgb(214, 160, 32),
            Attribute::Position => Color32::from_rgb(64, 132, 214),
            Attribute::Gobo => Color32::from_rgb(46, 160, 92),
            Attribute::Colour => Color32::from_rgb(196, 70, 150),
            Attribute::Beam => Color32::from_rgb(222, 108, 48),
            Attribute::Focus => Color32::from_rgb(120, 96, 210),
            Attribute::Control => Color32::from_rgb(110, 110, 120),
            Attribute::Shapers => Color32::from_rgb(40, 170, 170),
            Attribute::Video => Color32::from_rgb(170, 60, 60),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Colour {
    pub name: String,
    pub rgb: Color32,
}

fn colour(name: &str, r: u8, g: u8, b: u8) -> Colour {
    Colour { name: name.into(), rgb: Color32::from_rgb(r, g, b) }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Fixture {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    pub group: u32,
    pub patch: Option<Patch>,
    pub dimmer: f32,
    pub pan: f32,
    pub tilt: f32,
    pub colour: Colour,
    pub stage: Pos2,
    #[serde(default)]
    pub shutter: f32,
    #[serde(default = "half")]
    pub zoom: f32,
    #[serde(default = "half")]
    pub focus: f32,
    #[serde(default)]
    pub gobo: f32,
    #[serde(default)]
    pub extra: BTreeMap<Channel, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed: Option<Typed>,
    /// Where the fixture is in the active Stage View. The Stage Views keep the places;
    /// this is only the working copy (read from old shows, never saved).
    #[serde(default, skip_serializing)]
    pub place: Place,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Place {
    pub offset: [f32; 3],
    pub rotation: [f32; 3],
    #[serde(default)]
    pub absolute: bool,
}

impl Place {
    pub const ORIGIN: Place = Place { offset: [0.0; 3], rotation: [0.0; 3], absolute: true };
}

/// The drawings every show starts with in the Icons pool.
pub const BUILTIN_ICONS: [&str; 14] = ["Spot", "Beam", "Wash", "Blinder", "COB", "Pixel Bar", "Brute", "Strobe", "Par", "Fresnel", "Profile", "Laser", "Hazer", "Dimmer"];

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Icon {
    pub name: String,
    /// One of BUILTIN_ICONS, drawn by the console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<String>,
    /// An imported PNG or SVG, kept inside the show with the file it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<IconImage>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct IconImage {
    pub path: String,
    pub svg: bool,
    /// Tells pictures apart in the image cache.
    pub key: u64,
    #[serde(with = "base64_bytes")]
    pub data: std::sync::Arc<[u8]>,
}

impl IconImage {
    pub fn new(path: String, data: Vec<u8>) -> Self {
        let svg = path.to_ascii_lowercase().ends_with(".svg");
        let key = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ *byte as u64).wrapping_mul(0x100_0000_01b3));
        Self { path, svg, key, data: data.into() }
    }

    pub fn uri(&self) -> String {
        format!("bytes://icon-{:016x}.{}", self.key, if self.svg { "svg" } else { "png" })
    }
}

pub fn default_icons() -> BTreeMap<u16, Icon> {
    BUILTIN_ICONS.iter().enumerate().map(|(i, name)| (i as u16 + 1, Icon { name: name.to_string(), builtin: Some(name.to_string()), image: None })).collect()
}

/// Picture bytes as base64 text in the show file.
mod base64_bytes {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub fn encode(data: &[u8]) -> String {
        let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
        for chunk in data.chunks(3) {
            let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    pub fn decode(text: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len() / 4 * 3);
        let (mut bits, mut count) = (0u32, 0);
        for c in text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
            bits = bits << 6 | TABLE.iter().position(|t| *t == c)? as u32;
            count += 6;
            if count >= 8 {
                count -= 8;
                out.push((bits >> count) as u8);
                bits &= (1 << count) - 1;
            }
        }
        Some(out)
    }

    pub fn serialize<S: Serializer>(data: &Arc<[u8]>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode(data))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<[u8]>, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode(&text).map(Into::into).ok_or_else(|| serde::de::Error::custom("bad picture data"))
    }

    #[cfg(test)]
    #[test]
    fn round_trip() {
        for data in [&b""[..], b"a", b"ab", b"abc", b"\x00\xff\x10 picture"] {
            assert_eq!(decode(&encode(data)).unwrap(), data);
        }
        assert_eq!(encode(b"Man"), "TWFu");
    }
}

pub fn master_password() -> String {
    "unlockmybuddy".into()
}

pub fn value_text(unit: f32) -> String {
    let text = format!("{:.2}", unit * 100.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.to_string() }
}

pub fn stage_base(kind: Kind, stage: Pos2) -> [f32; 3] {
    let height = if kind == Kind::Blinder { 4.5 } else { 6.0 };
    [(stage.x - 0.5) * 12.0, height, (stage.y - 0.5) * 10.0]
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Typed {
    pub fixture_type: String,
    pub mode: String,
    pub footprint: u16,
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub parent: Option<u32>,
    #[serde(default)]
    pub cell: u16,
}

pub fn module_id(parent: u32, cell: u16) -> u32 {
    1_000_000 + parent * 1000 + cell as u32
}

fn half() -> f32 {
    0.5
}

/// A Filter: which attributes Store keeps and presets apply while it is active.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Filter {
    pub name: String,
    pub attributes: Vec<Attribute>,
}

/// A World: while it is active only its fixtures can be selected.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct World {
    pub name: String,
    pub fixtures: Vec<u32>,
}

/// A place of the LJTricks pool.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct LjTrick {
    pub name: String,
    pub trick: crate::effects::Trick,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PoolGroup {
    pub name: String,
    pub fixtures: Vec<u32>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum ShapeKind {
    Text(String),
    Line,
    Circle,
    Square,
    /// Drawn by hand: points from 0 to 1 inside the shape's box.
    Brush(Vec<Pos2>),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct StageShape {
    pub kind: ShapeKind,
    pub pos: Pos2,
    pub size: egui::Vec2,
    pub colour: [u8; 3],
    pub width: f32,
    /// Degrees, turning around the centre of the shape.
    #[serde(default)]
    pub rotation: f32,
}

/// Which data the 2D view draws the fixtures from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum LayoutLayer {
    /// The programmer and playbacks, before effects and masters.
    Value,
    /// What the console sends after effects, masters and park.
    #[default]
    Output,
    /// The raw DMX bytes going out.
    Dmx,
}

impl LayoutLayer {
    pub const ALL: [LayoutLayer; 3] = [LayoutLayer::Value, LayoutLayer::Output, LayoutLayer::Dmx];

    pub fn name(self) -> &'static str {
        match self {
            LayoutLayer::Value => "Value",
            LayoutLayer::Output => "Output",
            LayoutLayer::Dmx => "DMX",
        }
    }
}

/// What can be picked and moved while the 2D view is in Edit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum EditFilter {
    #[default]
    All,
    Fixtures,
    Pool,
    Decoration,
}

impl EditFilter {
    pub const ALL: [EditFilter; 4] = [EditFilter::All, EditFilter::Fixtures, EditFilter::Pool, EditFilter::Decoration];

    pub fn name(self) -> &'static str {
        match self {
            EditFilter::All => "Edit All",
            EditFilter::Fixtures => "Edit Fixt./Chan.",
            EditFilter::Pool => "Edit Pool Elements",
            EditFilter::Decoration => "Edit Decoration",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum FontSize {
    Small,
    #[default]
    Default,
    Large,
}

impl FontSize {
    pub const ALL: [FontSize; 3] = [FontSize::Small, FontSize::Default, FontSize::Large];

    pub fn name(self) -> &'static str {
        match self {
            FontSize::Small => "Small",
            FontSize::Default => "Default",
            FontSize::Large => "Large",
        }
    }

    /// The text height as a part of the element's height.
    pub fn part(self) -> f32 {
        match self {
            FontSize::Small => 0.15,
            FontSize::Default => 0.19,
            FontSize::Large => 0.25,
        }
    }
}

/// How a fixture of the 2D view looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Visualization {
    /// A box with its dimmer bar, its value and a color strip.
    Simple,
    /// The same box filled with its color at its dimmer.
    #[default]
    Filled,
    /// The symbol of its kind (or its Icons pool picture), the same size at any zoom.
    Symbol,
}

impl Visualization {
    pub const ALL: [Visualization; 3] = [Visualization::Simple, Visualization::Filled, Visualization::Symbol];

    pub fn name(self) -> &'static str {
        match self {
            Visualization::Simple => "Simple",
            Visualization::Filled => "Filled",
            Visualization::Symbol => "Symbol",
        }
    }
}

/// How the fixtures or the pool elements of a 2D view are drawn. Sizes are in meters.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ElementLook {
    pub size: [f32; 2],
    pub font: FontSize,
    pub show_id: bool,
    pub show_name: bool,
    pub show_type: bool,
    /// Fixtures only: the patch address.
    pub show_channel: bool,
    pub background: [u8; 3],
    pub border: [u8; 3],
    pub text: [u8; 3],
    pub dimmer_bar: bool,
    pub dimmer_value: bool,
    pub visualization: Visualization,
}

impl ElementLook {
    pub fn fixtures() -> Self {
        Self {
            size: [1.0, 1.0],
            font: FontSize::Default,
            show_id: true,
            show_name: false,
            show_type: false,
            show_channel: false,
            background: [0, 0, 0],
            border: [255, 255, 255],
            text: [255, 255, 255],
            dimmer_bar: true,
            dimmer_value: true,
            visualization: Visualization::Filled,
        }
    }

    pub fn pool() -> Self {
        Self {
            size: [1.0, 1.0],
            font: FontSize::Small,
            show_id: false,
            show_name: true,
            show_type: false,
            show_channel: false,
            background: [60, 60, 60],
            border: [90, 90, 90],
            text: [255, 255, 255],
            dimmer_bar: false,
            dimmer_value: false,
            visualization: Visualization::Simple,
        }
    }
}

impl Default for ElementLook {
    fn default() -> Self {
        Self::fixtures()
    }
}

/// Which buttons the title bar of a 2D view window shows.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleButtons {
    pub select_view: bool,
    pub setup: bool,
    pub zoom_fit: bool,
    pub mouse_mode: bool,
    pub fast_call: bool,
    pub edit_mode: bool,
    pub select_layer: bool,
}

impl Default for TitleButtons {
    fn default() -> Self {
        Self { select_view: true, setup: true, zoom_fit: true, mouse_mode: true, fast_call: true, edit_mode: true, select_layer: true }
    }
}

/// The options of a 2D view: how its elements look, its grid and its title bar.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutOptions {
    pub fixtures: ElementLook,
    pub pool: ElementLook,
    /// Grid lines every so many meters across and deep (0 draws none).
    pub grid: [f32; 2],
    /// Moves snap to so many meters across and deep (0 is free).
    pub snap: [f32; 2],
    /// Snap every move; without it moves are free unless Ctrl is held.
    pub snap_always: bool,
    pub background: [u8; 3],
    /// A yellow frame on the selected fixtures.
    pub marker: bool,
    /// A pool element runs on the first tap instead of selecting its fixtures first.
    pub fast_call: bool,
    pub layer: LayoutLayer,
    pub zoom_bar: bool,
    pub rulers: bool,
    pub edit_filter: EditFilter,
    pub title: TitleButtons,
    /// The Images pool picture drawn behind the stage (0 for none).
    pub background_image: u16,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            fixtures: ElementLook::fixtures(),
            pool: ElementLook::pool(),
            grid: [1.0, 1.0],
            snap: [0.5, 0.5],
            snap_always: false,
            background: [0, 0, 0],
            marker: true,
            fast_call: false,
            layer: LayoutLayer::Output,
            zoom_bar: false,
            rulers: false,
            edit_filter: EditFilter::All,
            title: TitleButtons::default(),
            background_image: 0,
        }
    }
}

/// A pool object (group, preset, effect…) placed on a 2D view: a button that runs it.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct ViewPoolItem {
    pub kind: crate::screens::PoolKind,
    pub number: u16,
    /// Its centre, 0 to 1 across the view like the fixtures.
    pub pos: Pos2,
}

impl Fixture {
    /// What a global preset keys its values on: the fixture type and mode (and cell), or the built-in kind.
    pub fn type_key(&self) -> String {
        match &self.typed {
            Some(typed) => format!("{} · {} · {}", typed.fixture_type, typed.mode, typed.cell),
            None => format!("{:?}", self.kind),
        }
    }

    pub fn channel(&self, channel: Channel) -> f32 {
        match channel {
            Channel::Dimmer => self.dimmer,
            Channel::Pan => self.pan,
            Channel::Tilt => self.tilt,
            Channel::Red => self.colour.rgb.r() as f32 / 255.0,
            Channel::Green => self.colour.rgb.g() as f32 / 255.0,
            Channel::Blue => self.colour.rgb.b() as f32 / 255.0,
            Channel::Shutter => self.shutter,
            Channel::Zoom => self.zoom,
            Channel::Focus => self.focus,
            Channel::Gobo => self.gobo,
            extra => self.extra.get(&extra).copied().unwrap_or(extra.rest()),
        }
    }

    pub fn has(&self, channel: Channel) -> bool {
        match &self.typed {
            Some(typed) => typed.channels.contains(&channel),
            None => channel.applies(self.kind),
        }
    }

    pub fn channel_list(&self) -> Vec<Channel> {
        match &self.typed {
            Some(typed) => typed.channels.clone(),
            None => self.kind.channels().to_vec(),
        }
    }

    pub fn footprint(&self) -> u16 {
        match &self.typed {
            Some(typed) if typed.parent.is_some() => 0,
            Some(typed) => typed.footprint,
            None => self.kind.footprint(),
        }
    }

    pub fn label(&self) -> String {
        match &self.typed {
            Some(Typed { parent: Some(parent), cell, .. }) => format!("{parent}.{cell}"),
            _ => self.id.to_string(),
        }
    }

    pub fn type_label(&self) -> String {
        match &self.typed {
            Some(typed) => typed.fixture_type.clone(),
            None => self.kind.label().to_string(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Value {
    All { dimmer: f32, pan: f32, tilt: f32, colour: Colour },
    Dimmer(f32),
    Position { pan: f32, tilt: f32 },
    Colour(Colour),
    Empty,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub value: Value,
    #[serde(default)]
    pub fixtures: Vec<u32>,
    #[serde(default)]
    pub values: BTreeMap<u32, Values>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common: Option<Values>,
    /// Global: the values for each fixture type (any fixture of that type takes them).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<String, Values>,
    /// Embedded: channels that take their value from another preset when applied, so they follow it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub embedded: BTreeMap<u32, BTreeMap<Channel, (Attribute, u16)>>,
}

impl Preset {
    pub fn universal(&self) -> bool {
        self.fixtures.is_empty()
    }

    /// S (selective: its own fixtures), G (global: fixture types) or U (universal: any fixture).
    pub fn scope(&self) -> &'static str {
        if self.common.is_some() || self.fixtures.is_empty() {
            "U"
        } else if !self.types.is_empty() {
            "G"
        } else {
            "S"
        }
    }
}

/// How Store makes a preset.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PresetMode {
    /// Selective with fixtures selected, universal from the programmer with none.
    #[default]
    Auto,
    Selective,
    Global,
    Universal,
}

impl PresetMode {
    pub const ALL: [PresetMode; 4] = [PresetMode::Auto, PresetMode::Selective, PresetMode::Global, PresetMode::Universal];

    pub fn name(self) -> &'static str {
        match self {
            PresetMode::Auto => "Auto",
            PresetMode::Selective => "Selective",
            PresetMode::Global => "Global",
            PresetMode::Universal => "Universal",
        }
    }
}

/// The Store options of a preset pool.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreOptions {
    pub mode: PresetMode,
    /// Values that came from another preset are stored as a link to it.
    pub embedded: bool,
    /// Attributes Store leaves out (the store filter).
    pub filter_out: Vec<Attribute>,
    /// After Store the programmer keeps the values, now linked to the new preset; off takes them out.
    pub keep_activation: bool,
}

impl Default for StoreOptions {
    fn default() -> Self {
        Self { mode: PresetMode::Auto, embedded: false, filter_out: Vec::new(), keep_activation: true }
    }
}

/// The channels a set of values holds.
fn channels_of(values: &Values) -> Vec<Channel> {
    Channel::ALL_CHANNELS.iter().copied().filter(|c| values.get(*c).is_some()).collect()
}

/// Only these channels of a set of values.
fn only(values: &Values, channels: &[Channel]) -> Values {
    let mut out = values.clone();
    for channel in Channel::ALL_CHANNELS {
        if !channels.contains(&channel) && !(matches!(channel, Channel::Pan | Channel::Tilt) && channels.iter().any(|c| matches!(c, Channel::Pan | Channel::Tilt))) && !(matches!(channel, Channel::Red | Channel::Green | Channel::Blue) && channels.iter().any(|c| matches!(c, Channel::Red | Channel::Green | Channel::Blue))) {
            out.clear(channel);
        }
    }
    out
}

pub const POOL_SIZE: u16 = 999;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool {
    pub attribute: Attribute,
    pub presets: BTreeMap<u16, Preset>,
    #[serde(default)]
    pub store: StoreOptions,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Line {
    pub colour: [u8; 3],
    pub width: f32,
    pub points: Vec<(f32, f32)>,
}

/// A Stage View: where every fixture sits in 3D, to bring it back later.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct StageLayout {
    pub name: String,
    pub places: BTreeMap<u32, Place>,
}

/// A master speed: the effects and executors linked to it run at its BPM.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct MasterSpeed {
    pub name: String,
    pub bpm: f32,
}

/// The top of a master speed fader.
pub const MASTER_BPM: f32 = 240.0;
/// Where a new master speed starts, and where Rate 1 takes it back.
pub const DEFAULT_BPM: f32 = 60.0;

pub fn default_masters() -> Vec<MasterSpeed> {
    (1..=5).map(|n| MasterSpeed { name: format!("Speed {n}"), bpm: DEFAULT_BPM }).collect()
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Drawing {
    pub lines: Vec<Line>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Show {
    pub name: String,
    pub groups: Vec<Group>,
    pub fixtures: Vec<Fixture>,
    #[serde(skip)]
    pub selection: Vec<u32>,
    pub pools: Vec<Pool>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub forms: Vec<CustomForm>,
    #[serde(default)]
    pub views: BTreeMap<u16, StageView>,
    /// The 2D view options new views start with (Save to Default in the options).
    #[serde(default)]
    pub layout_default: LayoutOptions,
    #[serde(default)]
    pub filters: BTreeMap<u16, Filter>,
    #[serde(default)]
    pub worlds: BTreeMap<u16, World>,
    #[serde(default)]
    pub tricks: BTreeMap<u16, LjTrick>,
    #[serde(default)]
    pub active_filter: Option<u16>,
    #[serde(default)]
    pub active_world: Option<u16>,
    #[serde(default)]
    pub active_trick: Option<u16>,
    #[serde(default)]
    pub timers: BTreeMap<u16, crate::extras::Timer>,
    #[serde(default)]
    pub agenda: BTreeMap<u16, crate::extras::AgendaItem>,
    #[serde(default)]
    pub profiles: BTreeMap<u16, crate::extras::Profile>,
    /// Fixtures and the DMX profile their dimmer goes out through.
    #[serde(default)]
    pub profile_links: BTreeMap<u32, u16>,
    #[serde(default)]
    pub images: BTreeMap<u16, crate::extras::ImageItem>,
    #[serde(default)]
    pub gels: BTreeMap<u16, crate::extras::Gel>,
    #[serde(default)]
    pub timecodes: BTreeMap<u16, crate::extras::TimecodeShow>,
    /// Remote Inputs Setup: MIDI, DMX and analog inputs and what they play.
    #[serde(default)]
    pub remote_inputs: Vec<crate::extras::RemoteInput>,
    /// Remote sources switched off in Remote Inputs Setup.
    #[serde(default)]
    pub remotes_off: Vec<crate::extras::RemoteSource>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub sequences: BTreeMap<u32, Sequence>,
    #[serde(default)]
    pub styles: BTreeMap<String, Drawing>,
    #[serde(default)]
    pub pool_groups: BTreeMap<u32, PoolGroup>,
    #[serde(default)]
    pub pool_colours: BTreeMap<String, [u8; 3]>,
    #[serde(default)]
    pub devices: crate::screens::DeviceGrids,
    #[serde(default)]
    pub types: Vec<crate::library::FixtureType>,
    #[serde(default)]
    pub exec_defaults: ExecDefaults,
    #[serde(default)]
    pub actions: BTreeMap<u16, ActionMacro>,
    #[serde(default)]
    pub window_defaults: BTreeMap<String, (u16, u16)>,
    #[serde(default)]
    pub locks: BTreeMap<String, Option<String>>,
    #[serde(default = "master_password")]
    pub master_password: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parked: BTreeMap<u32, Look>,
    #[serde(default)]
    pub stages: BTreeMap<u16, StageLayout>,
    /// The Icons pool.
    #[serde(default = "default_icons")]
    pub icons: BTreeMap<u16, Icon>,
    /// Which icon a fixture ("fixture/5") or a pool place ("groups/2", "preset4/1"…) shows.
    #[serde(default)]
    pub icon_links: BTreeMap<String, u16>,
    /// The Stage View the fixtures are placed by.
    #[serde(default)]
    pub stage: Option<u16>,
    #[serde(default = "default_masters")]
    pub masters: Vec<MasterSpeed>,
    /// Intensity master of each pool group (1 when missing). M. Groups and any executor
    /// the group is assigned to move the same level.
    #[serde(default)]
    pub group_levels: BTreeMap<u32, f32>,
    #[serde(skip)]
    pub programmer: BTreeMap<u32, Touched>,
    /// Values set with no fixture selected: they wait in the programmer and are
    /// stored as universal presets or cues.
    #[serde(skip)]
    pub universal: Values,
    #[serde(skip)]
    pub applied: BTreeMap<u32, BTreeMap<Channel, (Attribute, u16)>>,
    #[serde(skip)]
    pub highlight: bool,
    #[serde(skip)]
    pub fresh: bool,
    #[serde(skip)]
    pub blind: Option<(Vec<Fixture>, BTreeMap<u32, Touched>)>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ActionMacro {
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ExecDefaults {
    pub fader: Option<crate::playback::Executor>,
    pub button: Option<crate::playback::Executor>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Mark {
    #[default]
    Untouched,
    Active,
    Deactivated,
    Remove,
}

impl Mark {
    pub fn shown(self) -> bool {
        self == Mark::Active
    }

    pub fn stored(self) -> bool {
        matches!(self, Mark::Active | Mark::Deactivated)
    }
}

pub type Touched = BTreeMap<Channel, Mark>;

fn linked(channel: Channel) -> &'static [Channel] {
    match channel {
        Channel::Pan | Channel::Tilt => &[Channel::Pan, Channel::Tilt],
        Channel::Red | Channel::Green | Channel::Blue => &[Channel::Red, Channel::Green, Channel::Blue],
        Channel::Dimmer => &[Channel::Dimmer],
        Channel::Shutter => &[Channel::Shutter],
        Channel::Zoom => &[Channel::Zoom],
        Channel::Focus => &[Channel::Focus],
        Channel::Gobo => &[Channel::Gobo],
        Channel::ColourWheel => &[Channel::ColourWheel],
        Channel::White => &[Channel::White],
        Channel::GoboRotation => &[Channel::GoboRotation],
        Channel::Prism => &[Channel::Prism],
        Channel::PrismRotation => &[Channel::PrismRotation],
        Channel::Frost => &[Channel::Frost],
        Channel::Iris => &[Channel::Iris],
        Channel::Speed => &[Channel::Speed],
        Channel::Control => &[Channel::Control],
    }
}

fn blend(look: &mut Look, values: &Values, mode: FaderMode, level: f32) {
    let mix = |from: f32, to: f32| from + (to - from) * level;
    match mode {
        FaderMode::Crossfade => {
            if let Some(dimmer) = values.dimmer {
                look.dimmer = dimmer * level;
            }
            if level > 0.0 {
                look.pan = values.pan.unwrap_or(look.pan);
                look.tilt = values.tilt.unwrap_or(look.tilt);
                if let Some(colour) = &values.colour {
                    look.colour = colour.rgb;
                }
                look.shutter = values.shutter.unwrap_or(look.shutter);
                look.zoom = values.zoom.unwrap_or(look.zoom);
                look.focus = values.focus.unwrap_or(look.focus);
                look.gobo = values.gobo.unwrap_or(look.gobo);
                look.extra.extend(values.extra.iter().map(|(c, v)| (*c, *v)));
            }
        }
        FaderMode::Temp => {
            look.dimmer = values.dimmer.map_or(look.dimmer, |d| mix(look.dimmer, d));
            look.pan = values.pan.map_or(look.pan, |p| mix(look.pan, p));
            look.tilt = values.tilt.map_or(look.tilt, |t| mix(look.tilt, t));
            if let Some(colour) = &values.colour {
                let channel = |a: u8, b: u8| mix(a as f32, b as f32).round() as u8;
                let (a, b) = (look.colour, colour.rgb);
                look.colour = Color32::from_rgb(channel(a.r(), b.r()), channel(a.g(), b.g()), channel(a.b(), b.b()));
            }
            look.zoom = values.zoom.map_or(look.zoom, |z| mix(look.zoom, z));
            look.focus = values.focus.map_or(look.focus, |f| mix(look.focus, f));
            for (channel, value) in &values.extra {
                let from = look.extra.get(channel).copied().unwrap_or(channel.rest());
                look.extra.insert(*channel, mix(from, *value));
            }
            if level > 0.5 {
                look.shutter = values.shutter.unwrap_or(look.shutter);
                look.gobo = values.gobo.unwrap_or(look.gobo);
            }
        }
    }
}

pub fn preset_values(value: &Value, kind: Kind) -> Values {
    let spot = kind == Kind::Spot;
    match value {
        Value::All { dimmer, pan, tilt, colour } => {
            Values { dimmer: Some(*dimmer), pan: spot.then_some(*pan), tilt: spot.then_some(*tilt), colour: Some(colour.clone()), ..Default::default() }
        }
        Value::Dimmer(level) => Values { dimmer: Some(*level), ..Default::default() },
        Value::Position { pan, tilt } => Values { pan: spot.then_some(*pan), tilt: spot.then_some(*tilt), ..Default::default() },
        Value::Colour(colour) => Values { colour: Some(colour.clone()), ..Default::default() },
        Value::Empty => Values::default(),
    }
}

fn typed_value(channel: &crate::library::TypeChannel, look: Option<&Look>) -> u16 {
    let wide = |byte: u16| byte << 8;
    let Some(look) = look else { return wide(channel.default) };
    let Some(mapped) = crate::library::channel_of(&channel.attribute) else { return wide(channel.default) };
    let unit = match mapped {
        Channel::Dimmer => look.dimmer,
        Channel::Pan => look.pan,
        Channel::Tilt => look.tilt,
        Channel::Red => look.colour.r() as f32 / 255.0,
        Channel::Green => look.colour.g() as f32 / 255.0,
        Channel::Blue => look.colour.b() as f32 / 255.0,
        Channel::Shutter if look.shutter <= 0.0 => {
            return channel.ranges.iter().find(|r| r.kind == "open").map_or(wide(channel.default), |r| wide(r.from));
        }
        Channel::Shutter => look.shutter,
        Channel::Zoom => look.zoom,
        Channel::Focus => look.focus,
        Channel::Gobo => look.gobo,
        other => look.channel(other),
    };
    (unit.clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn fixture_values(f: &Fixture, keep: impl Fn(Channel) -> bool) -> Values {
    let on = |channel: Channel| f.has(channel) && keep(channel);
    Values {
        dimmer: on(Channel::Dimmer).then_some(f.dimmer),
        pan: on(Channel::Pan).then_some(f.pan),
        tilt: on(Channel::Tilt).then_some(f.tilt),
        colour: on(Channel::Red).then(|| f.colour.clone()),
        shutter: on(Channel::Shutter).then_some(f.shutter),
        zoom: on(Channel::Zoom).then_some(f.zoom),
        focus: on(Channel::Focus).then_some(f.focus),
        gobo: on(Channel::Gobo).then_some(f.gobo),
        extra: Channel::EXTRA.iter().filter(|c| on(**c)).map(|c| (*c, f.channel(*c))).collect(),
    }
}

fn set_values(f: &mut Fixture, values: &Values) -> Vec<Channel> {
    let mut set = Vec::new();
    let spot = f.has(Channel::Pan);
    if let Some(level) = values.dimmer {
        f.dimmer = level;
        set.push(Channel::Dimmer);
    }
    if spot && (values.pan.is_some() || values.tilt.is_some()) {
        f.pan = values.pan.unwrap_or(f.pan);
        f.tilt = values.tilt.unwrap_or(f.tilt);
        set.extend([Channel::Pan, Channel::Tilt]);
    }
    if let Some(colour) = values.colour.as_ref().filter(|_| f.has(Channel::Red)) {
        f.colour = colour.clone();
        set.extend([Channel::Red, Channel::Green, Channel::Blue]);
    }
    let present = f.channel_list();
    for (channel, value, slot) in [
        (Channel::Shutter, values.shutter, &mut f.shutter),
        (Channel::Zoom, values.zoom, &mut f.zoom),
        (Channel::Focus, values.focus, &mut f.focus),
        (Channel::Gobo, values.gobo, &mut f.gobo),
    ] {
        if let Some(value) = value.filter(|_| present.contains(&channel)) {
            *slot = value;
            set.push(channel);
        }
    }
    for (channel, value) in values.extra.iter().filter(|(c, _)| present.contains(c)) {
        f.extra.insert(*channel, *value);
        set.push(*channel);
    }
    set
}

fn programmer_values(fixtures: &[Fixture], touched: &BTreeMap<u32, Touched>, output: bool) -> BTreeMap<u32, Values> {
    fixtures
        .iter()
        .filter_map(|f| {
            let t = touched.get(&f.id)?;
            let values = fixture_values(f, |channel| {
                let mark = t.get(&channel).copied().unwrap_or_default();
                if output { mark.shown() } else { mark.stored() }
            });
            (!values.is_empty()).then_some((f.id, values))
        })
        .collect()
}

pub const DRAFT: u32 = 0;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub time: String,
    pub command: String,
    pub result: String,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Camera {
    pub zoom: f32,
    pub center: Pos2,
}

impl Default for Camera {
    fn default() -> Self {
        Self { zoom: 1.0, center: pos2(0.5, 0.5) }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct StageView {
    pub name: String,
    pub camera: Camera,
    #[serde(default)]
    pub fixtures: BTreeMap<u32, Pos2>,
    #[serde(default)]
    pub shapes: Vec<StageShape>,
    #[serde(default)]
    pub pool_items: Vec<ViewPoolItem>,
    #[serde(default)]
    pub options: LayoutOptions,
}

impl StageView {
    pub fn empty(name: String) -> Self {
        Self { name, camera: Camera::default(), fixtures: BTreeMap::new(), shapes: Vec::new(), pool_items: Vec::new(), options: LayoutOptions::default() }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Look {
    pub id: u32,
    pub kind: Kind,
    pub dimmer: f32,
    pub pan: f32,
    pub tilt: f32,
    pub colour: Color32,
    pub zoom: f32,
    pub shutter: f32,
    pub focus: f32,
    pub gobo: f32,
    pub stage: Pos2,
    pub extra: BTreeMap<Channel, f32>,
    pub place: Place,
}

impl Look {
    pub fn channel(&self, channel: Channel) -> f32 {
        self.extra.get(&channel).copied().unwrap_or(channel.rest())
    }
}

pub const TRUSSES: [(&str, f32); 3] = [("BACK TRUSS", 0.22), ("MID TRUSS", 0.52), ("FRONT TRUSS", 0.82)];

impl Show {
    pub fn demo() -> Self {
        let mut fixtures = Vec::new();
        let mut patch = Patch::new(1, 1);
        let mut add = |id: u32, group: u32, name: String, kind: Kind, dimmer: f32, colour: Colour, stage: Pos2| {
            fixtures.push(Fixture { id, name, kind, group, patch: Some(patch), dimmer, pan: 0.5, tilt: 0.5, colour, stage, shutter: 0.0, zoom: 0.5, focus: 0.5, gobo: 0.0, extra: BTreeMap::new(), typed: None, place: Place::default() });
            patch = patch.next(kind.footprint(), kind.footprint());
        };
        for i in 0..8u32 {
            let x = 0.14 + i as f32 * 0.103;
            add(i + 1, 1, format!("Spot {}", i + 1), Kind::Spot, 0.8, colour("Amber", 255, 176, 0), pos2(x, TRUSSES[0].1));
        }
        for (i, x) in [0.2, 0.38, 0.62, 0.8].into_iter().enumerate() {
            let side = if i < 2 { "L" } else { "R" };
            let name = format!("Wash {side}{}", i % 2 + 1);
            add(11 + i as u32, 2, name, Kind::Wash, 1.0, colour("Sky", 92, 203, 255), pos2(x, TRUSSES[1].1));
        }
        for (i, x) in [0.3, 0.45, 0.55, 0.7].into_iter().enumerate() {
            add(21 + i as u32, 3, format!("Blinder {}", i + 1), Kind::Blinder, 0.0, colour("Warm", 255, 222, 170), pos2(x, TRUSSES[2].1));
        }
        let groups: Vec<Group> = ["Spots", "Washes", "Blinders"].iter().enumerate().map(|(i, name)| Group { id: i as u32 + 1, name: (*name).into() }).collect();

        let all: Vec<u32> = fixtures.iter().map(|f| f.id).collect();
        let spots: Vec<u32> = fixtures.iter().filter(|f| f.kind == Kind::Spot).map(|f| f.id).collect();
        let mut pools: Vec<Pool> = Attribute::ALL.iter().map(|&attribute| Pool { attribute, presets: BTreeMap::new(), store: StoreOptions::default() }).collect();
        let mut fill = |attribute: Attribute, presets: Vec<Preset>| {
            let pool = pools.iter_mut().find(|pool| pool.attribute == attribute).unwrap();
            for (i, preset) in presets.into_iter().enumerate() {
                pool.presets.insert(i as u16 + 1, preset);
            }
        };
        fill(
            Attribute::Dimmer,
            [("Out", 0.0), ("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("Full", 1.0)]
                .map(|(name, level)| Preset { name: name.into(), value: Value::Dimmer(level), fixtures: all.clone(), values: BTreeMap::new(), common: None, types: BTreeMap::new(), embedded: BTreeMap::new() })
                .into(),
        );
        fill(
            Attribute::Position,
            [("Home", 0.5, 0.5), ("Center", 0.5, 0.3), ("Singer", 0.45, 0.62), ("Drums", 0.5, 0.75), ("Crowd", 0.5, 0.1), ("Fan out", 0.2, 0.4)]
                .map(|(name, pan, tilt)| Preset { name: name.into(), value: Value::Position { pan, tilt }, fixtures: spots.clone(), values: BTreeMap::new(), common: None, types: BTreeMap::new(), embedded: BTreeMap::new() })
                .into(),
        );
        fill(
            Attribute::Colour,
            [
                colour("White", 255, 255, 255),
                colour("Red", 255, 64, 64),
                colour("Amber", 255, 176, 0),
                colour("Yellow", 255, 230, 80),
                colour("Green", 40, 220, 120),
                colour("Teal", 30, 214, 174),
                colour("Sky", 92, 203, 255),
                colour("Blue", 64, 110, 255),
                colour("Purple", 179, 136, 255),
                colour("Magenta", 255, 70, 200),
                colour("Pink", 255, 150, 200),
                colour("Warm", 255, 222, 170),
            ]
            .map(|c| Preset { name: c.name.clone(), value: Value::Colour(c), fixtures: all.clone(), values: BTreeMap::new(), common: None, types: BTreeMap::new(), embedded: BTreeMap::new() })
            .into(),
        );

        let mut full = StageView::empty("Full stage".into());
        full.fixtures = fixtures.iter().map(|f| (f.id, f.stage)).collect();
        for (label, y) in TRUSSES {
            full.shapes.push(StageShape { kind: ShapeKind::Line, pos: pos2(0.08, y), size: egui::vec2(0.84, 0.0), colour: [90, 90, 90], width: 6.0, rotation: 0.0 });
            full.shapes.push(StageShape { kind: ShapeKind::Text(label.into()), pos: pos2(0.02, y - 0.06), size: egui::vec2(0.0, 0.03), colour: [140, 140, 140], width: 1.0, rotation: 0.0 });
        }
        let views = BTreeMap::from([(1, full)]);
        let pool_groups: BTreeMap<u32, PoolGroup> = groups
            .iter()
            .map(|g: &Group| (g.id, PoolGroup { name: g.name.clone(), fixtures: fixtures.iter().filter(|f| f.group == g.id).map(|f| f.id).collect() }))
            .collect();
        let mut show = Self {
            name: "Demo".into(),
            groups,
            fixtures,
            selection: Vec::new(),
            pools,
            effects: Vec::new(),
            forms: Vec::new(),
            views,
            history: Vec::new(),
            sequences: BTreeMap::new(),
            styles: BTreeMap::new(),
            pool_groups,
            pool_colours: BTreeMap::new(),
            devices: Default::default(),
            types: Vec::new(),
            exec_defaults: ExecDefaults::default(),
            actions: BTreeMap::new(),
            window_defaults: BTreeMap::new(),
            locks: BTreeMap::new(),
            master_password: master_password(),
            parked: BTreeMap::new(),
            layout_default: LayoutOptions::default(),
            filters: BTreeMap::new(),
            worlds: BTreeMap::new(),
            tricks: BTreeMap::new(),
            active_filter: None,
            active_world: None,
            active_trick: None,
            timers: BTreeMap::new(),
            agenda: BTreeMap::new(),
            profiles: BTreeMap::new(),
            profile_links: BTreeMap::new(),
            images: BTreeMap::new(),
            gels: BTreeMap::new(),
            timecodes: BTreeMap::new(),
            remote_inputs: Vec::new(),
            remotes_off: Vec::new(),
            stages: BTreeMap::new(),
            icons: default_icons(),
            icon_links: BTreeMap::new(),
            stage: None,
            masters: default_masters(),
            group_levels: BTreeMap::new(),
            programmer: BTreeMap::new(),
            universal: Values::default(),
            applied: BTreeMap::new(),
            highlight: false,
            fresh: false,
            blind: None,
        };
        for fixture in &show.fixtures {
            show.programmer.insert(fixture.id, BTreeMap::from([(Channel::Dimmer, Mark::Active), (Channel::Red, Mark::Active), (Channel::Green, Mark::Active), (Channel::Blue, Mark::Active)]));
        }
        show.normalize();
        show
    }

    pub fn empty(name: &str) -> Self {
        let mut show = Show::demo();
        show.name = name.into();
        show.groups.clear();
        show.fixtures.clear();
        show.programmer.clear();
        show.pool_groups.clear();
        show.views.clear();
        for pool in &mut show.pools {
            pool.presets.clear();
        }
        show.views.retain(|&n, _| n == 1);
        show.stages.clear();
        show.ensure_layouts();
        show
    }

    pub fn normalize(&mut self) {
        for attribute in Attribute::ALL {
            if !self.pools.iter().any(|p| p.attribute == attribute) {
                self.pools.push(Pool { attribute, presets: BTreeMap::new(), store: StoreOptions::default() });
            }
        }
        self.pools.sort_by_key(|p| p.attribute.index());
        self.effects.retain(|e| e.id != DRAFT);
        for fixture in self.fixtures.iter_mut().filter(|f| !f.place.absolute) {
            let base = stage_base(fixture.kind, fixture.stage);
            fixture.place.offset = [base[0] + fixture.place.offset[0], base[1] + fixture.place.offset[1], base[2] + fixture.place.offset[2]];
            fixture.place.absolute = true;
        }
        let kinds: BTreeMap<u32, Kind> = self.fixtures.iter().map(|f| (f.id, f.kind)).collect();
        for preset in self.pools.iter_mut().flat_map(|p| p.presets.values_mut()) {
            if preset.values.is_empty() && preset.types.is_empty() && preset.common.is_none() {
                preset.values = preset.fixtures.iter().filter_map(|id| kinds.get(id).map(|kind| (*id, preset_values(&preset.value, *kind)))).filter(|(_, v)| !v.is_empty()).collect();
            }
        }
        self.ensure_layouts();
        if let Some(number) = self.active_stage() {
            self.recall_stage(number);
        }
    }

    /// There is always at least one 2D View and one Stage View.
    pub fn ensure_layouts(&mut self) {
        if self.views.is_empty() {
            let mut view = StageView::empty("View 1".into());
            view.fixtures = self.fixtures.iter().filter(|f| f.typed.as_ref().is_none_or(|t| t.parent.is_none())).map(|f| (f.id, f.stage)).collect();
            self.views.insert(1, view);
        }
        if self.stages.is_empty() {
            // Old shows kept the place on the fixture: it moves to Stage View 1.
            let places = self.fixtures.iter().map(|f| (f.id, f.place)).collect();
            self.stages.insert(1, StageLayout { name: "Stage 1".into(), places });
        }
    }

    /// The active Stage View: the one chosen, or the first.
    pub fn active_stage(&self) -> Option<u16> {
        self.stage.filter(|n| self.stages.contains_key(n)).or_else(|| self.stages.keys().next().copied())
    }

    /// Whether fixture `id` (or the fixture it is a module of) is in Stage View `number`.
    pub fn in_stage(&self, number: u16, id: u32) -> bool {
        let Some(stage) = self.stages.get(&number) else { return false };
        stage.places.contains_key(&id) || self.fixture(id).and_then(|f| f.typed.as_ref()).and_then(|t| t.parent).is_some_and(|p| stage.places.contains_key(&p))
    }

    /// `ids` with the modules of the fixtures among them.
    fn with_modules(&self, ids: &[u32]) -> Vec<u32> {
        self.fixtures.iter().filter(|f| ids.contains(&f.id) || f.typed.as_ref().and_then(|t| t.parent).is_some_and(|p| ids.contains(&p))).map(|f| f.id).collect()
    }

    pub fn fixture(&self, id: u32) -> Option<&Fixture> {
        self.fixtures.iter().find(|f| f.id == id)
    }

    fn fixture_mut(&mut self, id: u32) -> Option<&mut Fixture> {
        self.fixtures.iter_mut().find(|f| f.id == id)
    }

    pub fn group_fixtures(&self, group: u32) -> impl Iterator<Item = &Fixture> {
        self.fixtures.iter().filter(move |f| f.group == group)
    }

    pub fn add_group(&mut self, name: &str) -> u32 {
        let id = self.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        self.groups.push(Group { id, name: name.into() });
        id
    }

    pub fn rename_group(&mut self, id: u32, name: &str) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
            group.name = name.into();
        }
    }

    pub fn remove_group(&mut self, id: u32) {
        self.groups.retain(|g| g.id != id);
        let removed: Vec<u32> = self.group_fixtures(id).map(|f| f.id).collect();
        for fixture in removed {
            self.remove_fixture(fixture);
        }
    }

    pub fn remove_fixture(&mut self, id: u32) {
        self.fixtures.retain(|f| f.id != id && f.typed.as_ref().is_none_or(|t| t.parent != Some(id)));
        self.selection.retain(|&s| s != id);
    }

    pub fn next_free_id(&self, count: u32) -> u32 {
        let mut id = 1;
        while (id..id + count).any(|candidate| self.fixture(candidate).is_some()) {
            id += 1;
        }
        id
    }

    pub fn patch_conflict(&self, patch: Patch, footprint: u16, ignore: Option<u32>) -> Option<u32> {
        let end = patch.last(footprint);
        self.fixtures
            .iter()
            .filter(|f| Some(f.id) != ignore)
            .find(|f| f.patch.is_some_and(|p| p.universe == patch.universe && p.address <= end && patch.address <= p.last(f.footprint())))
            .map(|f| f.id)
    }

    pub fn next_free_patch(&self, footprint: u16) -> Patch {
        self.next_free_patch_for(footprint, None)
    }

    pub fn next_free_patch_for(&self, footprint: u16, ignore: Option<u32>) -> Patch {
        let mut patch = Patch::new(1, 1);
        while let Some(id) = self.patch_conflict(patch, footprint, ignore) {
            let blocker = self.fixture(id).unwrap();
            let end = blocker.patch.unwrap().last(blocker.footprint());
            patch = Patch::new(patch.universe, end).next(1, footprint);
        }
        patch
    }

    pub fn import_type(&mut self, fixture: crate::library::FixtureType) -> bool {
        let key = fixture.key();
        let replaced = self.types.iter().position(|t| t.key() == key);
        match replaced {
            Some(index) => self.types[index] = fixture,
            None => self.types.push(fixture),
        }
        replaced.is_none()
    }

    pub fn add_typed_fixtures(&mut self, group: u32, key: &str, mode: &str, count: u32, first_id: u32, first_patch: Option<Patch>) -> Result<Vec<u32>, String> {
        let fixture_type = self.types.iter().find(|t| t.key() == key).cloned().ok_or("Unknown fixture type")?;
        let mode = fixture_type.modes.iter().find(|m| m.name == mode).cloned().ok_or("Unknown mode")?;
        if count == 0 {
            return Err("Quantity must be at least 1".into());
        }
        if first_id == 0 || first_id + count > 1_000_000 {
            return Err("IDs go from 1 to 999999".into());
        }
        let footprint = mode.footprint();
        let cells = mode.cells();
        let mut planned = Vec::new();
        let mut patch = first_patch;
        for i in 0..count {
            let id = first_id + i;
            if self.fixture(id).is_some() {
                return Err(format!("ID {id} is already used"));
            }
            if let Some(p) = patch {
                if !p.fits(footprint) {
                    return Err(format!("{} does not fit {footprint} channels", p.label()));
                }
                if let Some(other) = self.patch_conflict(p, footprint, None) {
                    return Err(format!("{} overlaps fixture {other}", p.label()));
                }
            }
            planned.push((id, patch));
            patch = patch.map(|p| p.next(footprint, footprint));
        }
        let kind = fixture_type.base_kind();
        let existing = self.fixtures.len();
        for (i, &(id, patch)) in planned.iter().enumerate() {
            let slot = existing + i;
            let stage = pos2(0.06 + (slot % 12) as f32 * 0.08, 0.93 - ((slot / 12) % 3) as f32 * 0.04);
            for cell in 0..=cells {
                let typed = Typed { fixture_type: key.to_string(), mode: mode.name.clone(), footprint, channels: mode.channels_for(cell), parent: (cell > 0).then_some(id), cell };
                let (fixture_id, name) = if cell == 0 { (id, format!("{} {id}", fixture_type.short())) } else { (module_id(id, cell), format!("{} {id}.{cell}", fixture_type.short())) };
                self.fixtures.push(Fixture {
                    id: fixture_id,
                    name,
                    kind,
                    group,
                    patch: if cell == 0 { patch } else { None },
                    dimmer: 0.0,
                    pan: 0.5,
                    tilt: 0.5,
                    colour: colour("White", 255, 255, 255),
                    stage: stage + vec2(cell as f32 * 0.012, 0.0),
                    shutter: 0.0,
                    zoom: 0.5,
                    focus: 0.5,
                    gobo: 0.0,
                    extra: BTreeMap::new(),
                    typed: Some(typed),
                    place: Place::ORIGIN,
                });
            }
        }
        Ok(planned.into_iter().map(|(id, _)| id).collect())
    }

    pub fn add_fixtures(&mut self, group: u32, kind: Kind, count: u32, first_id: u32, first_patch: Option<Patch>) -> Result<Vec<u32>, String> {
        if count == 0 {
            return Err("Quantity must be at least 1".into());
        }
        if first_id == 0 {
            return Err("IDs start at 1".into());
        }
        let footprint = kind.footprint();
        let mut planned = Vec::new();
        let mut patch = first_patch;
        for i in 0..count {
            let id = first_id + i;
            if self.fixture(id).is_some() {
                return Err(format!("ID {id} is already used"));
            }
            if let Some(p) = patch {
                if !p.fits(footprint) {
                    return Err(format!("{} does not fit {footprint} channels", p.label()));
                }
                if let Some(other) = self.patch_conflict(p, footprint, None) {
                    return Err(format!("{} overlaps fixture {other}", p.label()));
                }
            }
            planned.push((id, patch));
            patch = patch.map(|p| p.next(footprint, footprint));
        }
        let existing = self.fixtures.len();
        for (i, &(id, patch)) in planned.iter().enumerate() {
            let slot = existing + i;
            let stage = pos2(0.06 + (slot % 12) as f32 * 0.08, 0.93 - ((slot / 12) % 3) as f32 * 0.04);
            self.fixtures.push(Fixture {
                id,
                name: format!("{} {id}", kind.short()),
                kind,
                group,
                patch,
                dimmer: 0.0,
                pan: 0.5,
                tilt: 0.5,
                colour: colour("White", 255, 255, 255),
                stage,
                shutter: 0.0,
                zoom: 0.5,
                focus: 0.5,
                gobo: 0.0,
                extra: BTreeMap::new(),
                typed: None,
                place: Place::ORIGIN,
            });
        }
        Ok(planned.into_iter().map(|(id, _)| id).collect())
    }

    pub fn set_fixture_id(&mut self, id: u32, new_id: u32) -> Result<(), String> {
        if new_id == 0 {
            return Err("IDs start at 1".into());
        }
        if new_id != id && self.fixture(new_id).is_some() {
            return Err(format!("ID {new_id} is already used"));
        }
        let fixture = self.fixture_mut(id).ok_or("Unknown fixture")?;
        fixture.id = new_id;
        for module in self.fixtures.iter_mut().filter(|f| f.typed.as_ref().is_some_and(|t| t.parent == Some(id))) {
            let typed = module.typed.as_mut().unwrap();
            typed.parent = Some(new_id);
            module.id = module_id(new_id, typed.cell);
        }
        for selected in &mut self.selection {
            if *selected == id {
                *selected = new_id;
            }
        }
        Ok(())
    }

    pub fn set_fixture_patch(&mut self, id: u32, patch: Option<Patch>) -> Result<(), String> {
        let footprint = self.fixture(id).ok_or("Unknown fixture")?.footprint();
        if let Some(p) = patch {
            if !p.fits(footprint) {
                return Err(format!("{} does not fit {footprint} channels", p.label()));
            }
            if let Some(other) = self.patch_conflict(p, footprint, Some(id)) {
                return Err(format!("{} overlaps fixture {other}", p.label()));
            }
        }
        self.fixture_mut(id).unwrap().patch = patch;
        Ok(())
    }

    pub fn set_fixture_name(&mut self, id: u32, name: &str) {
        if let Some(fixture) = self.fixture_mut(id) {
            fixture.name = name.into();
        }
    }

    pub fn universes(&self) -> Vec<u16> {
        let mut universes: Vec<u16> = self.fixtures.iter().filter_map(|f| f.patch.map(|p| p.universe)).collect();
        universes.sort_unstable();
        universes.dedup();
        universes
    }

    pub fn is_selected(&self, id: u32) -> bool {
        self.selection.contains(&id)
    }

    pub fn reselect(&mut self) {
        if self.fresh {
            self.selection.clear();
            self.fresh = false;
        }
    }

    /// Whether a fixture is in the active World (every fixture is when none is active). Cells go with their fixture.
    pub fn in_world(&self, id: u32) -> bool {
        let Some(world) = self.active_world.and_then(|n| self.worlds.get(&n)) else { return true };
        let parent = self.fixture(id).and_then(|f| f.typed.as_ref()).and_then(|t| t.parent);
        world.fixtures.contains(&id) || parent.is_some_and(|p| world.fixtures.contains(&p))
    }

    /// Whether the active Filter lets this channel through (every channel when none is active).
    pub fn allows(&self, channel: Channel) -> bool {
        self.active_filter.and_then(|n| self.filters.get(&n)).is_none_or(|f| f.attributes.contains(&channel.group()))
    }

    /// The values without the channels the active Filter keeps out.
    pub fn filtered(&self, values: &Values) -> Values {
        let mut out = values.clone();
        for channel in Channel::ALL_CHANNELS {
            if !self.allows(channel) {
                out.clear(channel);
            }
        }
        out
    }

    /// The active LJTrick (nothing changes when none is active).
    pub fn trick(&self) -> crate::effects::Trick {
        self.active_trick.and_then(|n| self.tricks.get(&n)).map(|t| t.trick).unwrap_or_default()
    }

    pub fn toggle(&mut self, id: u32) {
        if !self.in_world(id) {
            return;
        }
        self.reselect();
        if let Some(index) = self.selection.iter().position(|&selected| selected == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    pub fn select(&mut self, ids: &[u32]) -> usize {
        self.fresh = false;
        self.selection = ids.iter().copied().filter(|id| self.fixtures.iter().any(|f| f.id == *id) && self.in_world(*id)).collect();
        self.selection.len()
    }

    fn selected_mut(&mut self) -> impl Iterator<Item = &mut Fixture> {
        let selection = &self.selection;
        self.fixtures.iter_mut().filter(move |f| selection.contains(&f.id))
    }

    pub fn selected_dimmer(&self) -> Option<f32> {
        let levels: Vec<f32> = self.fixtures.iter().filter(|f| self.is_selected(f.id)).map(|f| f.dimmer).collect();
        (!levels.is_empty()).then(|| levels.iter().sum::<f32>() / levels.len() as f32)
    }

    pub fn set_dimmer(&mut self, level: f32) -> usize {
        self.set_channel(Channel::Dimmer, level)
    }

    pub fn selected_value(&self, channel: Channel) -> Option<f32> {
        let values: Vec<f32> = self.fixtures.iter().filter(|f| self.is_selected(f.id) && f.has(channel)).map(|f| f.channel(channel)).collect();
        (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
    }

    pub fn set_channel(&mut self, channel: Channel, level: f32) -> usize {
        self.change_channel(channel, |_| level)
    }

    pub fn set_fixture_channel(&mut self, id: u32, channel: Channel, level: f32) {
        let saved = std::mem::replace(&mut self.selection, vec![id]);
        let fresh = self.fresh;
        self.change_channel(channel, |_| level);
        self.selection = saved;
        self.fresh = fresh;
    }

    pub fn dmx_owner(&self, universe: u16, address: u16) -> Option<(u32, Channel, bool)> {
        for fixture in &self.fixtures {
            let Some(patch) = fixture.patch.filter(|p| p.universe == universe && p.address <= address) else { continue };
            let offset = address - patch.address;
            if let Some(typed) = &fixture.typed {
                let Some(mode) = self.types.iter().find(|t| t.key() == typed.fixture_type).and_then(|t| t.modes.iter().find(|m| m.name == typed.mode)) else { continue };
                for channel in &mode.channels {
                    if let Some(at) = channel.offsets.iter().position(|o| *o == offset + 1) {
                        let id = if channel.cell == 0 { fixture.id } else { module_id(fixture.id, channel.cell) };
                        return crate::library::channel_of(&channel.attribute).map(|c| (id, c, at > 0));
                    }
                }
                continue;
            }
            let layout: &[(Channel, bool)] = match fixture.kind {
                Kind::Spot => &[
                    (Channel::Dimmer, false),
                    (Channel::Pan, false),
                    (Channel::Pan, true),
                    (Channel::Tilt, false),
                    (Channel::Tilt, true),
                    (Channel::Red, false),
                    (Channel::Green, false),
                    (Channel::Blue, false),
                    (Channel::Shutter, false),
                    (Channel::Zoom, false),
                    (Channel::Focus, false),
                    (Channel::Gobo, false),
                    (Channel::ColourWheel, false),
                    (Channel::Prism, false),
                    (Channel::PrismRotation, false),
                    (Channel::Frost, false),
                ],
                Kind::Wash => &[
                    (Channel::Dimmer, false),
                    (Channel::Red, false),
                    (Channel::Green, false),
                    (Channel::Blue, false),
                    (Channel::Shutter, false),
                    (Channel::Zoom, false),
                    (Channel::White, false),
                    (Channel::Control, false),
                ],
                Kind::Blinder => &[(Channel::Dimmer, false)],
            };
            if let Some((channel, fine)) = layout.get(offset as usize) {
                return Some((fixture.id, *channel, *fine));
            }
        }
        None
    }

    pub fn nudge_channel(&mut self, channel: Channel, delta: f32) -> usize {
        self.change_channel(channel, |value| value + delta)
    }

    fn change_channel(&mut self, channel: Channel, change: impl Fn(f32) -> f32) -> usize {
        let changed: Vec<u32> = self
            .selected_mut()
            .filter(|f| f.has(channel))
            .map(|f| {
                let level = change(f.channel(channel)).clamp(0.0, 1.0);
                let byte = (level * 255.0).round() as u8;
                let rgb = f.colour.rgb;
                match channel {
                    Channel::Dimmer => f.dimmer = level,
                    Channel::Pan => f.pan = level,
                    Channel::Tilt => f.tilt = level,
                    Channel::Red => f.colour = Colour { name: "Mixed".into(), rgb: Color32::from_rgb(byte, rgb.g(), rgb.b()) },
                    Channel::Green => f.colour = Colour { name: "Mixed".into(), rgb: Color32::from_rgb(rgb.r(), byte, rgb.b()) },
                    Channel::Blue => f.colour = Colour { name: "Mixed".into(), rgb: Color32::from_rgb(rgb.r(), rgb.g(), byte) },
                    Channel::Shutter => f.shutter = level,
                    Channel::Zoom => f.zoom = level,
                    Channel::Focus => f.focus = level,
                    Channel::Gobo => f.gobo = level,
                    extra => {
                        f.extra.insert(extra, level);
                    }
                }
                f.id
            })
            .collect();
        for id in &changed {
            let touched = self.programmer.entry(*id).or_default();
            for linked in linked(channel) {
                touched.insert(*linked, Mark::Active);
                if let Some(applied) = self.applied.get_mut(id) {
                    applied.remove(linked);
                }
            }
        }
        self.fresh |= !changed.is_empty();
        changed.len()
    }

    fn touch(&mut self, id: u32, dimmer: bool, position: bool, colour: bool) {
        let touched = self.programmer.entry(id).or_default();
        let channels = [(dimmer, Channel::Dimmer), (position, Channel::Pan), (colour, Channel::Red)];
        for (on, channel) in channels {
            if on {
                for linked in linked(channel) {
                    touched.insert(*linked, Mark::Active);
                }
            }
        }
    }

    pub fn programmer_values(&self) -> BTreeMap<u32, Values> {
        programmer_values(&self.fixtures, &self.programmer, false)
    }

    pub fn mark(&self, id: u32, channel: Channel) -> Mark {
        self.programmer.get(&id).and_then(|t| t.get(&channel)).copied().unwrap_or_default()
    }

    pub fn set_mark(&mut self, channel: Channel, mark: Mark) -> usize {
        let ids: Vec<u32> = self.fixtures.iter().filter(|f| self.selection.contains(&f.id) && f.has(channel)).map(|f| f.id).collect();
        for id in &ids {
            let touched = self.programmer.entry(*id).or_default();
            for linked in linked(channel) {
                if mark == Mark::Untouched {
                    touched.remove(linked);
                    if let Some(applied) = self.applied.get_mut(id) {
                        applied.remove(linked);
                    }
                } else {
                    touched.insert(*linked, mark);
                }
            }
        }
        self.programmer.retain(|_, t| !t.is_empty());
        ids.len()
    }

    pub fn release(&mut self, channel: Channel) -> usize {
        let default = channel.rest();
        let count = linked(channel).iter().map(|c| self.set_channel(*c, default)).max().unwrap_or(0);
        if matches!(channel, Channel::Red | Channel::Green | Channel::Blue) {
            for fixture in self.fixtures.iter_mut().filter(|f| self.selection.contains(&f.id)) {
                fixture.colour = Colour { name: "White".into(), rgb: Color32::WHITE };
            }
        }
        count
    }

    pub fn removals(&self) -> Vec<(u32, Channel)> {
        self.programmer.iter().flat_map(|(id, t)| t.iter().filter(|(_, m)| **m == Mark::Remove).map(move |(c, _)| (*id, *c))).collect()
    }

    pub fn clear_programmer(&mut self) {
        self.programmer.clear();
        self.universal = Values::default();
        self.applied.clear();
        self.effects.retain(|e| e.id != DRAFT);
    }

    pub fn set_blind(&mut self, on: bool) {
        self.blind = on.then(|| (self.fixtures.clone(), self.programmer.clone()));
    }

    pub fn new_sequence(&mut self, name: Option<String>) -> u32 {
        let id = self.sequences.keys().max().copied().unwrap_or(0) + 1;
        let name = name.unwrap_or_else(|| format!("Sequence {id}"));
        self.sequences.insert(id, Sequence { id, name, cues: Vec::new() });
        id
    }

    pub fn group_members(&self, group: u32) -> Vec<u32> {
        self.pool_groups.get(&group).map(|g| g.fixtures.iter().copied().filter(|id| self.fixture(*id).is_some()).collect()).unwrap_or_default()
    }

    pub fn store_group(&mut self, number: u32, fixtures: Vec<u32>) -> bool {
        if fixtures.is_empty() {
            return false;
        }
        let name = self.pool_groups.get(&number).map_or_else(|| format!("Group {number}"), |g| g.name.clone());
        self.pool_groups.insert(number, PoolGroup { name, fixtures });
        true
    }

    pub fn effect(&self, id: u32) -> Option<&Effect> {
        self.effects.iter().find(|e| e.id == id)
    }

    pub fn effect_mut(&mut self, id: u32) -> Option<&mut Effect> {
        self.effects.iter_mut().find(|e| e.id == id)
    }

    pub fn available_targets(&self) -> Vec<Target> {
        let mut channels: Vec<Channel> = self.fixtures.iter().flat_map(|f| f.channel_list()).collect();
        channels.sort();
        channels.dedup();
        let mut targets = Vec::new();
        for channel in channels {
            match channel {
                Channel::Pan => targets.push(Target::Position),
                Channel::Red => {
                    targets.push(Target::ColourMix);
                    targets.push(Target::Channel(channel));
                }
                Channel::Tilt => {}
                _ => targets.push(Target::Channel(channel)),
            }
        }
        targets
    }

    pub fn new_draft(&mut self, target: Target) {
        self.effects.retain(|e| e.id != DRAFT);
        let mut draft = Effect::new(DRAFT, target, self.selection.clone());
        draft.name = "New effect".into();
        if !self.selection.is_empty() {
            draft.scope = Scope::Selective;
        }
        self.effects.push(draft);
    }

    pub fn discard_draft(&mut self) {
        self.effects.retain(|e| e.id != DRAFT);
    }

    pub fn store_effect(&mut self, from: u32, slot: u32) -> bool {
        let Some(mut effect) = self.effect(from).cloned() else { return false };
        if slot == DRAFT || !(1..=POOL_SIZE as u32).contains(&slot) {
            return false;
        }
        effect.id = slot;
        effect.name = self.effect(slot).map_or_else(|| format!("Effect {slot}"), |e| e.name.clone());
        self.effects.retain(|e| e.id != slot);
        effect.run = None;
        if from == DRAFT {
            self.discard_draft();
        }
        self.effects.push(effect);
        self.effects.sort_by_key(|e| e.id);
        true
    }

    pub fn merge_effect(&mut self, from: u32, slot: u32) -> bool {
        let Some(source) = self.effect(from).cloned() else { return false };
        let Some(target) = self.effects.iter_mut().find(|e| e.id == slot) else { return self.store_effect(from, slot) };
        for layer in source.layers {
            match target.layers.iter_mut().find(|l| l.target == layer.target) {
                Some(existing) => *existing = layer,
                None => target.layers.push(layer),
            }
        }
        for fixture in source.fixtures {
            if !target.fixtures.contains(&fixture) {
                target.fixtures.push(fixture);
            }
        }
        if from == DRAFT {
            self.discard_draft();
        }
        true
    }

    pub fn copy_effect(&mut self, from: u32, to: u32) -> bool {
        let Some(mut copy) = self.effect(from).cloned() else { return false };
        if from == to || to == DRAFT {
            return false;
        }
        copy.id = to;
        copy.run = None;
        self.effects.retain(|e| e.id != to);
        self.effects.push(copy);
        self.effects.sort_by_key(|e| e.id);
        true
    }

    pub fn move_effect(&mut self, from: u32, to: u32) -> bool {
        if from == to || from == DRAFT || to == DRAFT || self.effect(from).is_none() {
            return false;
        }
        for effect in &mut self.effects {
            if effect.id == from {
                effect.id = to;
            } else if effect.id == to {
                effect.id = from;
            }
        }
        self.effects.sort_by_key(|e| e.id);
        true
    }

    pub fn remove_effect(&mut self, id: u32) {
        self.effects.retain(|e| e.id != id);
    }

    pub fn add_form(&mut self, path: bool) -> u32 {
        let id = self.forms.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        self.forms.push(CustomForm::new(id, path));
        id
    }

    pub fn remove_form(&mut self, id: u32) {
        self.forms.retain(|f| f.id != id);
        for layer in self.effects.iter_mut().flat_map(|e| e.layers.iter_mut()) {
            if layer.form == Form::Custom(id) {
                layer.form = Form::Sine;
            }
            if layer.path == Path::Custom(id) {
                layer.path = Path::Circle;
            }
        }
    }

    pub fn form_mut(&mut self, id: u32) -> Option<&mut CustomForm> {
        self.forms.iter_mut().find(|f| f.id == id)
    }

    pub fn effect_targets(&self, id: u32) -> Vec<u32> {
        let Some(effect) = self.effect(id) else { return Vec::new() };
        let fits = |id: &u32| self.fixture(*id).is_some_and(|f| effect.applies_to(f));
        if effect.layers.iter().any(|l| effect.scope_of(l) == Scope::Universal) {
            let picked: Vec<u32> = self.selection.iter().copied().filter(fits).collect();
            if picked.is_empty() { self.fixtures.iter().map(|f| f.id).filter(fits).collect() } else { picked }
        } else {
            let mut union: Vec<u32> = Vec::new();
            for id in effect.layers.iter().flat_map(|l| effect.fixtures_of(l).iter()).copied().filter(fits) {
                if !union.contains(&id) {
                    union.push(id);
                }
            }
            union
        }
    }

    pub fn start_effect(&mut self, id: u32, now: f64) -> Result<usize, String> {
        let fixtures = self.effect_targets(id);
        let trick = self.trick();
        let effect = self.effect_mut(id).ok_or("Unknown effect")?;
        if fixtures.is_empty() {
            return Err(format!("No fixtures fit {}", effect.name));
        }
        let count = fixtures.len();
        effect.run = Some(Run { fixtures, started: now, released: None, trick });
        Ok(count)
    }

    pub fn stop_effect(&mut self, id: u32, now: f64) {
        if let Some(effect) = self.effect_mut(id)
            && let Some(run) = &mut effect.run
            && run.released.is_none()
        {
            run.released = Some(now);
            if effect.finished(now) {
                effect.run = None;
            }
        }
    }

    pub fn running(&self) -> bool {
        self.effects.iter().any(|e| e.run.is_some())
    }

    pub fn tick(&mut self, now: f64) {
        for effect in &mut self.effects {
            if effect.finished(now) {
                effect.run = None;
            }
            effect.master_bpm = effect.mspeed.and_then(|m| self.masters.get((m as usize).wrapping_sub(1))).map(|m| m.bpm);
        }
    }

    #[cfg(test)]
    pub fn live(&self, now: f64) -> Vec<Look> {
        self.live_with(now, &[], &[])
    }

    pub fn live_with(&self, now: f64, layers: &[Contribution], masters: &[(Vec<u32>, f32)]) -> Vec<Look> {
        self.looks_with(now, layers, masters, true)
    }

    /// The playbacks and the programmer only: no effects and no masters (the Value layer of the 2D view).
    pub fn values_with(&self, layers: &[Contribution]) -> Vec<Look> {
        self.looks_with(0.0, layers, &[], false)
    }

    fn looks_with(&self, now: f64, layers: &[Contribution], masters: &[(Vec<u32>, f32)], with_effects: bool) -> Vec<Look> {
        let (base, touched) = match &self.blind {
            Some((fixtures, touched)) => (fixtures, touched),
            None => (&self.fixtures, &self.programmer),
        };
        let mut looks: Vec<Look> =
            base.iter().map(|f| Look { id: f.id, kind: f.kind, dimmer: 0.0, pan: 0.5, tilt: 0.5, colour: Color32::WHITE, zoom: 0.5, shutter: 0.0, focus: 0.5, gobo: 0.0, stage: f.stage, extra: BTreeMap::new(), place: f.place }).collect();
        let apply = |looks: &mut Vec<Look>, layer: &Contribution| {
            for (id, values) in &layer.values {
                if let Some(look) = looks.iter_mut().find(|l| l.id == *id) {
                    blend(look, values, layer.mode, layer.level);
                }
            }
        };
        let mut ordered: Vec<&Contribution> = layers.iter().filter(|l| l.priority != Priority::Otp).collect();
        ordered.sort_by_key(|l| l.priority);
        for layer in ordered {
            apply(&mut looks, layer);
        }
        if !layers.iter().any(|l| l.priority == Priority::Otp && l.level > 0.0) {
            let programmer = Contribution { priority: Priority::High, mode: FaderMode::Crossfade, level: 1.0, values: programmer_values(base, touched, true) };
            apply(&mut looks, &programmer);
        }
        for layer in layers.iter().filter(|l| l.priority == Priority::Otp) {
            apply(&mut looks, layer);
        }

        let running: &[Effect] = if with_effects { &self.effects } else { &[] };
        for effect in running {
            let Some(run) = &effect.run else { continue };
            for layer in &effect.layers {
                let fixtures: &[u32] = if effect.scope_of(layer) == Scope::Selective { effect.fixtures_of(layer) } else { &run.fixtures };
                let total = fixtures.len();
                let relative = effect.relative_of(layer);
                for (place, id) in fixtures.iter().enumerate() {
                    let (index, count) = run.trick.map(place, total);
                    let Some(look) = looks.iter_mut().find(|l| l.id == *id) else { continue };
                    if !base.iter().find(|f| f.id == *id).is_some_and(|f| layer.target.applies_to(f)) {
                        continue;
                    }
                    let level = effect.level(layer, index, count, now);
                    let params = layer.params(index, count);
                    let degrees = effect.degrees(layer, &params, index, now);
                    match layer.target {
                        Target::Position => {
                            let (x, y) = layer.point(&params, degrees, &self.forms);
                            if relative {
                                look.pan += x / 200.0 * level;
                                look.tilt += y / 200.0 * level;
                            } else {
                                look.pan += (0.5 + x / 200.0 - look.pan) * level;
                                look.tilt += (0.5 + y / 200.0 - look.tilt) * level;
                            }
                        }
                        Target::ColourMix => {
                            let target = layer.colour_at(&params, degrees);
                            let mix = |from: u8, to: u8| (from as f32 + (to as f32 - from as f32) * level).round() as u8;
                            let c = look.colour;
                            look.colour = Color32::from_rgb(mix(c.r(), target[0]), mix(c.g(), target[1]), mix(c.b(), target[2]));
                        }
                        Target::Channel(channel) => {
                            let value = layer.value(&params, degrees, &self.forms);
                            let unit = (value + 100.0) / 200.0;
                            if relative && channel != Channel::Pan && channel != Channel::Tilt {
                                let shift = (unit - 0.5) * level;
                                match channel {
                                    Channel::Dimmer => look.dimmer = (look.dimmer + shift).clamp(0.0, 1.0),
                                    Channel::Shutter => look.shutter = (look.shutter + shift).clamp(0.0, 1.0),
                                    Channel::Zoom => look.zoom = (look.zoom + shift).clamp(0.0, 1.0),
                                    Channel::Focus => look.focus = (look.focus + shift).clamp(0.0, 1.0),
                                    Channel::Gobo => look.gobo = (look.gobo + shift).clamp(0.0, 1.0),
                                    Channel::Red | Channel::Green | Channel::Blue => {
                                        let mut rgb = [look.colour.r(), look.colour.g(), look.colour.b()];
                                        let slot = &mut rgb[channel as usize - Channel::Red as usize];
                                        *slot = (*slot as f32 + shift * 255.0).round().clamp(0.0, 255.0) as u8;
                                        look.colour = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                    }
                                    extra => {
                                        let from = look.channel(extra);
                                        look.extra.insert(extra, (from + shift).clamp(0.0, 1.0));
                                    }
                                }
                                continue;
                            }
                            if !relative && matches!(channel, Channel::Pan | Channel::Tilt) {
                                let slot = if channel == Channel::Pan { &mut look.pan } else { &mut look.tilt };
                                *slot += (unit - *slot) * level;
                                continue;
                            }
                            match channel {
                                Channel::Dimmer => look.dimmer += (unit - look.dimmer) * level,
                                Channel::Pan => look.pan += value / 200.0 * level,
                                Channel::Tilt => look.tilt += value / 200.0 * level,
                                Channel::Red | Channel::Green | Channel::Blue => {
                                    let mut rgb = [look.colour.r(), look.colour.g(), look.colour.b()];
                                    let slot = &mut rgb[channel as usize - Channel::Red as usize];
                                    *slot = (*slot as f32 + (unit * 255.0 - *slot as f32) * level).round().clamp(0.0, 255.0) as u8;
                                    look.colour = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                }
                                Channel::Shutter => look.shutter += (unit - look.shutter) * level,
                                Channel::Zoom => look.zoom += (unit - look.zoom) * level,
                                Channel::Focus => look.focus += (unit - look.focus) * level,
                                Channel::Gobo => look.gobo += (unit - look.gobo) * level,
                                extra => {
                                    let from = look.channel(extra);
                                    look.extra.insert(extra, (from + (unit - from) * level).clamp(0.0, 1.0));
                                }
                            }
                        }
                    }
                    look.dimmer = look.dimmer.clamp(0.0, 1.0);
                    look.pan = look.pan.clamp(0.0, 1.0);
                    look.tilt = look.tilt.clamp(0.0, 1.0);
                    look.zoom = look.zoom.clamp(0.0, 1.0);
                }
            }
        }
        for (fixtures, level) in masters {
            for look in looks.iter_mut().filter(|l| fixtures.contains(&l.id)) {
                look.dimmer *= level.clamp(0.0, 1.0);
            }
        }
        if self.highlight {
            for look in looks.iter_mut().filter(|l| self.selection.contains(&l.id)) {
                look.dimmer = 1.0;
                look.colour = Color32::WHITE;
            }
        }
        looks
    }

    /// The looks with the dimmer of fixtures linked to a DMX profile shaped by it (a cell takes its fixture's); None when no profile is linked.
    fn profiled(&self, looks: &[Look]) -> Option<Vec<Look>> {
        if self.profile_links.is_empty() {
            return None;
        }
        let profile_of = |id: u32| {
            let parent = self.fixture(id).and_then(|f| f.typed.as_ref()).and_then(|t| t.parent);
            self.profile_links.get(&id).or_else(|| parent.and_then(|p| self.profile_links.get(&p))).and_then(|n| self.profiles.get(n))
        };
        Some(
            looks
                .iter()
                .map(|look| {
                    let mut look = look.clone();
                    if let Some(profile) = profile_of(look.id) {
                        look.dimmer = profile.apply(look.dimmer);
                    }
                    look
                })
                .collect(),
        )
    }

    pub fn dmx(&self, looks: &[Look]) -> BTreeMap<u16, Vec<u8>> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fine = |v: f32| {
            let value = (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
            [(value >> 8) as u8, (value & 0xff) as u8]
        };
        let mut universes: BTreeMap<u16, Vec<u8>> = BTreeMap::new();
        let profiled = self.profiled(looks);
        let looks: &[Look] = profiled.as_deref().unwrap_or(looks);
        for fixture in &self.fixtures {
            let (Some(patch), Some(look)) = (fixture.patch, looks.iter().find(|l| l.id == fixture.id)) else { continue };
            if let Some(typed) = &fixture.typed {
                let Some(mode) = self.types.iter().find(|t| t.key() == typed.fixture_type).and_then(|t| t.modes.iter().find(|m| m.name == typed.mode)) else { continue };
                let universe = universes.entry(patch.universe).or_insert_with(|| vec![0; UNIVERSE_SIZE as usize]);
                for channel in &mode.channels {
                    let source = if channel.cell == 0 { Some(look) } else { looks.iter().find(|l| l.id == module_id(fixture.id, channel.cell)) };
                    let raw = typed_value(channel, source);
                    let bytes: Vec<u8> = if channel.offsets.len() >= 2 { vec![(raw >> 8) as u8, (raw & 0xff) as u8] } else { vec![(raw >> 8) as u8] };
                    for (offset, byte) in channel.offsets.iter().zip(bytes) {
                        if let Some(slot) = universe.get_mut(patch.address as usize + *offset as usize - 2) {
                            *slot = byte;
                        }
                    }
                }
                continue;
            }
            let [r, g, b] = [look.colour.r(), look.colour.g(), look.colour.b()];
            let channels: Vec<u8> = match fixture.kind {
                Kind::Spot => {
                    let [pan, pan_fine] = fine(look.pan);
                    let [tilt, tilt_fine] = fine(look.tilt);
                    let extra = |c: Channel| byte(look.channel(c));
                    vec![
                        byte(look.dimmer),
                        pan,
                        pan_fine,
                        tilt,
                        tilt_fine,
                        r,
                        g,
                        b,
                        byte(look.shutter),
                        byte(look.zoom),
                        byte(look.focus),
                        byte(look.gobo),
                        extra(Channel::ColourWheel),
                        extra(Channel::Prism),
                        extra(Channel::PrismRotation),
                        extra(Channel::Frost),
                    ]
                }
                Kind::Wash => vec![byte(look.dimmer), r, g, b, byte(look.shutter), byte(look.zoom), byte(look.channel(Channel::White)), byte(look.channel(Channel::Control))],
                Kind::Blinder => vec![byte(look.dimmer)],
            };
            let universe = universes.entry(patch.universe).or_insert_with(|| vec![0; UNIVERSE_SIZE as usize]);
            for (offset, value) in channels.into_iter().enumerate() {
                if let Some(slot) = universe.get_mut(patch.address as usize - 1 + offset) {
                    *slot = value;
                }
            }
        }
        universes
    }

    pub fn pool(&self, attribute: Attribute) -> &Pool {
        self.pools.iter().find(|pool| pool.attribute == attribute).unwrap()
    }

    pub fn pool_mut(&mut self, attribute: Attribute) -> &mut Pool {
        self.pools.iter_mut().find(|pool| pool.attribute == attribute).unwrap()
    }

    pub fn delete_preset(&mut self, attribute: Attribute, number: u16) -> bool {
        self.pool_mut(attribute).presets.remove(&number).is_some()
    }

    pub fn copy_preset(&mut self, attribute: Attribute, from: u16, to: u16) -> bool {
        let pool = self.pool_mut(attribute);
        match pool.presets.get(&from).cloned() {
            Some(preset) if from != to => {
                pool.presets.insert(to, preset);
                true
            }
            _ => false,
        }
    }

    pub fn move_preset(&mut self, attribute: Attribute, from: u16, to: u16) -> bool {
        let pool = self.pool_mut(attribute);
        if from == to {
            return false;
        }
        let Some(moving) = pool.presets.remove(&from) else { return false };
        if let Some(swapped) = pool.presets.insert(to, moving) {
            pool.presets.insert(from, swapped);
        }
        true
    }

    /// Puts `ids` in Stage View `number`; merging keeps the others it had. The active
    /// Stage View takes the places the fixtures have now; in another one a fixture keeps
    /// its place there, and one that is new to it starts at 0,0,0.
    pub fn store_stage_of(&mut self, number: u16, ids: &[u32], merge: bool) {
        let ids = self.with_modules(ids);
        let active = self.active_stage() == Some(number);
        let old = self.stages.get(&number).map(|s| s.places.clone()).unwrap_or_default();
        let name = self.stages.get(&number).map_or_else(|| format!("Stage {number}"), |s| s.name.clone());
        let mut places = if merge { old.clone() } else { BTreeMap::new() };
        for fixture in self.fixtures.iter().filter(|f| ids.contains(&f.id)) {
            let place = if active && old.contains_key(&fixture.id) { fixture.place } else { old.get(&fixture.id).copied().unwrap_or(Place::ORIGIN) };
            places.insert(fixture.id, place);
        }
        if active {
            // Fixtures new to the active Stage View show up at 0,0,0 right away.
            for fixture in self.fixtures.iter_mut().filter(|f| ids.contains(&f.id) && !old.contains_key(&f.id)) {
                fixture.place = Place::ORIGIN;
            }
        }
        self.stages.insert(number, StageLayout { name, places });
    }

    /// Writes the places the fixtures have now into the active Stage View.
    pub fn update_stage(&mut self) -> Option<u16> {
        let number = self.active_stage()?;
        let stage = self.stages.get_mut(&number)?;
        for fixture in &self.fixtures {
            if let Some(place) = stage.places.get_mut(&fixture.id) {
                *place = fixture.place;
            }
        }
        Some(number)
    }

    /// Whether the fixtures moved away from where Stage View `number` keeps them.
    pub fn stage_changed(&self, number: u16) -> bool {
        self.stages.get(&number).is_some_and(|s| self.fixtures.iter().any(|f| s.places.get(&f.id).is_some_and(|p| *p != f.place)))
    }

    /// Replaces the fixtures of 2D View `number` with `ids`, keeping the place of those it had.
    pub fn overwrite_view(&mut self, ids: &[u32], number: u16) -> usize {
        let Some(view) = self.views.get_mut(&number) else { return 0 };
        view.fixtures.retain(|id, _| ids.contains(id));
        self.assign_view(ids, number);
        self.views.get(&number).map_or(0, |v| v.fixtures.len())
    }

    /// Makes Stage View `number` the active one: every fixture takes its place there,
    /// 0,0,0 if it is not in it. Returns how many fixtures it has.
    pub fn recall_stage(&mut self, number: u16) -> usize {
        let Some(stage) = self.stages.get(&number) else { return 0 };
        self.stage = Some(number);
        for fixture in &mut self.fixtures {
            fixture.place = stage.places.get(&fixture.id).copied().unwrap_or(Place::ORIGIN);
        }
        stage.places.len()
    }

    pub fn store_view(&mut self, number: u16, camera: Camera) {
        let new = !self.views.contains_key(&number);
        let options = self.layout_default.clone();
        self.views.entry(number).or_insert_with(|| StageView { options, ..StageView::empty(format!("View {number}")) }).camera = camera;
        if new {
            let selection = self.selection.clone();
            self.assign_view(&selection, number);
        }
    }

    pub fn assign_view(&mut self, ids: &[u32], number: u16) -> usize {
        let positions: Vec<(u32, Pos2)> = self.fixtures.iter().filter(|f| ids.contains(&f.id)).map(|f| (f.id, f.stage)).collect();
        let Some(view) = self.views.get_mut(&number) else { return 0 };
        positions.into_iter().filter(|(id, stage)| view.fixtures.insert(*id, *stage).is_none()).count()
    }

    pub fn rename_preset(&mut self, attribute: Attribute, number: u16, name: &str) {
        if let Some(preset) = self.pool_mut(attribute).presets.get_mut(&number) {
            preset.name = name.into();
        }
    }

    /// A universal value narrowed to the channels this fixture has.
    pub fn common_for(fixture: &Fixture, values: &Values) -> Values {
        let mut kept = values.clone();
        for channel in Channel::ALL_CHANNELS {
            if !fixture.has(channel) {
                kept.clear(channel);
            }
        }
        kept
    }

    /// The sequence with every universal cue spread over the fixtures that fit it;
    /// values stored for a fixture win over the universal ones.
    pub fn expand_common(&self, sequence: &Sequence) -> Sequence {
        let mut expanded = sequence.clone();
        for cue in &mut expanded.cues {
            let Some(common) = cue.common.take() else { continue };
            for fixture in &self.fixtures {
                let mut values = Show::common_for(fixture, &common);
                if values.is_empty() {
                    continue;
                }
                if let Some(own) = cue.values.get(&fixture.id) {
                    values.merge(own);
                }
                cue.values.insert(fixture.id, values);
            }
        }
        expanded
    }

    pub fn store_universal(&mut self, attribute: Attribute, number: u16, values: &Values) -> bool {
        let mut common = values.clone();
        let filter_out = self.pool(attribute).store.filter_out.clone();
        for channel in Channel::ALL_CHANNELS {
            if (attribute != Attribute::All && channel.group() != attribute) || filter_out.contains(&channel.group()) || !self.allows(channel) {
                common.clear(channel);
            }
        }
        if common.is_empty() || !(1..=POOL_SIZE).contains(&number) {
            return false;
        }
        let value = match attribute {
            Attribute::Colour => common.colour.clone().map_or(Value::Empty, Value::Colour),
            Attribute::Dimmer => common.dimmer.map_or(Value::Empty, Value::Dimmer),
            Attribute::Position => Value::Position { pan: common.pan.unwrap_or(0.5), tilt: common.tilt.unwrap_or(0.5) },
            _ => Value::Empty,
        };
        let name = self.pool(attribute).presets.get(&number).map_or_else(|| format!("{} {number}", attribute.name()), |p| p.name.clone());
        self.pool_mut(attribute).presets.insert(number, Preset { name, value, fixtures: Vec::new(), values: BTreeMap::new(), common: Some(common), types: BTreeMap::new(), embedded: BTreeMap::new() });
        true
    }

    pub fn preset_count(&self, attribute: Attribute, number: u16) -> usize {
        self.applied.values().filter(|a| a.values().any(|p| *p == (attribute, number))).count()
    }

    pub fn start_effect_on(&mut self, id: u32, fixtures: Vec<u32>, now: f64) -> Result<usize, String> {
        let effect = self.effect(id).ok_or("Unknown effect")?;
        let fits: Vec<u32> = fixtures.into_iter().filter(|f| self.fixture(*f).is_some_and(|fixture| effect.applies_to(fixture))).collect();
        if fits.is_empty() {
            return Err(format!("No selected fixture fits {}", effect.name));
        }
        let channels: Vec<Channel> = effect
            .layers
            .iter()
            .flat_map(|l| match l.target {
                Target::Channel(channel) => vec![channel],
                Target::Position => vec![Channel::Pan, Channel::Tilt],
                Target::ColourMix => vec![Channel::Red, Channel::Green, Channel::Blue],
            })
            .collect();
        for fixture in &fits {
            let has: Vec<Channel> = self.fixture(*fixture).map(|f| channels.iter().copied().filter(|c| f.has(*c)).collect()).unwrap_or_default();
            let touched = self.programmer.entry(*fixture).or_default();
            for channel in has {
                touched.entry(channel).or_insert(Mark::Active);
            }
        }
        let count = fits.len();
        let trick = self.trick();
        self.effect_mut(id).unwrap().run = Some(Run { fixtures: fits, started: now, released: None, trick });
        Ok(count)
    }

    pub fn apply(&mut self, attribute: Attribute, number: u16) -> Option<usize> {
        let preset = self.pool(attribute).presets.get(&number)?.clone();
        if let Some(common) = &preset.common {
            let common = &self.filtered(common);
            let targets: Vec<u32> = self.selection.clone();
            let mut changed = 0;
            for id in targets {
                let Some(fixture) = self.fixtures.iter_mut().find(|f| f.id == id) else { continue };
                let channels = set_values(fixture, common);
                if channels.is_empty() {
                    continue;
                }
                changed += 1;
                let touched = self.programmer.entry(id).or_default();
                let applied = self.applied.entry(id).or_default();
                for channel in channels {
                    touched.insert(channel, Mark::Active);
                    applied.insert(channel, (attribute, number));
                }
            }
            self.fresh |= changed > 0;
            return Some(changed);
        }
        if !preset.types.is_empty() {
            let mut targets = self.selection.clone();
            if targets.is_empty() {
                targets = preset.fixtures.iter().copied().filter(|id| self.fixture(*id).is_some()).collect();
            }
            let mut changed = 0;
            for id in targets {
                let Some(values) = self.preset_values_for(attribute, number, id) else { continue };
                let values = self.filtered(&values);
                let Some(fixture) = self.fixtures.iter_mut().find(|f| f.id == id) else { continue };
                let channels = set_values(fixture, &values);
                if channels.is_empty() {
                    continue;
                }
                changed += 1;
                let touched = self.programmer.entry(id).or_default();
                let applied = self.applied.entry(id).or_default();
                for channel in channels {
                    touched.insert(channel, Mark::Active);
                    applied.insert(channel, (attribute, number));
                }
            }
            self.fresh |= changed > 0;
            return Some(changed);
        }
        if !preset.values.is_empty() {
            let stored: Vec<u32> = preset.values.keys().copied().filter(|id| self.fixture(*id).is_some()).collect();
            let picked: Vec<u32> = stored.iter().copied().filter(|id| self.selection.contains(id)).collect();
            let targets = if picked.is_empty() { stored } else { picked };
            for id in &targets {
                let values = self.filtered(&self.preset_values_for(attribute, number, *id).unwrap_or_else(|| preset.values[id].clone()));
                let Some(fixture) = self.fixtures.iter_mut().find(|f| f.id == *id) else { continue };
                let channels = set_values(fixture, &values);
                let touched = self.programmer.entry(*id).or_default();
                let applied = self.applied.entry(*id).or_default();
                for channel in channels {
                    touched.insert(channel, Mark::Active);
                    applied.insert(channel, (attribute, number));
                }
            }
            self.fresh |= !targets.is_empty();
            return Some(targets.len());
        }
        let (dimmer, position, colour) = match &preset.value {
            Value::All { .. } => (true, true, true),
            Value::Dimmer(_) => (true, false, false),
            Value::Position { .. } => (false, true, false),
            Value::Colour(_) => (false, false, true),
            Value::Empty => (false, false, false),
        };
        for id in self.selection.clone() {
            self.touch(id, dimmer, position, colour);
        }
        let changed = match preset.value.clone() {
            Value::All { dimmer, pan, tilt, colour } => self
                .selected_mut()
                .map(|f| {
                    f.dimmer = dimmer;
                    if f.kind == Kind::Spot {
                        f.pan = pan;
                        f.tilt = tilt;
                    }
                    f.colour = colour.clone();
                })
                .count(),
            Value::Dimmer(level) => self.set_dimmer(level),
            Value::Position { pan, tilt } => self
                .selected_mut()
                .filter(|f| f.kind == Kind::Spot)
                .map(|f| {
                    f.pan = pan;
                    f.tilt = tilt;
                })
                .count(),
            Value::Colour(colour) => self.selected_mut().map(|f| f.colour = colour.clone()).count(),
            Value::Empty => 0,
        };
        let covered: &[Channel] = match preset.value {
            Value::All { .. } => &[Channel::Dimmer, Channel::Pan, Channel::Tilt, Channel::Red, Channel::Green, Channel::Blue],
            Value::Dimmer(_) => &[Channel::Dimmer],
            Value::Position { .. } => &[Channel::Pan, Channel::Tilt],
            Value::Colour(_) => &[Channel::Red, Channel::Green, Channel::Blue],
            Value::Empty => &[],
        };
        for fixture in self.fixtures.iter().filter(|f| self.selection.contains(&f.id)) {
            let applied = self.applied.entry(fixture.id).or_default();
            for channel in covered.iter().filter(|c| fixture.has(**c)) {
                applied.insert(*channel, (attribute, number));
            }
        }
        Some(changed)
    }

    /// Takes a preset out of the programmer: the channels it set are no longer held. Returns how many fixtures had it.
    pub fn unapply(&mut self, attribute: Attribute, number: u16) -> usize {
        let mut count = 0;
        for (id, applied) in self.applied.iter_mut() {
            let channels: Vec<Channel> = applied.iter().filter(|(_, p)| **p == (attribute, number)).map(|(c, _)| *c).collect();
            if channels.is_empty() {
                continue;
            }
            count += 1;
            if let Some(touched) = self.programmer.get_mut(id) {
                for channel in &channels {
                    touched.remove(channel);
                }
            }
            for channel in channels {
                applied.remove(&channel);
            }
        }
        self.programmer.retain(|_, t| !t.is_empty());
        self.applied.retain(|_, a| !a.is_empty());
        count
    }

    /// Store on a preset that exists, keeping what it had: the selected fixtures add their values to it.
    pub fn merge_preset(&mut self, attribute: Attribute, number: u16) -> bool {
        let Some(old) = self.pool(attribute).presets.get(&number).cloned() else { return self.store(attribute, number) };
        if self.selection.is_empty() {
            let values = self.universal.clone();
            if !self.store_universal(attribute, number, &values) {
                return false;
            }
            let preset = self.pool_mut(attribute).presets.get_mut(&number).unwrap();
            if let (Some(mut common), Some(new)) = (old.common.clone(), preset.common.clone()) {
                common.merge(&new);
                preset.common = Some(common);
            }
            preset.name = old.name;
            return true;
        }
        if !self.store(attribute, number) {
            return false;
        }
        let preset = self.pool_mut(attribute).presets.get_mut(&number).unwrap();
        let mut fixtures = old.fixtures.clone();
        for id in &preset.fixtures {
            if !fixtures.contains(id) {
                fixtures.push(*id);
            }
        }
        let mut values = old.values.clone();
        for (id, new) in &preset.values {
            values.entry(*id).or_default().merge(new);
        }
        let mut types = old.types.clone();
        for (key, new) in &preset.types {
            types.entry(key.clone()).or_default().merge(new);
        }
        let mut embedded = old.embedded.clone();
        embedded.extend(preset.embedded.clone());
        preset.fixtures = fixtures;
        preset.values = values;
        preset.types = types;
        preset.embedded = embedded;
        true
    }

    /// Takes fixtures out of a preset; a preset left with none is deleted.
    pub fn remove_from_preset(&mut self, attribute: Attribute, number: u16, ids: &[u32]) -> usize {
        let Some(preset) = self.pool_mut(attribute).presets.get_mut(&number) else { return 0 };
        let before = preset.fixtures.len();
        preset.fixtures.retain(|id| !ids.contains(id));
        preset.values.retain(|id, _| !ids.contains(id));
        let removed = before - preset.fixtures.len();
        if removed > 0 && preset.fixtures.is_empty() && preset.common.is_none() {
            self.delete_preset(attribute, number);
        }
        removed
    }

    /// Update: the programmer values of the preset's own fixtures go into it (a universal preset takes the universal values).
    pub fn update_preset(&mut self, attribute: Attribute, number: u16) -> usize {
        let Some(mut preset) = self.pool(attribute).presets.get(&number).cloned() else { return 0 };
        let belongs = |channel: Channel| attribute == Attribute::All || channel.group() == attribute;
        if let Some(common) = preset.common.as_mut() {
            let mut add = self.universal.clone();
            for channel in Channel::ALL_CHANNELS {
                if !belongs(channel) {
                    add.clear(channel);
                }
            }
            if add.is_empty() {
                return 0;
            }
            common.merge(&add);
            self.pool_mut(attribute).presets.insert(number, preset);
            return 1;
        }
        let mut changed = 0;
        for fixture in self.fixtures.iter().filter(|f| preset.fixtures.contains(&f.id)) {
            let touched = self.programmer.get(&fixture.id);
            let values = fixture_values(fixture, |c| belongs(c) && touched.is_some_and(|t| t.get(&c).is_some_and(|m| m.stored())));
            if !values.is_empty() {
                if preset.types.is_empty() {
                    preset.values.entry(fixture.id).or_default().merge(&values);
                } else {
                    preset.types.entry(fixture.type_key()).or_default().merge(&values);
                }
                changed += 1;
            }
        }
        if changed > 0 {
            self.pool_mut(attribute).presets.insert(number, preset);
        }
        changed
    }

    pub fn applied_preset(&self, id: u32, channel: Channel) -> Option<(Attribute, u16)> {
        self.applied.get(&id).and_then(|a| a.get(&channel)).copied()
    }

    #[cfg(test)]
    pub fn preset_in_programmer(&self, attribute: Attribute, number: u16) -> bool {
        self.selection.iter().any(|id| self.applied.get(id).is_some_and(|a| a.values().any(|p| *p == (attribute, number))))
    }

    pub fn store(&mut self, attribute: Attribute, number: u16) -> bool {
        if self.selection.is_empty() || !(1..=POOL_SIZE).contains(&number) {
            return false;
        }
        let first = self.fixtures.iter().find(|f| f.id == self.selection[0]).cloned().unwrap();
        let value = match attribute {
            Attribute::All => Value::All { dimmer: first.dimmer, pan: first.pan, tilt: first.tilt, colour: first.colour },
            Attribute::Dimmer => Value::Dimmer(self.selected_dimmer().unwrap_or(0.0)),
            Attribute::Position => Value::Position { pan: first.pan, tilt: first.tilt },
            Attribute::Colour => Value::Colour(first.colour),
            _ => Value::Empty,
        };
        let fixtures = self.selection.clone();
        let options = self.pool(attribute).store.clone();
        let belongs = |channel: Channel| (attribute == Attribute::All || channel.group() == attribute) && !options.filter_out.contains(&channel.group()) && self.allows(channel);
        let values: BTreeMap<u32, Values> = self
            .fixtures
            .iter()
            .filter(|f| fixtures.contains(&f.id))
            .filter_map(|f| {
                let touched = self.programmer.get(&f.id);
                let in_programmer = |c: Channel| belongs(c) && touched.is_some_and(|t| t.get(&c).is_some_and(|m| m.stored()));
                let from_programmer = fixture_values(f, in_programmer);
                let values = if from_programmer.is_empty() { fixture_values(f, belongs) } else { from_programmer };
                (!values.is_empty()).then_some((f.id, values))
            })
            .collect();
        let name = self.pool(attribute).presets.get(&number).map_or_else(|| format!("{} {number}", attribute.name()), |p| p.name.clone());
        if options.mode == PresetMode::Universal {
            let common = values.get(&fixtures[0]).or_else(|| values.values().next()).cloned().unwrap_or_default();
            let stored = self.store_universal(attribute, number, &common);
            if stored && !options.keep_activation {
                let channels: Vec<(u32, Vec<Channel>)> = values.iter().map(|(id, v)| (*id, channels_of(v))).collect();
                self.after_store(attribute, number, &channels, false);
            }
            return stored;
        }
        let mut embedded = BTreeMap::new();
        if options.embedded {
            for (id, v) in &values {
                let links: BTreeMap<Channel, (Attribute, u16)> = self
                    .applied
                    .get(id)
                    .map(|a| a.iter().filter(|(c, p)| v.get(**c).is_some() && **p != (attribute, number)).map(|(c, p)| (*c, *p)).collect())
                    .unwrap_or_default();
                if !links.is_empty() {
                    embedded.insert(*id, links);
                }
            }
        }
        let channels: Vec<(u32, Vec<Channel>)> = values.iter().map(|(id, v)| (*id, channels_of(v))).collect();
        let (values, types) = if options.mode == PresetMode::Global {
            let mut types: BTreeMap<String, Values> = BTreeMap::new();
            for fixture in self.fixtures.iter().filter(|f| values.contains_key(&f.id)) {
                types.entry(fixture.type_key()).or_insert_with(|| values[&fixture.id].clone());
            }
            (BTreeMap::new(), types)
        } else {
            (values, BTreeMap::new())
        };
        self.pool_mut(attribute).presets.insert(number, Preset { name, value, fixtures, values, common: None, types, embedded });
        self.after_store(attribute, number, &channels, options.keep_activation);
        true
    }

    /// Keep Activation: the stored channels stay in the programmer, linked to the new preset; without it they leave it.
    fn after_store(&mut self, attribute: Attribute, number: u16, stored: &[(u32, Vec<Channel>)], keep: bool) {
        for (id, channels) in stored {
            let Some(touched) = self.programmer.get_mut(id) else { continue };
            for channel in channels {
                if !touched.contains_key(channel) {
                    continue;
                }
                if keep {
                    self.applied.entry(*id).or_default().insert(*channel, (attribute, number));
                } else {
                    touched.remove(channel);
                    if let Some(applied) = self.applied.get_mut(id) {
                        applied.remove(channel);
                    }
                }
            }
        }
        self.programmer.retain(|_, t| !t.is_empty());
        self.applied.retain(|_, a| !a.is_empty());
    }

    /// The values a preset gives one fixture, whatever its scope, with its embedded presets followed.
    pub fn preset_values_for(&self, attribute: Attribute, number: u16, id: u32) -> Option<Values> {
        self.preset_values_deep(attribute, number, id, 0)
    }

    fn preset_values_deep(&self, attribute: Attribute, number: u16, id: u32, depth: u8) -> Option<Values> {
        let preset = self.pool(attribute).presets.get(&number)?;
        let mut values = if let Some(common) = &preset.common {
            common.clone()
        } else if !preset.types.is_empty() {
            preset.types.get(&self.fixture(id)?.type_key())?.clone()
        } else {
            preset.values.get(&id)?.clone()
        };
        if depth < 4
            && let Some(links) = preset.embedded.get(&id)
        {
            let mut sources: Vec<(Attribute, u16)> = links.values().copied().collect();
            sources.sort();
            sources.dedup();
            for (a, n) in sources {
                let channels: Vec<Channel> = links.iter().filter(|(_, p)| **p == (a, n)).map(|(c, _)| *c).collect();
                if let Some(theirs) = self.preset_values_deep(a, n, id, depth + 1) {
                    values.merge(&only(&theirs, &channels));
                }
            }
        }
        Some(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_is_patched_without_conflicts() {
        let show = Show::demo();
        assert_eq!(show.fixture(1).unwrap().patch, Some(Patch::new(1, 1)));
        assert_eq!(show.fixture(11).unwrap().patch, Some(Patch::new(1, 129)));
        assert_eq!(show.fixture(21).unwrap().patch, Some(Patch::new(1, 161)));
        for f in &show.fixtures {
            assert_eq!(show.patch_conflict(f.patch.unwrap(), f.kind.footprint(), Some(f.id)), None);
        }
        assert_eq!(show.group_fixtures(2).count(), 4);
    }

    #[test]
    fn imported_types_patch_modules_and_output_dmx() {
        let mut show = Show::empty("Test");
        let bar = crate::library::FixtureType::read(crate::library::tests::BAR.as_bytes()).unwrap();
        assert!(show.import_type(bar.clone()));
        assert!(!show.import_type(bar), "importing again updates it");
        let patch = show.next_free_patch(9);
        let ids = show.add_typed_fixtures(1, "Test Bar 3", "Cells", 2, 101, Some(patch)).unwrap();
        assert_eq!(ids, vec![101, 102]);
        let labels: Vec<String> = show.fixtures.iter().filter(|f| f.typed.is_some()).map(|f| f.label()).collect();
        assert_eq!(labels, ["101", "101.1", "101.2", "102", "102.1", "102.2"]);
        assert!(show.fixture(101).unwrap().has(Channel::Pan));
        assert!(!show.fixture(101).unwrap().has(Channel::Red));
        assert!(show.fixture(module_id(101, 2)).unwrap().has(Channel::Blue));
        assert_eq!(show.patch_conflict(patch, 1, None), Some(101));
        show.select(&[101, module_id(101, 2)]);
        show.set_dimmer(1.0);
        show.set_channel(Channel::Red, 1.0);
        show.set_channel(Channel::Green, 0.0);
        show.set_channel(Channel::Blue, 0.0);
        show.set_channel(Channel::Pan, 1.0);
        let dmx = show.dmx(&show.live(0.0));
        let base = patch.address as usize - 1;
        let universe = &dmx[&patch.universe];
        assert_eq!(universe[base], 255, "dimmer");
        assert_eq!(&universe[base + 4..base + 7], &[255, 0, 0], "module 2 is red");
        assert_eq!(&universe[base + 7..base + 9], &[255, 255], "16 bit pan");
        show.remove_fixture(101);
        assert!(show.fixture(module_id(101, 1)).is_none(), "modules go with their fixture");
    }

    #[test]
    fn patch_parsing() {
        assert_eq!(Patch::parse("2.017"), Some(Patch::new(2, 17)));
        assert_eq!(Patch::parse("33"), Some(Patch::new(1, 33)));
        assert_eq!(Patch::parse("1.513"), None);
        assert_eq!(Patch::parse("0.1"), None);
        assert_eq!(Patch::new(3, 5).label(), "3.005");
    }

    #[test]
    fn adding_fixtures_checks_ids_and_addresses() {
        let mut show = Show::demo();
        let group = show.add_group("Side");
        assert_eq!(show.next_free_id(2), 9);
        assert_eq!(show.next_free_patch(16), Patch::new(1, 165));
        assert!(show.add_fixtures(group, Kind::Spot, 2, 8, None).unwrap_err().contains("ID 8"));
        assert!(show.add_fixtures(group, Kind::Wash, 1, 40, Some(Patch::new(1, 150))).unwrap_err().contains("overlaps fixture 13"));
        let ids = show.add_fixtures(group, Kind::Spot, 23, 101, Some(Patch::new(1, 165))).unwrap();
        assert_eq!(ids.len(), 23);
        assert_eq!(show.fixture(121).unwrap().patch, Some(Patch::new(1, 485)));
        assert_eq!(show.fixture(122).unwrap().patch, Some(Patch::new(2, 1)));
        assert_eq!(show.universes(), vec![1, 2]);
        assert_eq!(show.group_fixtures(group).count(), 23);
        show.select(&[101, 1]);
        show.remove_group(group);
        assert!(show.fixture(101).is_none());
        assert_eq!(show.selection, vec![1]);
    }

    #[test]
    fn editing_ids_and_patch() {
        let mut show = Show::demo();
        show.select(&[2]);
        assert!(show.set_fixture_id(2, 3).is_err());
        show.set_fixture_id(2, 50).unwrap();
        assert_eq!(show.selection, vec![50]);
        assert!(show.set_fixture_patch(50, Some(Patch::new(1, 20))).unwrap_err().contains("fixture 3"));
        assert!(show.set_fixture_patch(50, Some(Patch::new(1, 500))).is_err());
        show.set_fixture_patch(50, Some(Patch::new(4, 1))).unwrap();
        show.set_fixture_patch(50, None).unwrap();
        assert_eq!(show.fixture(50).unwrap().patch, None);
    }

    #[test]
    fn show_survives_serialization() {
        let show = Show::demo();
        let text = serde_json::to_string(&show).unwrap();
        let back: Show = serde_json::from_str(&text).unwrap();
        assert_eq!(back.fixtures.len(), show.fixtures.len());
        assert_eq!(back.pool(Attribute::Colour).presets, show.pool(Attribute::Colour).presets);
    }

    #[test]
    fn select_ignores_unknown_ids() {
        let mut show = Show::demo();
        assert_eq!(show.select(&[1, 2, 99, 11]), 3);
        assert_eq!(show.selection, vec![1, 2, 11]);
    }

    #[test]
    fn dimmer_only_changes_selection() {
        let mut show = Show::demo();
        show.select(&[1, 2]);
        assert_eq!(show.set_dimmer(0.25), 2);
        assert_eq!(show.fixtures[0].dimmer, 0.25);
        assert_eq!(show.fixtures[2].dimmer, 0.8);
        assert_eq!(show.selected_dimmer(), Some(0.25));
    }

    #[test]
    fn toggle_adds_and_removes() {
        let mut show = Show::demo();
        show.toggle(3);
        show.toggle(4);
        show.toggle(3);
        assert_eq!(show.selection, vec![4]);
    }

    #[test]
    fn presets_apply_to_selection() {
        let mut show = Show::demo();
        show.select(&[1, 11]);
        assert_eq!(show.apply(Attribute::Colour, 2), Some(2));
        assert_eq!(show.fixtures[0].colour.name, "Red");
        assert_eq!(show.apply(Attribute::Position, 2), Some(1));
        assert_eq!(show.fixtures[0].tilt, 0.3);
        assert_eq!(show.apply(Attribute::Dimmer, 99), None);
    }

    #[test]
    fn preset_move_copy_delete_and_label() {
        let mut show = Show::demo();
        assert!(show.copy_preset(Attribute::Colour, 2, 20));
        assert_eq!(show.pool(Attribute::Colour).presets[&20].name, "Red");
        assert!(show.move_preset(Attribute::Colour, 20, 1));
        assert_eq!(show.pool(Attribute::Colour).presets[&1].name, "Red");
        assert_eq!(show.pool(Attribute::Colour).presets[&20].name, "White");
        assert!(!show.move_preset(Attribute::Colour, 500, 1));
        show.rename_preset(Attribute::Colour, 20, "Cold");
        assert_eq!(show.pool(Attribute::Colour).presets[&20].name, "Cold");
        assert!(show.delete_preset(Attribute::Colour, 20));
        assert!(!show.delete_preset(Attribute::Colour, 20));
    }

    #[test]
    fn universal_effects_follow_the_selection_selective_ones_keep_theirs() {
        let mut show = Show::demo();
        show.select(&[1, 2, 3]);
        show.new_draft(Target::Channel(Channel::Dimmer));
        assert_eq!(show.effect(DRAFT).unwrap().scope, Scope::Selective, "a draft made with a selection previews on it");
        show.effect_mut(DRAFT).unwrap().scope = Scope::Universal;
        assert!(show.store_effect(DRAFT, 5));
        assert!(show.effect(DRAFT).is_none());
        show.select(&[5, 6]);
        assert_eq!(show.effect_targets(5), vec![5, 6]);
        show.selection.clear();
        assert_eq!(show.effect_targets(5).len(), show.fixtures.len());
        show.effect_mut(5).unwrap().layers[0].target = Target::Position;
        assert_eq!(show.effect_targets(5), (1..=8).collect::<Vec<_>>());

        show.select(&[1, 11]);
        show.new_draft(Target::Channel(Channel::Dimmer));
        show.effect_mut(DRAFT).unwrap().scope = Scope::Selective;
        show.select(&[2]);
        assert_eq!(show.effect_targets(DRAFT), vec![1, 11]);
        {
            let mut layered = Effect::new(40, Target::Channel(Channel::Dimmer), vec![1]);
            layered.layers.push(crate::effects::Layer::new(Target::Channel(Channel::Shutter)));
            layered.set_layer_mode(0, Some(Scope::Selective), None, Some(vec![3]));
            layered.set_layer_mode(1, Some(Scope::Universal), Some(true), None);
            assert_eq!((layered.scope, layered.relative), (Scope::Universal, false), "mixed layers make a universal effect");
            assert_eq!(layered.fixtures_of(&layered.layers[0]), &[3]);
            assert!(layered.relative_of(&layered.layers[1]) && !layered.relative_of(&layered.layers[0]));
            let mut probe = Show::demo();
            probe.effects.push(layered);
            probe.select(&[2]);
            probe.start_effect(40, 0.0).unwrap();
            let live = probe.live(0.3);
            let dimmer = |id: u32| live.iter().find(|l| l.id == id).unwrap().dimmer;
            assert!(dimmer(3) > 0.0, "the selective dimmer layer runs on its own fixture");
            assert_eq!(dimmer(2), probe.fixture(2).unwrap().dimmer, "the dimmer layer leaves the selection alone");
        }
        assert!(show.copy_effect(5, 9));
        assert!(show.move_effect(9, 5));
        assert_eq!(show.effect(9).unwrap().layers[0].target, Target::Position);
        show.remove_effect(9);
        assert_eq!(show.effects.iter().map(|e| e.id).collect::<Vec<_>>(), vec![DRAFT, 5]);
    }

    #[test]
    fn only_attributes_the_fixtures_have() {
        let mut show = Show::empty("Small");
        let group = show.add_group("Front");
        show.add_fixtures(group, Kind::Blinder, 2, 1, None).unwrap();
        assert_eq!(show.available_targets(), vec![Target::Channel(Channel::Dimmer)]);
        show.add_fixtures(group, Kind::Spot, 1, 10, None).unwrap();
        let targets = show.available_targets();
        assert!(targets.contains(&Target::Position) && targets.contains(&Target::Channel(Channel::Gobo)));
        assert!(!targets.contains(&Target::Channel(Channel::Pan)));
    }

    #[test]
    fn deleting_a_custom_form_falls_back_to_the_first_one() {
        let mut show = Show::demo();
        show.new_draft(Target::Channel(Channel::Dimmer));
        let wave = show.add_form(false);
        let path = show.add_form(true);
        let draft = show.effect_mut(DRAFT).unwrap();
        draft.layers[0].form = Form::Custom(wave);
        draft.layers[0].path = Path::Custom(path);
        show.remove_form(wave);
        show.remove_form(path);
        assert_eq!(show.effect(DRAFT).unwrap().layers[0].form, Form::Sine);
        assert_eq!(show.effect(DRAFT).unwrap().layers[0].path, Path::Circle);
    }

    #[test]
    fn running_effects_change_the_live_look_only() {
        let mut show = Show::demo();
        show.select(&[21, 22]);
        show.new_draft(Target::Channel(Channel::Dimmer));
        let id = DRAFT;
        show.effect_mut(id).unwrap().layers[0].form = Form::Square;
        show.effect_mut(id).unwrap().layers[0].release = crate::effects::Range::single(1000.0);
        assert_eq!(show.start_effect(id, 0.0), Ok(2));
        let look = show.live(0.1);
        assert_eq!(look.iter().find(|l| l.id == 21).unwrap().dimmer, 1.0);
        assert_eq!(look.iter().find(|l| l.id == 22).unwrap().dimmer, 0.0, "second fixture is half a cycle behind");
        assert_eq!(show.fixture(21).unwrap().dimmer, 0.0);
        show.stop_effect(id, 1.0);
        show.tick(1.5);
        assert!(show.running());
        show.tick(2.0);
        assert!(!show.running());

        show.highlight = true;
        assert_eq!(show.live(3.0).iter().find(|l| l.id == 22).unwrap().colour, Color32::WHITE);
        show.highlight = false;
        show.set_blind(true);
        show.set_dimmer(0.6);
        assert_eq!(show.live(3.0).iter().find(|l| l.id == 22).unwrap().dimmer, 0.0);
        show.set_blind(false);
        assert_eq!(show.live(3.0).iter().find(|l| l.id == 22).unwrap().dimmer, 0.6);
    }

    #[test]
    fn priorities_layer_executors_and_the_programmer() {
        let mut show = Show::demo();
        let cue = |level: f32| BTreeMap::from([(1, Values { dimmer: Some(level), ..Default::default() })]);
        let layer = |priority, mode, level, values| Contribution { priority, mode, level, values };
        let dimmer = |show: &Show, layers: &[Contribution]| show.live_with(0.0, layers, &[]).iter().find(|l| l.id == 1).unwrap().dimmer;
        assert_eq!(dimmer(&show, &[]), 0.8, "the programmer shows by itself");
        let mid = layer(Priority::Mid, FaderMode::Crossfade, 1.0, cue(0.3));
        assert_eq!(dimmer(&show, std::slice::from_ref(&mid)), 0.8, "the programmer is High");
        show.clear_programmer();
        assert_eq!(dimmer(&show, std::slice::from_ref(&mid)), 0.3);
        let low = layer(Priority::Low, FaderMode::Crossfade, 1.0, cue(1.0));
        assert_eq!(dimmer(&show, &[mid.clone(), low]), 0.3, "Mid wins over Low");
        let temp = layer(Priority::High, FaderMode::Temp, 0.5, cue(1.0));
        assert_eq!(dimmer(&show, &[mid.clone(), temp]), 0.65, "a Temp fader blends over what is below");
        show.select(&[1]);
        show.set_dimmer(0.9);
        let otp = layer(Priority::Otp, FaderMode::Crossfade, 1.0, cue(0.2));
        assert_eq!(dimmer(&show, &[mid.clone(), otp]), 0.2, "OTP hides the programmer");
        let master = show.live_with(0.0, &[mid], &[(vec![1], 0.5)]).iter().find(|l| l.id == 1).unwrap().dimmer;
        assert_eq!(master, 0.45, "group masters scale the result");
        assert_eq!(show.programmer_values()[&1].dimmer, Some(0.9));
    }

    #[test]
    fn presets_know_their_fixtures_and_where_they_are_applied() {
        let mut show = Show::demo();
        assert_eq!(show.pool(Attribute::Position).presets[&1].fixtures, (1..=8).collect::<Vec<_>>());
        show.select(&[1, 2]);
        show.apply(Attribute::Colour, 2);
        assert_eq!(show.applied_preset(1, Channel::Green), Some((Attribute::Colour, 2)));
        assert!(show.preset_in_programmer(Attribute::Colour, 2));
        show.set_channel(Channel::Red, 0.5);
        assert_eq!(show.applied_preset(1, Channel::Green), None, "changing the value by hand drops the preset");
        show.store(Attribute::Colour, 30);
        assert_eq!(show.pool(Attribute::Colour).presets[&30].fixtures, vec![1, 2]);
    }

    #[test]
    fn colour_mix_effects_change_the_colour() {
        let mut show = Show::demo();
        show.select(&[11]);
        show.new_draft(Target::ColourMix);
        show.start_effect(DRAFT, 0.0).unwrap();
        let colour = show.live(0.0).iter().find(|l| l.id == 11).unwrap().colour;
        assert_eq!(colour, Color32::from_rgb(255, 30, 30));
        assert!(show.available_targets().contains(&Target::ColourMix));
    }

    #[test]
    fn function_sets_mark_the_programmer() {
        let mut show = Show::demo();
        show.select(&[1]);
        show.set_mark(Channel::Dimmer, Mark::Deactivated);
        assert_eq!(show.live(0.0)[0].dimmer, 0.0, "deactivated values do not show");
        assert_eq!(show.programmer_values()[&1].dimmer, Some(0.8), "but they are stored");
        show.set_mark(Channel::Dimmer, Mark::Remove);
        assert_eq!(show.removals(), vec![(1, Channel::Dimmer)]);
        assert_eq!(show.programmer_values()[&1].dimmer, None);
        show.release(Channel::Dimmer);
        assert_eq!((show.mark(1, Channel::Dimmer), show.fixture(1).unwrap().dimmer), (Mark::Active, 0.0));
        show.set_mark(Channel::Red, Mark::Untouched);
        assert_eq!(show.mark(1, Channel::Blue), Mark::Untouched, "colour channels go together");
    }

    #[test]
    fn dmx_follows_the_patch() {
        let show = Show::demo();
        let looks = show.live(0.0);
        let dmx = show.dmx(&looks);
        assert_eq!(dmx[&1].len(), 512);
        assert_eq!(dmx[&1][0], 204, "spot 1 dimmer at 80%");
        assert_eq!(dmx[&1][1], 128, "pan coarse at home");
        assert_eq!(dmx[&1][128], 255, "wash 11 starts at 129");
        assert_eq!(dmx[&1][160], 0, "blinder 21 at 161 is out");
    }

    #[test]
    fn all_presets_carry_every_attribute() {
        let mut show = Show::demo();
        assert_eq!(Attribute::Colour.index(), 4);
        assert_eq!(Attribute::from_index(0), Some(Attribute::All));
        show.select(&[1, 11]);
        show.apply(Attribute::Colour, 2);
        show.set_dimmer(0.3);
        assert!(show.store(Attribute::All, 1));
        show.set_dimmer(0.9);
        show.select(&[2]);
        assert_eq!(show.apply(Attribute::All, 1), Some(2), "a preset applies to its own fixtures");
        assert_eq!(show.fixture(11).unwrap().colour.name, "Red");
        assert_eq!(show.fixture(1).unwrap().dimmer, 0.3);
        show.select(&[11]);
        assert_eq!(show.apply(Attribute::All, 1), Some(1), "only the selected ones when some are selected");
    }

    #[test]
    fn store_needs_selection_and_valid_slot() {
        let mut show = Show::demo();
        assert!(!show.store(Attribute::Dimmer, 10));
        show.select(&[3]);
        show.set_dimmer(0.4);
        assert!(show.store(Attribute::Dimmer, 10));
        assert!(!show.store(Attribute::Dimmer, 1000));
        show.set_dimmer(1.0);
        show.apply(Attribute::Dimmer, 10);
        assert_eq!(show.fixtures[2].dimmer, 0.4);
    }
}

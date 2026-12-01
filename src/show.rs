use std::collections::BTreeMap;

use egui::{Color32, Pos2, pos2};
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
            ],
            Kind::Wash => &[Channel::Dimmer, Channel::Red, Channel::Green, Channel::Blue, Channel::Shutter, Channel::Zoom],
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Attribute {
    All,
    Dimmer,
    Position,
    Gobo,
    Colour,
    Beam,
    Focus,
    Control,
}

impl Attribute {
    pub const ALL: [Attribute; 8] = [
        Attribute::All,
        Attribute::Dimmer,
        Attribute::Position,
        Attribute::Gobo,
        Attribute::Colour,
        Attribute::Beam,
        Attribute::Focus,
        Attribute::Control,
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
}

impl Fixture {
    pub fn channel(&self, channel: Channel) -> f32 {
        match channel {
            Channel::Dimmer => self.dimmer,
            Channel::Pan => self.pan,
            Channel::Tilt => self.tilt,
            _ => 0.0,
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
}

pub const POOL_SIZE: u16 = 999;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool {
    pub attribute: Attribute,
    pub presets: BTreeMap<u16, Preset>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Line {
    pub colour: [u8; 3],
    pub width: f32,
    pub points: Vec<(f32, f32)>,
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
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub sequences: BTreeMap<u32, Sequence>,
    #[serde(default)]
    pub styles: BTreeMap<String, Drawing>,
    #[serde(skip)]
    pub programmer: BTreeMap<u32, Touched>,
    #[serde(skip)]
    pub highlight: bool,
    #[serde(skip)]
    pub blind: Option<(Vec<Fixture>, BTreeMap<u32, Touched>)>,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Touched {
    pub dimmer: bool,
    pub position: bool,
    pub colour: bool,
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
        }
    }
}

fn programmer_values(fixtures: &[Fixture], touched: &BTreeMap<u32, Touched>) -> BTreeMap<u32, Values> {
    fixtures
        .iter()
        .filter_map(|f| {
            let t = touched.get(&f.id)?;
            let values = Values {
                dimmer: t.dimmer.then_some(f.dimmer),
                pan: (t.position && f.kind == Kind::Spot).then_some(f.pan),
                tilt: (t.position && f.kind == Kind::Spot).then_some(f.tilt),
                colour: t.colour.then(|| f.colour.clone()),
            };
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
}

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub id: u32,
    pub kind: Kind,
    pub dimmer: f32,
    pub pan: f32,
    pub tilt: f32,
    pub colour: Color32,
    pub zoom: f32,
    pub stage: Pos2,
}

pub const TRUSSES: [(&str, f32); 3] = [("BACK TRUSS", 0.22), ("MID TRUSS", 0.52), ("FRONT TRUSS", 0.82)];

impl Show {
    pub fn demo() -> Self {
        let mut fixtures = Vec::new();
        let mut patch = Patch::new(1, 1);
        let mut add = |id: u32, group: u32, name: String, kind: Kind, dimmer: f32, colour: Colour, stage: Pos2| {
            fixtures.push(Fixture { id, name, kind, group, patch: Some(patch), dimmer, pan: 0.5, tilt: 0.5, colour, stage });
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
        let groups = ["Spots", "Washes", "Blinders"].iter().enumerate().map(|(i, name)| Group { id: i as u32 + 1, name: (*name).into() }).collect();

        let mut pools: Vec<Pool> = Attribute::ALL.iter().map(|&attribute| Pool { attribute, presets: BTreeMap::new() }).collect();
        let mut fill = |attribute: Attribute, presets: Vec<Preset>| {
            let pool = pools.iter_mut().find(|pool| pool.attribute == attribute).unwrap();
            for (i, preset) in presets.into_iter().enumerate() {
                pool.presets.insert(i as u16 + 1, preset);
            }
        };
        fill(
            Attribute::Dimmer,
            [("Out", 0.0), ("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("Full", 1.0)]
                .map(|(name, level)| Preset { name: name.into(), value: Value::Dimmer(level) })
                .into(),
        );
        fill(
            Attribute::Position,
            [("Home", 0.5, 0.5), ("Center", 0.5, 0.3), ("Singer", 0.45, 0.62), ("Drums", 0.5, 0.75), ("Crowd", 0.5, 0.1), ("Fan out", 0.2, 0.4)]
                .map(|(name, pan, tilt)| Preset { name: name.into(), value: Value::Position { pan, tilt } })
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
            .map(|c| Preset { name: c.name.clone(), value: Value::Colour(c) })
            .into(),
        );

        let views = [("Full stage", 1.0, 0.5, 0.5), ("Back truss", 2.0, 0.5, 0.22), ("Front truss", 2.0, 0.5, 0.82)]
            .into_iter()
            .enumerate()
            .map(|(i, (name, zoom, x, y))| (i as u16 + 1, StageView { name: name.into(), camera: Camera { zoom, center: pos2(x, y) } }))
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
            programmer: BTreeMap::new(),
            highlight: false,
            blind: None,
        };
        for fixture in &show.fixtures {
            show.programmer.insert(fixture.id, Touched { dimmer: true, position: false, colour: true });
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
        for pool in &mut show.pools {
            pool.presets.clear();
        }
        show.views.retain(|&n, _| n == 1);
        show
    }

    pub fn normalize(&mut self) {
        for attribute in Attribute::ALL {
            if !self.pools.iter().any(|p| p.attribute == attribute) {
                self.pools.push(Pool { attribute, presets: BTreeMap::new() });
            }
        }
        self.pools.sort_by_key(|p| p.attribute.index());
        self.effects.retain(|e| e.id != DRAFT);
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
        self.fixtures.retain(|f| f.id != id);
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
            .find(|f| f.patch.is_some_and(|p| p.universe == patch.universe && p.address <= end && patch.address <= p.last(f.kind.footprint())))
            .map(|f| f.id)
    }

    pub fn next_free_patch(&self, footprint: u16) -> Patch {
        let mut patch = Patch::new(1, 1);
        while let Some(id) = self.patch_conflict(patch, footprint, None) {
            let blocker = self.fixture(id).unwrap();
            let end = blocker.patch.unwrap().last(blocker.kind.footprint());
            patch = Patch::new(patch.universe, end).next(1, footprint);
        }
        patch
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
        for selected in &mut self.selection {
            if *selected == id {
                *selected = new_id;
            }
        }
        Ok(())
    }

    pub fn set_fixture_patch(&mut self, id: u32, patch: Option<Patch>) -> Result<(), String> {
        let footprint = self.fixture(id).ok_or("Unknown fixture")?.kind.footprint();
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

    pub fn toggle(&mut self, id: u32) {
        if let Some(index) = self.selection.iter().position(|&selected| selected == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    pub fn select(&mut self, ids: &[u32]) -> usize {
        self.selection = ids.iter().copied().filter(|id| self.fixtures.iter().any(|f| f.id == *id)).collect();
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
        let values: Vec<f32> = self.fixtures.iter().filter(|f| self.is_selected(f.id) && channel.applies(f.kind)).map(|f| f.channel(channel)).collect();
        (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
    }

    pub fn set_channel(&mut self, channel: Channel, level: f32) -> usize {
        let level = level.clamp(0.0, 1.0);
        let changed: Vec<u32> = self
            .selected_mut()
            .filter(|f| channel.applies(f.kind))
            .filter_map(|f| {
                match channel {
                    Channel::Dimmer => f.dimmer = level,
                    Channel::Pan => f.pan = level,
                    Channel::Tilt => f.tilt = level,
                    _ => return None,
                }
                Some(f.id)
            })
            .collect();
        for id in &changed {
            self.touch(*id, channel == Channel::Dimmer, channel != Channel::Dimmer, false);
        }
        changed.len()
    }

    fn touch(&mut self, id: u32, dimmer: bool, position: bool, colour: bool) {
        let touched = self.programmer.entry(id).or_default();
        touched.dimmer |= dimmer;
        touched.position |= position;
        touched.colour |= colour;
    }

    pub fn programmer_values(&self) -> BTreeMap<u32, Values> {
        programmer_values(&self.fixtures, &self.programmer)
    }

    pub fn clear_programmer(&mut self) {
        self.programmer.clear();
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
        self.group_fixtures(group).map(|f| f.id).collect()
    }

    pub fn effect(&self, id: u32) -> Option<&Effect> {
        self.effects.iter().find(|e| e.id == id)
    }

    pub fn effect_mut(&mut self, id: u32) -> Option<&mut Effect> {
        self.effects.iter_mut().find(|e| e.id == id)
    }

    pub fn available_targets(&self) -> Vec<Target> {
        let mut channels: Vec<Channel> = self.fixtures.iter().flat_map(|f| f.kind.channels().iter().copied()).collect();
        channels.sort();
        channels.dedup();
        let mut targets = Vec::new();
        for channel in channels {
            match channel {
                Channel::Pan => targets.push(Target::Position),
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
        effect.name = format!("Effect {slot}");
        self.effects.retain(|e| e.id != slot);
        if from == DRAFT {
            self.discard_draft();
        } else {
            effect.run = None;
        }
        self.effects.push(effect);
        self.effects.sort_by_key(|e| e.id);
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
        let fits = |id: &u32| self.fixture(*id).is_some_and(|f| effect.applies(f.kind));
        match effect.scope {
            Scope::Universal => {
                let picked: Vec<u32> = self.selection.iter().copied().filter(fits).collect();
                if picked.is_empty() { self.fixtures.iter().map(|f| f.id).filter(fits).collect() } else { picked }
            }
            Scope::Selective => effect.fixtures.iter().copied().filter(fits).collect(),
        }
    }

    pub fn start_effect(&mut self, id: u32, now: f64) -> Result<usize, String> {
        let fixtures = self.effect_targets(id);
        let effect = self.effect_mut(id).ok_or("Unknown effect")?;
        if fixtures.is_empty() {
            return Err(format!("No fixtures fit {}", effect.name));
        }
        let count = fixtures.len();
        effect.run = Some(Run { fixtures, started: now, released: None });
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

    pub fn toggle_effect(&mut self, id: u32, now: f64) -> Result<String, String> {
        let effect = self.effect(id).ok_or("Unknown effect")?;
        let name = effect.name.clone();
        if effect.running() {
            self.stop_effect(id, now);
            Ok(format!("{name} stopped"))
        } else {
            self.start_effect(id, now).map(|count| format!("{name} running on {count} fixtures"))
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
        }
    }

    #[cfg(test)]
    pub fn live(&self, now: f64) -> Vec<Look> {
        self.live_with(now, &[], &[])
    }

    pub fn live_with(&self, now: f64, layers: &[Contribution], masters: &[(Vec<u32>, f32)]) -> Vec<Look> {
        let (base, touched) = match &self.blind {
            Some((fixtures, touched)) => (fixtures, touched),
            None => (&self.fixtures, &self.programmer),
        };
        let mut looks: Vec<Look> =
            base.iter().map(|f| Look { id: f.id, kind: f.kind, dimmer: 0.0, pan: 0.5, tilt: 0.5, colour: Color32::WHITE, zoom: 0.5, stage: f.stage }).collect();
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
            let programmer = Contribution { priority: Priority::High, mode: FaderMode::Crossfade, level: 1.0, values: programmer_values(base, touched) };
            apply(&mut looks, &programmer);
        }
        for layer in layers.iter().filter(|l| l.priority == Priority::Otp) {
            apply(&mut looks, layer);
        }

        for effect in &self.effects {
            let Some(run) = &effect.run else { continue };
            let count = run.fixtures.len();
            for layer in &effect.layers {
                for (index, id) in run.fixtures.iter().enumerate() {
                    let Some(look) = looks.iter_mut().find(|l| l.id == *id) else { continue };
                    if !layer.target.applies(look.kind) {
                        continue;
                    }
                    let level = effect.level(layer, index, count, now);
                    let params = layer.params(index, count);
                    let degrees = layer.position(&params, now - run.started, effect.rate);
                    match layer.target {
                        Target::Position => {
                            let (x, y) = layer.point(&params, degrees, &self.forms);
                            look.pan += x / 200.0 * level;
                            look.tilt += y / 200.0 * level;
                        }
                        Target::Channel(channel) => {
                            let value = layer.value(&params, degrees, &self.forms);
                            let unit = (value + 100.0) / 200.0;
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
                                Channel::Shutter => look.dimmer *= 1.0 + (unit - 1.0) * level,
                                Channel::Zoom => look.zoom += (unit - look.zoom) * level,
                                Channel::Focus | Channel::Gobo => {}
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

    pub fn pool(&self, attribute: Attribute) -> &Pool {
        self.pools.iter().find(|pool| pool.attribute == attribute).unwrap()
    }

    fn pool_mut(&mut self, attribute: Attribute) -> &mut Pool {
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

    pub fn store_view(&mut self, number: u16, camera: Camera) {
        self.views.insert(number, StageView { name: format!("View {number}"), camera });
    }

    pub fn rename_preset(&mut self, attribute: Attribute, number: u16, name: &str) {
        if let Some(preset) = self.pool_mut(attribute).presets.get_mut(&number) {
            preset.name = name.into();
        }
    }

    pub fn apply(&mut self, attribute: Attribute, number: u16) -> Option<usize> {
        let preset = self.pool(attribute).presets.get(&number)?.clone();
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
        let changed = match preset.value {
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
        Some(changed)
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
        self.pool_mut(attribute).presets.insert(number, Preset { name: format!("{} {number}", attribute.name()), value });
        true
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
    fn all_presets_carry_every_attribute() {
        let mut show = Show::demo();
        assert_eq!(Attribute::Colour.index(), 4);
        assert_eq!(Attribute::from_index(0), Some(Attribute::All));
        show.select(&[1]);
        show.apply(Attribute::Colour, 2);
        show.set_dimmer(0.3);
        assert!(show.store(Attribute::All, 1));
        show.select(&[2, 11]);
        assert_eq!(show.apply(Attribute::All, 1), Some(2));
        assert_eq!(show.fixture(11).unwrap().colour.name, "Red");
        assert_eq!(show.fixture(2).unwrap().dimmer, 0.3);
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

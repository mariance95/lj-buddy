use std::collections::BTreeMap;

use egui::{Color32, Pos2, pos2};
use serde::{Deserialize, Serialize};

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
    Dimmer,
    Position,
    Gobo,
    Colour,
    Beam,
    Focus,
    Control,
}

impl Attribute {
    pub const ALL: [Attribute; 7] = [
        Attribute::Dimmer,
        Attribute::Position,
        Attribute::Gobo,
        Attribute::Colour,
        Attribute::Beam,
        Attribute::Focus,
        Attribute::Control,
    ];

    pub fn name(self) -> &'static str {
        match self {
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Value {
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

#[derive(Serialize, Deserialize)]
pub struct Pool {
    pub attribute: Attribute,
    pub presets: BTreeMap<u16, Preset>,
}

#[derive(Serialize, Deserialize)]
pub struct Show {
    pub name: String,
    pub groups: Vec<Group>,
    pub fixtures: Vec<Fixture>,
    #[serde(skip)]
    pub selection: Vec<u32>,
    pub pools: Vec<Pool>,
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

        Self { name: "Demo".into(), groups, fixtures, selection: Vec::new(), pools }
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
        let level = level.clamp(0.0, 1.0);
        self.selected_mut().map(|fixture| fixture.dimmer = level).count()
    }

    pub fn pool(&self, attribute: Attribute) -> &Pool {
        self.pools.iter().find(|pool| pool.attribute == attribute).unwrap()
    }

    pub fn apply(&mut self, attribute: Attribute, number: u16) -> Option<usize> {
        let preset = self.pool(attribute).presets.get(&number)?.clone();
        let changed = match preset.value {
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
            Attribute::Dimmer => Value::Dimmer(self.selected_dimmer().unwrap_or(0.0)),
            Attribute::Position => Value::Position { pan: first.pan, tilt: first.tilt },
            Attribute::Colour => Value::Colour(first.colour),
            _ => Value::Empty,
        };
        let pool = self.pools.iter_mut().find(|pool| pool.attribute == attribute).unwrap();
        pool.presets.insert(number, Preset { name: format!("{} {number}", attribute.name()), value });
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

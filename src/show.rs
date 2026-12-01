use std::collections::BTreeMap;

use egui::{Color32, Pos2, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Spot,
    Wash,
    Blinder,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Spot => "Moving spot",
            Kind::Wash => "LED wash",
            Kind::Blinder => "Blinder",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, PartialEq, Debug)]
pub struct Colour {
    pub name: String,
    pub rgb: Color32,
}

fn colour(name: &str, r: u8, g: u8, b: u8) -> Colour {
    Colour { name: name.into(), rgb: Color32::from_rgb(r, g, b) }
}

#[derive(Clone, Debug)]
pub struct Fixture {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    pub dimmer: f32,
    pub pan: f32,
    pub tilt: f32,
    pub colour: Colour,
    pub stage: Pos2,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Dimmer(f32),
    Position { pan: f32, tilt: f32 },
    Colour(Colour),
    Empty,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Preset {
    pub name: String,
    pub value: Value,
}

pub const POOL_SIZE: u16 = 999;

pub struct Pool {
    pub attribute: Attribute,
    pub presets: BTreeMap<u16, Preset>,
}

pub struct Show {
    pub name: String,
    pub fixtures: Vec<Fixture>,
    pub selection: Vec<u32>,
    pub pools: Vec<Pool>,
}

pub const TRUSSES: [(&str, f32); 3] = [("BACK TRUSS", 0.22), ("MID TRUSS", 0.52), ("FRONT TRUSS", 0.82)];

impl Show {
    pub fn demo() -> Self {
        let mut fixtures = Vec::new();
        let mut add = |id: u32, name: String, kind: Kind, dimmer: f32, colour: Colour, stage: Pos2| {
            fixtures.push(Fixture { id, name, kind, dimmer, pan: 0.5, tilt: 0.5, colour, stage });
        };
        for i in 0..8u32 {
            let x = 0.14 + i as f32 * 0.103;
            add(i + 1, format!("Spot {}", i + 1), Kind::Spot, 0.8, colour("Amber", 255, 176, 0), pos2(x, TRUSSES[0].1));
        }
        for (i, x) in [0.2, 0.38, 0.62, 0.8].into_iter().enumerate() {
            let side = if i < 2 { "L" } else { "R" };
            let name = format!("Wash {side}{}", i % 2 + 1);
            add(11 + i as u32, name, Kind::Wash, 1.0, colour("Sky", 92, 203, 255), pos2(x, TRUSSES[1].1));
        }
        for (i, x) in [0.3, 0.45, 0.55, 0.7].into_iter().enumerate() {
            add(21 + i as u32, format!("Blinder {}", i + 1), Kind::Blinder, 0.0, colour("Warm", 255, 222, 170), pos2(x, TRUSSES[2].1));
        }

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

        Self { name: "Demo".into(), fixtures, selection: Vec::new(), pools }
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

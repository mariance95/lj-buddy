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

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Colour {
    pub name: &'static str,
    pub rgb: Color32,
}

pub const AMBER: Colour = Colour { name: "Amber", rgb: Color32::from_rgb(255, 176, 0) };
pub const SKY: Colour = Colour { name: "Sky", rgb: Color32::from_rgb(92, 203, 255) };
pub const WARM: Colour = Colour { name: "Warm", rgb: Color32::from_rgb(255, 222, 170) };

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

pub struct Show {
    pub name: String,
    pub fixtures: Vec<Fixture>,
    pub selection: Vec<u32>,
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
            add(i + 1, format!("Spot {}", i + 1), Kind::Spot, 0.8, AMBER, pos2(x, TRUSSES[0].1));
        }
        for (i, x) in [0.2, 0.38, 0.62, 0.8].into_iter().enumerate() {
            let side = if i < 2 { "L" } else { "R" };
            let name = format!("Wash {side}{}", i % 2 + 1);
            add(11 + i as u32, name, Kind::Wash, 1.0, SKY, pos2(x, TRUSSES[1].1));
        }
        for (i, x) in [0.3, 0.45, 0.55, 0.7].into_iter().enumerate() {
            add(21 + i as u32, format!("Blinder {}", i + 1), Kind::Blinder, 0.0, WARM, pos2(x, TRUSSES[2].1));
        }
        Self { name: "Demo".into(), fixtures, selection: Vec::new() }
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

    pub fn selected_dimmer(&self) -> Option<f32> {
        let levels: Vec<f32> = self.fixtures.iter().filter(|f| self.is_selected(f.id)).map(|f| f.dimmer).collect();
        (!levels.is_empty()).then(|| levels.iter().sum::<f32>() / levels.len() as f32)
    }

    pub fn set_dimmer(&mut self, level: f32) -> usize {
        let level = level.clamp(0.0, 1.0);
        let mut changed = 0;
        for fixture in self.fixtures.iter_mut().filter(|f| self.selection.contains(&f.id)) {
            fixture.dimmer = level;
            changed += 1;
        }
        changed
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
}

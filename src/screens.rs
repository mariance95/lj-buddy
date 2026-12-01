use serde::{Deserialize, Serialize};

use crate::show::Attribute;

pub const COLUMNS: u8 = 16;
pub const ROWS: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum View {
    Pool(Attribute),
    Fixtures,
    Stage,
    Programmer,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Pool(attribute) => attribute.name(),
            View::Fixtures => "Fixture sheet",
            View::Stage => "Stage view",
            View::Programmer => "Programmer",
        }
    }

    pub fn min_size(self) -> (u8, u8) {
        match self {
            View::Pool(_) => (1, 1),
            View::Fixtures => (5, 3),
            View::Stage => (4, 3),
            View::Programmer => (4, 4),
        }
    }

    pub fn default_size(self) -> (u8, u8) {
        match self {
            View::Pool(_) => (8, 2),
            View::Fixtures => (8, 4),
            View::Stage => (8, 4),
            View::Programmer => (4, 5),
        }
    }

    pub fn fits(self, w: u8, h: u8) -> bool {
        let (min_w, min_h) = self.min_size();
        w >= min_w && h >= min_h && (w as u16 * h as u16) >= 2
    }
}

pub struct Category {
    pub name: &'static str,
    pub views: Vec<View>,
}

pub fn categories() -> Vec<Category> {
    vec![
        Category { name: "Pools", views: Attribute::ALL.iter().map(|&a| View::Pool(a)).collect() },
        Category { name: "Fixtures", views: vec![View::Fixtures, View::Stage] },
        Category { name: "Programming", views: vec![View::Programmer] },
    ]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Area {
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

impl Area {
    pub fn contains(self, x: u8, y: u8) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    fn overlaps(self, other: Area) -> bool {
        self.x < other.x + other.w && other.x < self.x + self.w && self.y < other.y + other.h && other.y < self.y + self.h
    }

    fn inside_screen(self) -> bool {
        self.w > 0 && self.h > 0 && self.x + self.w <= COLUMNS && self.y + self.h <= ROWS
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub view: View,
    pub area: Area,
    pub scroll: u16,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Screen {
    pub panels: Vec<Panel>,
}

impl Screen {
    pub fn panel_at(&self, x: u8, y: u8) -> Option<usize> {
        self.panels.iter().position(|panel| panel.area.contains(x, y))
    }

    pub fn is_free(&self, area: Area, ignore: Option<usize>) -> bool {
        area.inside_screen() && self.panels.iter().enumerate().all(|(i, panel)| Some(i) == ignore || !panel.area.overlaps(area))
    }

    pub fn place(&mut self, view: View, x: u8, y: u8) -> bool {
        let (want_w, want_h) = view.default_size();
        let mut best: Option<Area> = None;
        for h in (1..=want_h).rev() {
            for w in (1..=want_w).rev() {
                let area = Area { x, y, w, h };
                if view.fits(w, h) && self.is_free(area, None) && best.is_none_or(|b| w as u16 * h as u16 > b.w as u16 * b.h as u16) {
                    best = Some(area);
                }
            }
        }
        match best {
            Some(area) => {
                self.panels.push(Panel { view, area, scroll: 0 });
                true
            }
            None => false,
        }
    }

    pub fn try_move(&mut self, index: usize, x: u8, y: u8) -> bool {
        let area = Area { x, y, ..self.panels[index].area };
        self.update(index, area)
    }

    pub fn try_resize(&mut self, index: usize, w: u8, h: u8) -> bool {
        let area = Area { w, h, ..self.panels[index].area };
        self.panels[index].view.fits(w, h) && self.update(index, area)
    }

    fn update(&mut self, index: usize, area: Area) -> bool {
        let ok = self.is_free(area, Some(index));
        if ok {
            self.panels[index].area = area;
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pools_need_two_cells() {
        let pool = View::Pool(Attribute::Dimmer);
        assert!(!pool.fits(1, 1));
        assert!(pool.fits(2, 1));
        assert!(pool.fits(1, 2));
        assert!(!View::Programmer.fits(3, 4));
    }

    #[test]
    fn place_shrinks_to_free_space() {
        let mut screen = Screen::default();
        assert!(screen.place(View::Pool(Attribute::Dimmer), 0, 0));
        assert_eq!(screen.panels[0].area, Area { x: 0, y: 0, w: 8, h: 2 });
        assert!(screen.place(View::Pool(Attribute::Colour), 14, 7));
        assert_eq!(screen.panels[1].area, Area { x: 14, y: 7, w: 2, h: 1 });
        assert!(!screen.place(View::Pool(Attribute::Gobo), 15, 7));
        assert!(!screen.place(View::Fixtures, 12, 6));
    }

    #[test]
    fn move_and_resize_avoid_overlaps() {
        let mut screen = Screen::default();
        screen.place(View::Pool(Attribute::Dimmer), 0, 0);
        screen.place(View::Pool(Attribute::Colour), 0, 2);
        assert!(!screen.try_move(1, 0, 1));
        assert!(screen.try_move(1, 8, 0));
        assert!(!screen.try_resize(0, 9, 2));
        assert!(screen.try_resize(0, 8, 4));
        assert!(!screen.try_resize(0, 1, 1));
        assert!(!screen.try_move(0, 10, 6));
    }
}

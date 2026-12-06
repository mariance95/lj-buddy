use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::playback::Executor;
use crate::show::{Attribute, Drawing};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub rows: u8,
    pub columns: u8,
}

impl Grid {
    pub const OPTIONS: [Grid; 4] = [Grid::new(8, 12), Grid::new(8, 16), Grid::new(12, 16), Grid::new(18, 22)];

    pub const fn new(rows: u8, columns: u8) -> Self {
        Self { rows, columns }
    }

    pub fn label(self) -> String {
        format!("{}x{}", self.rows, self.columns)
    }

    fn scale(self, base: u8, columns: bool) -> u8 {
        let (size, reference) = if columns { (self.columns, 16) } else { (self.rows, 8) };
        ((base as u16 * size as u16).div_ceil(reference)) as u8
    }
}

impl Default for Grid {
    fn default() -> Self {
        Grid::new(8, 16)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum View {
    Pool(Attribute),
    Fixtures,
    Stage,
    Programmer,
    Stage3d,
    GroupPool,
    EffectPool,
    PagePool,
    SequencePool,
    CameraPool,
    StagePool,
    ActionPool,
    IconPool,
    FilterPool,
    WorldPool,
    TrickPool,
    TimerPool,
    AgendaPool,
    ProfilePool,
    ImagePool,
    GelPool,
    TimecodePool,
    CueSheet,
    SequenceSheet,
    EffectSheet,
    PresetSheet,
    DmxSheet,
    Clock,
    Controls,
    ColourPicker,
    EffectEditor,
    Wheels,
    /// A playback screen in a window: option is the fader screen + 1 (0 = the first one).
    PlaybackFaders,
    PlaybackButtons,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PoolKind {
    Preset(Attribute),
    Groups,
    Effects,
    Pages,
    Sequences,
    Views,
    Stages,
    Actions,
    Icons,
    Filters,
    Worlds,
    Tricks,
    Timers,
    Agenda,
    Profiles,
    Images,
    Gels,
    Timecode,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Pool(attribute) => attribute.name(),
            View::Fixtures => "Fixture sheet",
            View::Stage => "2D view",
            View::Stage3d => "Stage view",
            View::Programmer => "Command",
            View::GroupPool => "Groups",
            View::EffectPool => "Effects",
            View::PagePool => "Pages",
            View::SequencePool => "Sequences",
            View::CameraPool => "Views",
            View::StagePool => "Stage Views",
            View::ActionPool => "Actions",
            View::IconPool => "Icons",
            View::FilterPool => "Filters",
            View::WorldPool => "Worlds",
            View::TrickPool => "LJTricks",
            View::TimerPool => "Timers",
            View::AgendaPool => "Agenda",
            View::ProfilePool => "DMX Profiles",
            View::ImagePool => "Images",
            View::GelPool => "Gels",
            View::TimecodePool => "Timecode",
            View::CueSheet => "Cue sheet",
            View::SequenceSheet => "Sequence sheet",
            View::EffectSheet => "Effects sheet",
            View::PresetSheet => "Preset sheet",
            View::DmxSheet => "DMX sheet",
            View::Clock => "System time",
            View::Controls => "Attribute controls",
            View::ColourPicker => "Color picker",
            View::EffectEditor => "Effect editor",
            View::Wheels => "Wheels",
            View::PlaybackFaders => "Faders",
            View::PlaybackButtons => "Buttons",
        }
    }

    pub fn pool(self) -> Option<PoolKind> {
        match self {
            View::Pool(attribute) => Some(PoolKind::Preset(attribute)),
            View::GroupPool => Some(PoolKind::Groups),
            View::EffectPool => Some(PoolKind::Effects),
            View::PagePool => Some(PoolKind::Pages),
            View::SequencePool => Some(PoolKind::Sequences),
            View::CameraPool => Some(PoolKind::Views),
            View::StagePool => Some(PoolKind::Stages),
            View::ActionPool => Some(PoolKind::Actions),
            View::IconPool => Some(PoolKind::Icons),
            View::FilterPool => Some(PoolKind::Filters),
            View::WorldPool => Some(PoolKind::Worlds),
            View::TrickPool => Some(PoolKind::Tricks),
            View::TimerPool => Some(PoolKind::Timers),
            View::AgendaPool => Some(PoolKind::Agenda),
            View::ProfilePool => Some(PoolKind::Profiles),
            View::ImagePool => Some(PoolKind::Images),
            View::GelPool => Some(PoolKind::Gels),
            View::TimecodePool => Some(PoolKind::Timecode),
            _ => None,
        }
    }

    fn base_min_size(self) -> (u8, u8) {
        match self {
            _ if self.pool().is_some() => (1, 1),
            View::Stage | View::Stage3d => (4, 3),
            View::Clock => (3, 1),
            View::Controls => (2, 2),
            View::ColourPicker => (4, 4),
            View::Programmer => (4, 4),
            _ => (5, 3),
        }
    }

    fn base_default_size(self) -> (u8, u8) {
        match self {
            _ if self.pool().is_some() => (8, 2),
            View::Programmer => (4, 5),
            View::Clock => (6, 2),
            _ => (8, 4),
        }
    }

    pub fn min_size(self, grid: Grid) -> (u8, u8) {
        let (w, h) = self.base_min_size();
        if self.pool().is_some() { (w, h) } else { (grid.scale(w, true), grid.scale(h, false)) }
    }

    pub fn default_size(self, grid: Grid) -> (u8, u8) {
        let (w, h) = self.base_default_size();
        (grid.scale(w, true).min(grid.columns), grid.scale(h, false).min(grid.rows))
    }

    pub fn fits(self, w: u8, h: u8, grid: Grid) -> bool {
        let (min_w, min_h) = self.min_size(grid);
        // A pool may be one square: it becomes a button that opens its grid.
        w >= min_w && h >= min_h && (self.pool().is_some() || (w as u16 * h as u16) >= 2)
    }
}

pub struct Category {
    pub name: &'static str,
    pub views: Vec<View>,
}

pub fn categories() -> Vec<Category> {
    vec![
        Category { name: "Presets", views: Attribute::ALL.iter().map(|&a| View::Pool(a)).collect() },
        Category { name: "Pools", views: vec![View::EffectPool, View::CameraPool, View::StagePool, View::GroupPool, View::PagePool, View::SequencePool, View::ActionPool, View::IconPool, View::FilterPool, View::WorldPool, View::TrickPool, View::TimerPool, View::AgendaPool, View::ProfilePool, View::ImagePool, View::GelPool, View::TimecodePool] },
        Category { name: "Sheets", views: vec![View::Fixtures, View::CueSheet, View::SequenceSheet, View::EffectSheet, View::PresetSheet, View::DmxSheet] },
        Category { name: "Playbacks", views: vec![View::PlaybackFaders, View::PlaybackButtons] },
        Category { name: "Others", views: vec![View::ColourPicker, View::EffectEditor, View::Stage, View::Stage3d] },
        Category { name: "System", views: vec![View::Clock, View::Controls, View::Programmer, View::Wheels] },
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

    fn inside(self, grid: Grid) -> bool {
        self.w > 0 && self.h > 0 && self.x + self.w <= grid.columns && self.y + self.h <= grid.rows
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub view: View,
    pub area: Area,
    pub scroll: u16,
    #[serde(default)]
    pub option: u16,
    #[serde(default)]
    pub columns: u16,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Screen {
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A drawing shown on the screen button instead of the layout preview.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Drawing>,
}

pub const SCREENS_PER_PAGE: usize = 9;
/// Screens of a page are a pool: 1.1 to 1.999.
pub const SCREEN_MAX: usize = 999;
/// Each extra display shows a block of ten screens: 1.10 to 1.19, 1.20 to 1.29…
pub const DISPLAY_SCREENS: usize = 10;

/// An extra window of the console. The main display is not stored: it always shows 1.1 to 1.9.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Display {
    pub id: u32,
    pub name: String,
    /// The first screen it shows: 10 for 1.10 to 1.19.
    pub first: u16,
    /// Whether its window is open; closing the window keeps the display.
    #[serde(default = "open_display")]
    pub open: bool,
}

fn open_display() -> bool {
    true
}

impl Display {
    /// Indexes into a page's screens.
    pub fn screens(&self) -> std::ops::Range<usize> {
        let start = self.first as usize - 1;
        start..(start + DISPLAY_SCREENS).min(SCREEN_MAX)
    }

    /// The next display: the first free block of ten screens, named after it (1.10 is Display 2).
    pub fn next(displays: &[Display]) -> Option<Display> {
        let first = (1..=(SCREEN_MAX / DISPLAY_SCREENS) as u16).map(|block| block * DISPLAY_SCREENS as u16).find(|f| displays.iter().all(|d| d.first != *f))?;
        let id = displays.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        Some(Display { id, name: format!("Display {}", first / DISPLAY_SCREENS as u16 + 1), first, open: true })
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub screens: Vec<Screen>,
    #[serde(default)]
    pub levels: BTreeMap<u32, f32>,
    #[serde(default)]
    pub executors: BTreeMap<u32, Executor>,
    #[serde(default)]
    pub tablet: Vec<Screen>,
    #[serde(default)]
    pub phone: Vec<Screen>,
}

impl Page {
    pub fn new(number: u16) -> Self {
        Self {
            name: format!("Page {number}"),
            screens: vec![Screen::default(); SCREENS_PER_PAGE],
            levels: BTreeMap::new(),
            executors: BTreeMap::new(),
            tablet: Vec::new(),
            phone: Vec::new(),
        }
    }

    pub fn screens_for(&self, device: Device) -> &Vec<Screen> {
        match device {
            Device::Console => &self.screens,
            Device::Tablet => &self.tablet,
            Device::Phone => &self.phone,
        }
    }

    pub fn screens_for_mut(&mut self, device: Device) -> &mut Vec<Screen> {
        match device {
            Device::Console => &mut self.screens,
            Device::Tablet => &mut self.tablet,
            Device::Phone => &mut self.phone,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Device {
    #[default]
    Console,
    Tablet,
    Phone,
}

impl Device {
    pub fn name(self) -> &'static str {
        match self {
            Device::Console => "Console",
            Device::Tablet => "Tablet",
            Device::Phone => "Phone",
        }
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn grid_options(self) -> Vec<Grid> {
        match self {
            Device::Console => Grid::OPTIONS.to_vec(),
            Device::Tablet => vec![Grid::new(6, 8), Grid::new(8, 12), Grid::new(12, 16)],
            Device::Phone => vec![Grid::new(6, 3), Grid::new(9, 4), Grid::new(12, 6)],
        }
    }

    pub fn aspect(self) -> f32 {
        match self {
            Device::Console => 0.0,
            Device::Tablet => 1.52,
            Device::Phone => 0.43,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceGrids {
    pub tablet: Grid,
    pub phone: Grid,
}

impl Default for DeviceGrids {
    fn default() -> Self {
        Self { tablet: Grid::new(8, 12), phone: Grid::new(9, 4) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FaderScreen {
    Faders { count: u8 },
    Buttons { groups: u8, per_group: u8 },
}

impl FaderScreen {
    pub const FADER_COUNTS: [u8; 6] = [4, 8, 12, 16, 20, 24];
    pub const GROUP_COUNTS: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    pub const BUTTON_COUNTS: [u8; 4] = [4, 8, 16, 32];
    pub const FADER_GROUP: u8 = 4;

    pub fn faders() -> Self {
        FaderScreen::Faders { count: 12 }
    }

    pub fn buttons() -> Self {
        FaderScreen::Buttons { groups: 6, per_group: 16 }
    }

    pub fn count(self) -> u32 {
        match self {
            FaderScreen::Faders { count } => count as u32,
            FaderScreen::Buttons { groups, per_group } => groups as u32 * per_group as u32,
        }
    }
}

#[cfg(test)]
mod display_tests {
    use super::Display;

    #[test]
    fn displays_take_free_blocks_of_ten() {
        let first = Display::next(&[]).unwrap();
        assert_eq!((first.first, first.name.as_str()), (10, "Display 2"));
        let third = Display { id: 7, name: "Display 4".into(), first: 30, open: true };
        let next = Display::next(&[first, third]).unwrap();
        assert_eq!((next.id, next.first, next.name.as_str()), (8, 20, "Display 3"));
        let full: Vec<Display> = (1..=99).map(|b| Display { id: b, name: String::new(), first: b as u16 * 10, open: false }).collect();
        assert!(Display::next(&full).is_none(), "screens end at 1.999");
        assert_eq!(full[98].screens(), 989..999);
    }
}

pub fn first_index(screens: &[FaderScreen], screen: usize) -> u32 {
    screens[..screen].iter().map(|s| s.count()).sum::<u32>() + 1
}

fn scale_edge(edge: u8, from: u8, to: u8) -> u8 {
    ((edge as u32 * to as u32 + from as u32 / 2) / from as u32) as u8
}

impl Screen {
    pub fn panel_at(&self, x: u8, y: u8) -> Option<usize> {
        self.panels.iter().position(|panel| panel.area.contains(x, y))
    }

    pub fn is_free(&self, area: Area, ignore: Option<usize>, grid: Grid) -> bool {
        area.inside(grid) && self.panels.iter().enumerate().all(|(i, panel)| Some(i) == ignore || !panel.area.overlaps(area))
    }

    pub fn place(&mut self, view: View, x: u8, y: u8, grid: Grid) -> bool {
        let (want_w, want_h) = view.default_size(grid);
        let mut best: Option<Area> = None;
        for h in (1..=want_h).rev() {
            for w in (1..=want_w).rev() {
                let area = Area { x, y, w, h };
                if view.fits(w, h, grid) && self.is_free(area, None, grid) && best.is_none_or(|b| w as u16 * h as u16 > b.w as u16 * b.h as u16) {
                    best = Some(area);
                }
            }
        }
        match best {
            Some(area) => {
                self.panels.push(Panel { view, area, scroll: 0, option: 0, columns: 0 });
                true
            }
            None => false,
        }
    }

    pub fn try_move(&mut self, index: usize, x: u8, y: u8, grid: Grid) -> bool {
        let area = Area { x, y, ..self.panels[index].area };
        self.update(index, area, grid)
    }

    pub fn try_resize(&mut self, index: usize, w: u8, h: u8, grid: Grid) -> bool {
        let area = Area { w, h, ..self.panels[index].area };
        self.panels[index].view.fits(w, h, grid) && self.update(index, area, grid)
    }

    fn update(&mut self, index: usize, area: Area, grid: Grid) -> bool {
        let ok = self.is_free(area, Some(index), grid);
        if ok {
            self.panels[index].area = area;
        }
        ok
    }

    pub fn rescale(&mut self, from: Grid, to: Grid) {
        let scaled: Vec<Panel> = self
            .panels
            .iter()
            .map(|panel| {
                let a = panel.area;
                let (x, y) = (scale_edge(a.x, from.columns, to.columns), scale_edge(a.y, from.rows, to.rows));
                let right = scale_edge(a.x + a.w, from.columns, to.columns);
                let bottom = scale_edge(a.y + a.h, from.rows, to.rows);
                Panel { area: Area { x, y, w: right - x, h: bottom - y }, ..panel.clone() }
            })
            .collect();
        self.panels.clear();
        for mut panel in scaled {
            let a = &mut panel.area;
            if a.w == 0 {
                a.w = 1;
                a.x = a.x.min(to.columns - 1);
            }
            if a.h == 0 {
                a.h = 1;
                a.y = a.y.min(to.rows - 1);
            }
            if a.w as u16 * a.h as u16 == 1 {
                let candidates = [
                    Area { w: 2, ..*a },
                    Area { x: a.x.saturating_sub(1), w: 2, ..*a },
                    Area { h: 2, ..*a },
                    Area { y: a.y.saturating_sub(1), h: 2, ..*a },
                ];
                if let Some(&found) = candidates.iter().find(|&&c| self.is_free(c, None, to)) {
                    *a = found;
                }
            }
            if self.is_free(panel.area, None, to) {
                self.panels.push(panel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid::new(8, 16);

    #[test]
    fn pools_fit_one_cell() {
        let pool = View::Pool(Attribute::Dimmer);
        assert!(pool.fits(1, 1, GRID));
        assert!(pool.fits(2, 1, GRID));
        assert!(pool.fits(1, 2, GRID));
        assert!(!View::Programmer.fits(3, 4, GRID));
        let banks = [FaderScreen::faders(), FaderScreen::buttons(), FaderScreen::Faders { count: 4 }];
        assert_eq!((first_index(&banks, 0), first_index(&banks, 1), first_index(&banks, 2)), (1, 13, 109));
    }

    #[test]
    fn sizes_follow_the_grid() {
        let big = Grid::new(18, 22);
        assert_eq!(View::Fixtures.min_size(big), (7, 7));
        assert_eq!(View::Pool(Attribute::Gobo).min_size(big), (1, 1));
        assert_eq!(View::Pool(Attribute::Gobo).default_size(Grid::new(8, 12)), (6, 2));
        assert_eq!(View::Fixtures.default_size(GRID), (8, 4));
    }

    #[test]
    fn place_shrinks_to_free_space() {
        let mut screen = Screen::default();
        assert!(screen.place(View::Pool(Attribute::Dimmer), 0, 0, GRID));
        assert_eq!(screen.panels[0].area, Area { x: 0, y: 0, w: 8, h: 2 });
        assert!(screen.place(View::Pool(Attribute::Colour), 14, 7, GRID));
        assert_eq!(screen.panels[1].area, Area { x: 14, y: 7, w: 2, h: 1 });
        assert!(!screen.place(View::Pool(Attribute::Gobo), 15, 7, GRID));
        assert!(!screen.place(View::Fixtures, 12, 6, GRID));
    }

    #[test]
    fn move_and_resize_avoid_overlaps() {
        let mut screen = Screen::default();
        screen.place(View::Pool(Attribute::Dimmer), 0, 0, GRID);
        screen.place(View::Pool(Attribute::Colour), 0, 2, GRID);
        assert!(!screen.try_move(1, 0, 1, GRID));
        assert!(screen.try_move(1, 8, 0, GRID));
        assert!(!screen.try_resize(0, 9, 2, GRID));
        assert!(screen.try_resize(0, 8, 4, GRID));
        // A pool may shrink to one square: it becomes a button that opens its grid.
        assert!(screen.try_resize(0, 1, 1, GRID));
        assert!(screen.try_resize(0, 8, 4, GRID));
        assert!(!screen.try_move(0, 10, 6, GRID));
    }

    #[test]
    fn rescale_keeps_every_panel_without_overlaps() {
        let mut screen = Screen::default();
        screen.place(View::Pool(Attribute::Dimmer), 0, 0, GRID);
        screen.place(View::Pool(Attribute::Colour), 8, 0, GRID);
        screen.place(View::Fixtures, 0, 2, GRID);
        screen.place(View::Pool(Attribute::Gobo), 14, 7, GRID);
        let original = screen.clone();
        for grid in Grid::OPTIONS {
            let mut copy = original.clone();
            copy.rescale(GRID, grid);
            assert_eq!(copy.panels.len(), 4, "{}", grid.label());
            for (i, panel) in copy.panels.iter().enumerate() {
                assert!(copy.is_free(panel.area, Some(i), grid), "{} {i}", grid.label());
                assert!(panel.area.w as u16 * panel.area.h as u16 >= 2);
            }
        }
        let mut big = original.clone();
        big.rescale(GRID, Grid::new(18, 22));
        assert_eq!(big.panels[2].area, Area { x: 0, y: 5, w: 11, h: 9 });
        big.rescale(Grid::new(18, 22), GRID);
        assert_eq!(big, original);
    }
}

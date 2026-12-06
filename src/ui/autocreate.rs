//! Auto Create: groups, worlds, presets and channel pages made from the patch in one go.

use std::collections::BTreeMap;

use egui::{RichText, Ui, vec2};

use super::Console;
use super::setup::{Entry, Field, value_button, value_steps};
use super::setup_pages::section;
use crate::effects::Channel;
use crate::playback::{Assignment, Values};
use crate::show::{Attribute, Colour, Fixture, POOL_SIZE, PoolGroup, Preset, Show, Value, World};
use crate::theme::{ACCENT, DIM};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum AutoTab {
    #[default]
    Group,
    World,
    Preset,
    Additional,
    Reference,
    Pages,
}

impl AutoTab {
    const ALL: [AutoTab; 6] = [AutoTab::Group, AutoTab::World, AutoTab::Preset, AutoTab::Additional, AutoTab::Reference, AutoTab::Pages];

    fn name(self) -> &'static str {
        match self {
            AutoTab::Group => "Group",
            AutoTab::World => "World",
            AutoTab::Preset => "Preset",
            AutoTab::Additional => "Additional Presets",
            AutoTab::Reference => "Create Preset Reference",
            AutoTab::Pages => "Channel Pages",
        }
    }

    /// The tabs that also list the fixtures one by one.
    fn singles(self) -> bool {
        matches!(self, AutoTab::Group | AutoTab::World | AutoTab::Reference | AutoTab::Pages)
    }
}

/// The numbers of Auto Create, kept while the console runs.
pub(super) const NUMBER_NAMES: [&str; 8] = ["Start at Group", "Start at World", "Amount Hue", "Amount Saturation", "Dimmer Increment", "Start at Page", "Start at Fader", "Page Width"];
pub(super) const NUMBER_RANGES: [(u32, u32); 8] = [(1, POOL_SIZE as u32), (1, POOL_SIZE as u32), (1, 72), (1, 10), (1, 100), (1, 999), (1, 999), (1, 100)];

pub(super) struct AutoCreate {
    tab: AutoTab,
    /// The fixture types picked on the left (none: all of them).
    types: Vec<String>,
    /// Fixtures picked one by one (none: every fixture of the picked types).
    singles: Vec<u32>,
    pub(super) numbers: [u32; 8],
    overwrite: bool,
    hue_first: bool,
    sub_names: bool,
}

impl Default for AutoCreate {
    fn default() -> Self {
        Self { tab: AutoTab::Group, types: Vec::new(), singles: Vec::new(), numbers: [1, 1, 12, 4, 10, 1, 1, 15], overwrite: false, hue_first: true, sub_names: false }
    }
}

/// A fixture type of the patch, cells left out: the imported type and mode, or the built-in kind.
fn base_key(fixture: &Fixture) -> String {
    match &fixture.typed {
        Some(typed) => format!("{} · {}", typed.fixture_type, typed.mode),
        None => format!("{:?}", fixture.kind),
    }
}

fn base_name(fixture: &Fixture) -> String {
    match &fixture.typed {
        Some(typed) => format!("{} ({})", typed.fixture_type, typed.mode),
        None => fixture.kind.label().to_string(),
    }
}

fn is_cell(fixture: &Fixture) -> bool {
    fixture.typed.as_ref().is_some_and(|t| t.parent.is_some())
}

/// The fixture types of the patch with their fixtures, in patch order.
fn base_groups(show: &Show) -> Vec<(String, String, Vec<u32>)> {
    let mut groups: Vec<(String, String, Vec<u32>)> = Vec::new();
    for fixture in show.fixtures.iter().filter(|f| !is_cell(f)) {
        let key = base_key(fixture);
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(group) => group.2.push(fixture.id),
            None => groups.push((key, base_name(fixture), vec![fixture.id])),
        }
    }
    groups
}

/// A line of a list: framed, filled when picked.
fn list_item(ui: &mut Ui, on: bool, text: &str, height: f32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).color(if on { crate::theme::INK } else { crate::theme::TEXT() }))
            .fill(if on { ACCENT } else { crate::theme::BG() })
            .stroke(egui::Stroke::new(crate::theme::line(1.0), if on { ACCENT } else { crate::theme::LINE() }))
            .min_size(vec2(ui.available_width(), height)),
    )
}

impl Console {
    /// The fixtures Auto Create works on: the ones picked one by one, else every fixture of the picked types (all with none picked).
    fn auto_fixtures(&self, cells: bool) -> Vec<u32> {
        let parent = |f: &Fixture| f.typed.as_ref().and_then(|t| t.parent).unwrap_or(f.id);
        self.show
            .fixtures
            .iter()
            .filter(|f| cells || !is_cell(f))
            .filter(|f| self.auto.types.is_empty() || self.auto.types.contains(&base_key(f)))
            .filter(|f| self.auto.singles.is_empty() || self.auto.singles.contains(&parent(f)))
            .map(|f| f.id)
            .collect()
    }

    pub(super) fn setup_auto_create(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for tab in AutoTab::ALL {
                if super::option_button(ui, self.auto.tab == tab, tab.name(), vec2(170.0, 44.0)).clicked() {
                    self.auto.tab = tab;
                }
            }
        });
        ui.add_space(10.0);
        let tab = self.auto.tab;
        let groups = base_groups(&self.show);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            section(ui, "Fixture Types · none picked: all", 330.0, |ui| {
                egui::ScrollArea::vertical().id_salt("auto-types").max_height(340.0).min_scrolled_height(340.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if groups.is_empty() {
                        ui.label(RichText::new("Patch fixtures first").color(DIM()));
                    }
                    for (key, name, ids) in &groups {
                        let on = self.auto.types.contains(key);
                        let response = list_item(ui, on, &format!("{name}  ·  {}", ids.len()), 40.0);
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Type {name}")));
                        if response.clicked() {
                            if on {
                                self.auto.types.retain(|k| k != key);
                            } else {
                                self.auto.types.push(key.clone());
                            }
                            self.auto.singles.clear();
                        }
                    }
                });
            });
            if tab.singles() {
                section(ui, "Select Single Fixtures · none: all", 330.0, |ui| {
                    let listed: Vec<(u32, String)> = self
                        .show
                        .fixtures
                        .iter()
                        .filter(|f| !is_cell(f) && (self.auto.types.is_empty() || self.auto.types.contains(&base_key(f))))
                        .map(|f| (f.id, format!("{}  {}", f.label(), f.name)))
                        .collect();
                    egui::ScrollArea::vertical().id_salt("auto-singles").max_height(340.0).min_scrolled_height(340.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for (id, text) in listed {
                            let on = self.auto.singles.contains(&id);
                            let response = list_item(ui, on, &text, 36.0);
                            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Single {text}")));
                            if response.clicked() {
                                if on {
                                    self.auto.singles.retain(|i| *i != id);
                                } else {
                                    self.auto.singles.push(id);
                                }
                            }
                        }
                    });
                });
            }
            if matches!(tab, AutoTab::Preset | AutoTab::Reference) {
                return;
            }
            section(ui, "Options", 420.0, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match tab {
                    AutoTab::Group => self.auto_number(ui, 0),
                    AutoTab::World => self.auto_number(ui, 1),
                    AutoTab::Additional => {
                        ui.label(RichText::new("Create global mixcolor presets").strong().color(ACCENT));
                        ui.horizontal(|ui| {
                            self.auto_number(ui, 2);
                            self.auto_number(ui, 3);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Sort by").color(DIM()));
                                let text = if self.auto.hue_first { "Hue" } else { "Saturation" };
                                let response = value_button(ui, text, "Sort by".into(), vec2(160.0, 44.0));
                                if response.clicked() {
                                    self.auto.hue_first = !self.auto.hue_first;
                                }
                            });
                        });
                        ui.separator();
                        ui.label(RichText::new("Create universal dimmer presets").strong().color(ACCENT));
                        self.auto_number(ui, 4);
                    }
                    AutoTab::Pages => {
                        self.auto_number(ui, 5);
                        self.auto_number(ui, 6);
                        self.auto_number(ui, 7);
                    }
                    AutoTab::Preset | AutoTab::Reference => {}
                }
            });
        });
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let button = |ui: &mut Ui, text: &str| ui.add(egui::Button::new(RichText::new(text).size(15.0)).min_size(vec2(170.0, 48.0))).clicked();
            let overwrite = |ui: &mut Ui, on: &mut bool| {
                if super::option_button(ui, *on, "Overwrite", vec2(130.0, 48.0)).clicked() {
                    *on = !*on;
                }
            };
            match tab {
                AutoTab::Group => {
                    if button(ui, "Create All") {
                        self.auto_groups(false);
                    }
                    if button(ui, "Create Single") {
                        self.auto_groups(true);
                    }
                    overwrite(ui, &mut self.auto.overwrite);
                }
                AutoTab::World => {
                    if button(ui, "Create") {
                        self.auto_worlds();
                    }
                    overwrite(ui, &mut self.auto.overwrite);
                }
                AutoTab::Preset => {
                    if button(ui, "Add global Preset") {
                        self.auto_channel_sets(false);
                    }
                    if button(ui, "Merge global Preset") {
                        self.auto_channel_sets(true);
                    }
                    if super::option_button(ui, self.auto.sub_names, "Add Name of Subattribute", vec2(220.0, 48.0)).clicked() {
                        self.auto.sub_names = !self.auto.sub_names;
                    }
                }
                AutoTab::Additional => {
                    if button(ui, "Add global Mixcolor") {
                        self.auto_mixcolor(false);
                    }
                    if button(ui, "Merge global Mixcolor") {
                        self.auto_mixcolor(true);
                    }
                    if button(ui, "Add Dimmers") {
                        self.auto_dimmers();
                    }
                }
                AutoTab::Reference => {
                    if button(ui, "Create Reference") {
                        self.auto_reference();
                    }
                }
                AutoTab::Pages => {
                    if button(ui, "Create") {
                        self.auto_pages();
                    }
                    overwrite(ui, &mut self.auto.overwrite);
                }
            }
        });
        ui.add_space(6.0);
        let help = match tab {
            AutoTab::Group => "Create All makes one group for each fixture type; Create Single one group for each fixture. They go from the start number on, in free places unless Overwrite is on.",
            AutoTab::World => "Create makes one World for each fixture type, from the start number on, in free places unless Overwrite is on.",
            AutoTab::Preset => "Makes global presets from the named slots of the fixture library (gobos, color wheel, prism…), each in the pool of its attribute. Merge adds them to presets with the same name.",
            AutoTab::Additional => "Mixcolor: global color presets for the fixtures with RGB, every hue at every saturation. Dimmers: universal dimmer presets from 0 to 100% in steps of the increment.",
            AutoTab::Reference => "Creates the reference presets every show needs, global for the picked types: Dimmer Open and Closed, Shutter Open, Position Home, Zoom and Focus in the middle. Running it again merges into them.",
            AutoTab::Pages => "One dimmer fader for each fixture on the executors, page after page: so many faders a page from the start fader. Free executors only unless Overwrite is on.",
        };
        ui.label(RichText::new(help).size(13.0).color(DIM()));
    }

    fn auto_number(&mut self, ui: &mut Ui, index: usize) {
        ui.vertical(|ui| {
            let name = NUMBER_NAMES[index];
            let (low, high) = NUMBER_RANGES[index];
            let value = self.auto.numbers[index];
            ui.label(RichText::new(name).color(DIM()));
            let response = value_button(ui, value.to_string(), name.into(), vec2(160.0, 44.0));
            let steps = value_steps(ui, &response);
            if steps != 0.0 {
                self.auto.numbers[index] = (value as f32 + steps).clamp(low as f32, high as f32) as u32;
            }
            if response.clicked() {
                self.entry = Some(Entry::numbers(Field::AutoNumber(index as u8), format!("{name} ({low} to {high})"), value.to_string()));
            }
        });
    }

    fn auto_groups(&mut self, single: bool) {
        let ids = self.auto_fixtures(false);
        let items: Vec<(String, Vec<u32>)> = if single {
            ids.iter().filter_map(|id| self.show.fixture(*id)).map(|f| (format!("{} {}", f.label(), f.name), vec![f.id])).collect()
        } else {
            base_groups(&self.show)
                .into_iter()
                .map(|(_, name, members)| (name, members.into_iter().filter(|id| ids.contains(id)).collect::<Vec<u32>>()))
                .filter(|(_, members)| !members.is_empty())
                .collect()
        };
        if items.is_empty() {
            self.message = Err("No fixtures to make groups of".into());
            return;
        }
        self.checkpoint();
        let mut number = self.auto.numbers[0];
        let mut made = 0;
        for (name, fixtures) in items {
            while !self.auto.overwrite && self.show.pool_groups.contains_key(&number) {
                number += 1;
            }
            if number > POOL_SIZE as u32 {
                break;
            }
            self.show.pool_groups.insert(number, PoolGroup { name, fixtures });
            number += 1;
            made += 1;
        }
        self.message = Ok(format!("{made} groups created"));
    }

    fn auto_worlds(&mut self) {
        let ids = self.auto_fixtures(false);
        let items: Vec<(String, Vec<u32>)> = base_groups(&self.show)
            .into_iter()
            .map(|(_, name, members)| (name, members.into_iter().filter(|id| ids.contains(id)).collect::<Vec<u32>>()))
            .filter(|(_, members)| !members.is_empty())
            .collect();
        if items.is_empty() {
            self.message = Err("No fixtures to make worlds of".into());
            return;
        }
        self.checkpoint();
        let mut number = self.auto.numbers[1] as u16;
        let mut made = 0;
        for (name, fixtures) in items {
            while !self.auto.overwrite && self.show.worlds.contains_key(&number) {
                number += 1;
            }
            if number > POOL_SIZE {
                break;
            }
            self.show.worlds.insert(number, World { name, fixtures });
            number += 1;
            made += 1;
        }
        self.message = Ok(format!("{made} worlds created"));
    }

    /// A global preset by name: merged into the one with the same name, or put in the first free place.
    fn put_global(&mut self, attribute: Attribute, name: String, types: BTreeMap<String, Values>, fixtures: Vec<u32>, merge: bool) -> bool {
        if merge && let Some(number) = self.show.pool(attribute).presets.iter().find(|(_, p)| p.name == name).map(|(n, _)| *n) {
            let preset = self.show.pool_mut(attribute).presets.get_mut(&number).unwrap();
            for (key, values) in types {
                preset.types.entry(key).or_default().merge(&values);
            }
            for id in fixtures {
                if !preset.fixtures.contains(&id) {
                    preset.fixtures.push(id);
                }
            }
            return true;
        }
        let Some(number) = (1..=POOL_SIZE).find(|n| !self.show.pool(attribute).presets.contains_key(n)) else { return false };
        self.show.pool_mut(attribute).presets.insert(number, Preset { name, value: Value::Empty, fixtures, values: BTreeMap::new(), common: None, types, embedded: BTreeMap::new() });
        true
    }

    fn auto_channel_sets(&mut self, merge: bool) {
        let ids = self.auto_fixtures(true);
        let mut sets: Vec<(Attribute, String, BTreeMap<String, Values>, Vec<u32>)> = Vec::new();
        for fixture in self.show.fixtures.iter().filter(|f| ids.contains(&f.id)) {
            let Some(typed) = &fixture.typed else { continue };
            let Some(kind) = self.show.types.iter().find(|t| t.key() == typed.fixture_type) else { continue };
            let Some(mode) = kind.modes.iter().find(|m| m.name == typed.mode) else { continue };
            let key = fixture.type_key();
            for channel in mode.channels.iter().filter(|c| c.cell == typed.cell) {
                let Some(target) = crate::library::channel_of(&channel.attribute) else { continue };
                for slot in channel.ranges.iter().filter(|s| !s.name.trim().is_empty()) {
                    let name = if self.auto.sub_names { format!("{} {}", channel.name, slot.name) } else { slot.name.clone() };
                    let level = ((slot.from as f32 + slot.to as f32) / 2.0 / 255.0).clamp(0.0, 1.0);
                    let attribute = target.group();
                    let mut values = Values::default();
                    values.set(target, level);
                    let at = match sets.iter().position(|s| s.0 == attribute && s.1 == name) {
                        Some(at) => at,
                        None => {
                            sets.push((attribute, name, BTreeMap::new(), Vec::new()));
                            sets.len() - 1
                        }
                    };
                    sets[at].2.entry(key.clone()).or_default().merge(&values);
                    if !sets[at].3.contains(&fixture.id) {
                        sets[at].3.push(fixture.id);
                    }
                }
            }
        }
        if sets.is_empty() {
            self.message = Err("The picked fixture types have no named slots in their library".into());
            return;
        }
        self.checkpoint();
        let count = sets.into_iter().filter(|(attribute, name, types, fixtures)| self.put_global(*attribute, name.clone(), types.clone(), fixtures.clone(), merge)).count();
        self.message = Ok(format!("{count} global presets {}", if merge { "created or merged" } else { "created" }));
    }

    fn auto_mixcolor(&mut self, merge: bool) {
        let ids: Vec<u32> = self.auto_fixtures(true).into_iter().filter(|id| self.show.fixture(*id).is_some_and(|f| f.has(Channel::Red))).collect();
        if ids.is_empty() {
            self.message = Err("None of the picked fixtures mix color".into());
            return;
        }
        let mut keys: Vec<String> = ids.iter().filter_map(|id| self.show.fixture(*id)).map(|f| f.type_key()).collect();
        keys.sort();
        keys.dedup();
        let (hues, sats) = (self.auto.numbers[2], self.auto.numbers[3]);
        let mut order: Vec<(u32, u32)> = Vec::new();
        if self.auto.hue_first {
            for h in 0..hues {
                for s in 0..sats {
                    order.push((h, s));
                }
            }
        } else {
            for s in 0..sats {
                for h in 0..hues {
                    order.push((h, s));
                }
            }
        }
        self.checkpoint();
        let mut count = 0;
        for (h, s) in order {
            let hue = h as f32 / hues as f32;
            let saturation = 1.0 - s as f32 / sats as f32;
            let name = format!("{:.0}° {:.0}%", hue * 360.0, saturation * 100.0);
            let rgb: egui::Color32 = egui::ecolor::Hsva::new(hue, saturation, 1.0, 1.0).into();
            let values = Values { colour: Some(Colour { name: name.clone(), rgb }), ..Default::default() };
            let types: BTreeMap<String, Values> = keys.iter().map(|k| (k.clone(), values.clone())).collect();
            if self.put_global(Attribute::Colour, name, types, ids.clone(), merge) {
                count += 1;
            }
        }
        self.message = Ok(format!("{count} global color presets"));
    }

    fn auto_dimmers(&mut self) {
        let step = self.auto.numbers[4].max(1);
        let mut levels: Vec<u32> = (0..=100).step_by(step as usize).collect();
        if levels.last() != Some(&100) {
            levels.push(100);
        }
        self.checkpoint();
        let mut count = 0;
        for level in levels {
            let name = format!("Dimmer {level}%");
            if self.show.pool(Attribute::Dimmer).presets.values().any(|p| p.name == name) {
                continue;
            }
            let Some(number) = (1..=POOL_SIZE).find(|n| !self.show.pool(Attribute::Dimmer).presets.contains_key(n)) else { break };
            let unit = level as f32 / 100.0;
            let common = Values { dimmer: Some(unit), ..Default::default() };
            self.show.pool_mut(Attribute::Dimmer).presets.insert(number, Preset { name, value: Value::Dimmer(unit), fixtures: Vec::new(), values: BTreeMap::new(), common: Some(common), types: BTreeMap::new(), embedded: BTreeMap::new() });
            count += 1;
        }
        self.message = Ok(format!("{count} universal dimmer presets"));
    }

    fn auto_reference(&mut self) {
        let ids = self.auto_fixtures(true);
        if ids.is_empty() {
            self.message = Err("No fixtures to make reference presets for".into());
            return;
        }
        let set = |pairs: &[(Channel, f32)]| {
            let mut values = Values::default();
            for (channel, level) in pairs {
                values.set(*channel, *level);
            }
            values
        };
        let references = [
            (Attribute::Dimmer, "Open", Channel::Dimmer, set(&[(Channel::Dimmer, 1.0)])),
            (Attribute::Dimmer, "Closed", Channel::Dimmer, set(&[(Channel::Dimmer, 0.0)])),
            (Attribute::Dimmer, "Shutter Open", Channel::Shutter, set(&[(Channel::Shutter, 1.0)])),
            (Attribute::Position, "Home", Channel::Pan, set(&[(Channel::Pan, 0.5), (Channel::Tilt, 0.5)])),
            (Attribute::Beam, "Zoom Mid", Channel::Zoom, set(&[(Channel::Zoom, 0.5)])),
            (Attribute::Focus, "Focus Mid", Channel::Focus, set(&[(Channel::Focus, 0.5)])),
        ];
        self.checkpoint();
        let mut count = 0;
        for (attribute, name, channel, values) in references {
            let fits: Vec<u32> = ids.iter().copied().filter(|id| self.show.fixture(*id).is_some_and(|f| f.has(channel))).collect();
            if fits.is_empty() {
                continue;
            }
            let types: BTreeMap<String, Values> = fits.iter().filter_map(|id| self.show.fixture(*id)).map(|f| (f.type_key(), values.clone())).collect();
            if self.put_global(attribute, name.to_string(), types, fits, true) {
                count += 1;
            }
        }
        self.message = Ok(format!("{count} reference presets"));
    }

    fn auto_pages(&mut self) {
        let ids: Vec<u32> = self.auto_fixtures(false).into_iter().filter(|id| self.show.fixture(*id).is_some_and(|f| f.has(Channel::Dimmer))).collect();
        if ids.is_empty() {
            self.message = Err("None of the picked fixtures has a dimmer".into());
            return;
        }
        self.checkpoint();
        // Each fader plays a universal 100% dimmer preset on its own fixture: the fader is its level.
        let full = self.show.pool(Attribute::Dimmer).presets.iter().find(|(_, p)| p.fixtures.is_empty() && p.common.as_ref().is_some_and(|c| c.dimmer == Some(1.0))).map(|(n, _)| *n);
        let full = match full {
            Some(number) => number,
            None => {
                let Some(number) = (1..=POOL_SIZE).find(|n| !self.show.pool(Attribute::Dimmer).presets.contains_key(n)) else {
                    self.message = Err("The Dimmer pool is full".into());
                    return;
                };
                let common = Values { dimmer: Some(1.0), ..Default::default() };
                self.show.pool_mut(Attribute::Dimmer).presets.insert(number, Preset { name: "Full".into(), value: Value::Dimmer(1.0), fixtures: Vec::new(), values: BTreeMap::new(), common: Some(common), types: BTreeMap::new(), embedded: BTreeMap::new() });
                number
            }
        };
        let (first_page, start, width) = (self.auto.numbers[5] as u16, self.auto.numbers[6], self.auto.numbers[7].max(1));
        let mut slot = 0u32;
        let mut made = 0;
        let mut last_page = first_page;
        for id in ids {
            while slot < 100_000 {
                let (page, index) = (first_page + (slot / width) as u16, start + slot % width);
                slot += 1;
                let empty = self.pages.get(&page).and_then(|p| p.executors.get(&index)).is_none_or(|e| e.assignment == Assignment::Empty);
                if self.auto.overwrite || empty {
                    self.executor_mut(page, index).assignment = Assignment::Preset { attribute: Attribute::Dimmer, number: full, fixtures: vec![id] };
                    made += 1;
                    last_page = page;
                    break;
                }
            }
        }
        self.message = Ok(format!("{made} channel faders on pages {first_page} to {last_page}"));
    }
}

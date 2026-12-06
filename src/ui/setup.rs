use std::net::Ipv4Addr;

use egui::{Align, Align2, Color32, FontId, Id, Layout, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use super::Console;
use super::effects::EffectParam;
use super::executors::CueParam;
use crate::output::{self, Adapter, Protocol, Route, UsbDevice};
use crate::screens::Grid;
use crate::show::{Attribute, Kind, Patch, Show};
use crate::theme::{ACCENT, BG, DIM, ERROR, LINE, PANEL, PANEL2, PANEL3, TEXT, INK};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum SetupTab {
    Home,
    General,
    Fixtures,
    Output,
    Backups,
    Webserver,
    RemoteInputs,
    AutoCreate,
    DateTime,
    SoftwareUpdate,
    Shortcuts,
    Themes,
}

impl SetupTab {
    /// Where the page is, as its bar shows it.
    pub(super) fn path(self) -> String {
        let (part, name) = match self {
            SetupTab::Home => ("", "Setup"),
            SetupTab::General => ("Show", "Show Settings"),
            SetupTab::Fixtures => ("Show", "Patch & Fixture Schedule"),
            SetupTab::Output => ("Show", "Output Configuration"),
            SetupTab::RemoteInputs => ("Show", "Remote Inputs Setup"),
            SetupTab::AutoCreate => ("Show", "Auto Create"),
            SetupTab::Backups => ("Console", "Backups"),
            SetupTab::Webserver => ("Console", "Webserver"),
            SetupTab::DateTime => ("Console", "Date & Time"),
            SetupTab::SoftwareUpdate => ("Console", "Software Update"),
            SetupTab::Shortcuts => ("Console", "Edit Keyboard Shortcuts"),
            SetupTab::Themes => ("Console", "Themes"),
        };
        if part.is_empty() { name.to_string() } else { format!("Setup/{part}/{name}") }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Field {
    ScreenName(usize),
    PanelColumns(usize),
    LockPassword,
    UnlockPassword,
    MasterPassword,
    ActionName(u16),
    /// A number of Auto Create, by its place in NUMBER_NAMES.
    AutoNumber(u8),
    /// A field of Date & Time, by its place in ClockSettings::NAMES.
    Clock(u8),
    /// A typed cell of Remote Inputs Setup: the line and the column.
    Remote(u16, u8),
    FilterName(u16),
    WorldName(u16),
    TrickName(u16),
    /// The name of a Timer, Agenda, DMX Profile, Image, Gel or Timecode show.
    ItemName(crate::screens::PoolKind, u16),
    BankName(usize),
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    WebPort,
    NewGroup,
    GroupName(u32),
    FixtureId(u32),
    FixtureName(u32),
    FixturePatch(u32),
    AddCount,
    AddFirstId,
    AddPatch,
    Universe(usize),
    Destination(usize),
    PresetName(Attribute, u16),
    EffectName(u32),
    EffectValue(u32, usize, EffectParam),
    EffectAngle(u32, usize),
    EffectGroups(u32, usize),
    EffectBlocks(u32, usize),
    SequenceName(u32),
    CueName(u32, usize),
    CueValue(u32, usize, CueParam),
    ViewName(u16),
    StageName(u16),
    IconName(u16),
    ShapeValue(u8),
    MasterName(u8),
    PageName(u16),
    PoolGroupName(u32),
    ShapeText(u16, usize),
    /// The colour of the picked shapes of the 2D view, by its number in the palette.
    ShapeColour,
    ChannelValue(crate::effects::Channel),
    WheelValue(super::wheels::WheelTarget),
    DisplayName(u32),
    BackupMinutes,
    BackLevels,
    BackupLimit,
}

pub(super) struct Entry {
    pub field: Field,
    pub title: String,
    pub text: String,
    pub letters: bool,
    pub caps: bool,
    pub error: Option<String>,
    pub keyboard: bool,
    pub focused: bool,
    pub functions: bool,
    pub thru: bool,
    pub generic: Option<String>,
    pub fresh: bool,
    pub secret: bool,
}

impl Entry {
    fn with_keyboard(mut self) -> Self {
        self.keyboard = true;
        self
    }

    pub(super) fn numbers(field: Field, title: impl Into<String>, text: impl Into<String>) -> Self {
        Self { field, title: title.into(), text: text.into(), letters: false, caps: false, error: None, keyboard: false, focused: false, functions: false, thru: false, generic: None, fresh: true, secret: false }.with_keyboard()
    }

    pub(super) fn range(field: Field, title: impl Into<String>, text: impl Into<String>) -> Self {
        Self { thru: true, ..Self::numbers(field, title, text) }
    }

    pub(super) fn letters(field: Field, title: impl Into<String>, text: impl Into<String>) -> Self {
        Self { letters: true, ..Self::numbers(field, title, text) }
    }

    pub(super) fn password(field: Field, title: impl Into<String>) -> Self {
        Self { secret: true, fresh: false, ..Self::letters(field, title, "") }
    }

    fn add_thru(&mut self) {
        if self.thru && !self.text.to_ascii_lowercase().contains("thru") {
            self.text = format!("{} Thru ", self.text.trim_end());
        }
    }

    fn type_char(&mut self, c: char) {
        if !self.letters && self.thru && c.eq_ignore_ascii_case(&'t') {
            self.add_thru();
        } else if self.letters {
            let upper = self.caps || (!self.secret && (self.text.is_empty() || self.text.ends_with(' ')));
            self.text.push(if upper { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
        } else if c.is_ascii_digit() || c == '.' || c == '-' {
            self.text.push(c);
        }
    }
}

pub(super) struct AddFixtures {
    pub group: u32,
    pub kind: Kind,
    pub source: Option<(String, String)>,
    pub count: u32,
    pub first_id: u32,
    pub patch: Option<Patch>,
    pub auto_id: bool,
    pub auto_patch: bool,
    pub error: Option<String>,
}

impl AddFixtures {
    fn footprint(&self, show: &Show) -> u16 {
        match &self.source {
            Some((key, mode)) => show.types.iter().find(|t| t.key() == *key).and_then(|t| t.modes.iter().find(|m| m.name == *mode)).map_or(1, |m| m.footprint()),
            None => self.kind.footprint(),
        }
    }

    fn new(show: &Show, group: u32) -> Self {
        let kind = Kind::Spot;
        Self {
            group,
            kind,
            source: None,
            count: 1,
            first_id: show.next_free_id(1),
            patch: Some(show.next_free_patch(kind.footprint())),
            auto_id: true,
            auto_patch: true,
            error: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Confirm {
    Group(u32),
    Fixture(u32),
    Route(usize),
}

pub(super) fn big_button(ui: &mut Ui, text: impl Into<String>, size: Vec2) -> Response {
    ui.add(egui::Button::new(RichText::new(text.into()).size(15.0)).min_size(size))
}

pub(super) fn value_steps(ui: &Ui, response: &Response) -> f32 {
    let id = response.id.with("steps");
    let mut pending: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    if response.drag_started() {
        pending = 0.0;
    }
    if response.dragged() {
        pending -= response.drag_delta().y / 6.0;
    }
    let mut steps = pending.trunc();
    pending -= steps;
    ui.data_mut(|d| d.insert_temp(id, pending));
    if response.hovered() {
        steps += ui.input(|i| i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum::<f32>());
    }
    steps
}

pub(super) const ENTRY_FILL: egui::Color32 = egui::Color32::from_rgb(22, 74, 40);
pub(super) const ENTRY_LINE: egui::Color32 = egui::Color32::from_rgb(64, 204, 112);

pub(super) fn value_button(ui: &mut Ui, text: impl Into<String>, label: String, size: Vec2) -> Response {
    let button = egui::Button::new(RichText::new(text.into()).monospace().size(15.0).color(crate::theme::TEXT())).fill(ENTRY_FILL).stroke(egui::Stroke::new(1.0, ENTRY_LINE));
    let response = ui.add(button.min_size(size).sense(Sense::click_and_drag()));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    response
}

pub(super) fn choice_button(ui: &mut Ui, text: impl Into<String>, label: String, size: Vec2) -> Response {
    let response = ui.add(egui::Button::new(RichText::new(text.into()).monospace().size(15.0)).min_size(size).sense(Sense::click_and_drag()));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    response
}

pub(super) fn accent_button(ui: &mut Ui, text: &str, size: Vec2) -> Response {
    ui.add(egui::Button::new(RichText::new(text).size(15.0).strong().color(INK)).fill(ACCENT).min_size(size))
}

fn entry_text(entry: &Option<Entry>) -> String {
    entry.as_ref().map(|e| e.text.trim().to_string()).unwrap_or_default()
}

fn parse_number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| "Type a whole number".to_string())
}

fn parse_patch(text: &str) -> Result<Option<Patch>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    Patch::parse(text).map(Some).ok_or_else(|| "Use universe.address, for example 1.001".into())
}

pub(super) fn non_empty(text: &str) -> Result<&str, String> {
    if text.is_empty() { Err("Type a name".into()) } else { Ok(text) }
}

const LETTER_ROWS: [&str; 4] = ["1234567890", "QWERTYUIOP", "ASDFGHJKL-", "ZXCVBNM.=/"];
const NUMBER_ROWS: [[&str; 3]; 4] = [["7", "8", "9"], ["4", "5", "6"], ["1", "2", "3"], [".", "0", "Del"]];

impl Console {
    pub(super) fn setup(&mut self, ui: &mut Ui) {
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, LINE())).corner_radius(crate::theme::round_u8(6)).inner_margin(egui::Margin::same(16));
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if self.setup_tab == SetupTab::Home {
                self.setup_home(ui);
            } else {
                self.setup_page(ui);
            }
        });
    }

    pub(super) fn setup_general(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("General").size(20.0).strong());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Back! steps").size(15.0));
            let back = self.settings.back;
            let field = choice_button(ui, back.to_string(), "Back steps".into(), vec2(120.0, 48.0));
            let steps = value_steps(ui, &field);
            if steps != 0.0 {
                self.settings.back = (back as f32 + steps).clamp(1.0, 100.0) as u32;
            }
            if field.clicked() {
                self.entry = Some(Entry::numbers(Field::BackLevels, "How many changes Back! can undo (1 to 100)", back.to_string()));
            }
        });
        ui.label(RichText::new("Back! undoes Store, Copy, Move, Delete, Label, Style, Assign and Edit, one step at a time.").color(DIM()));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Show Lock password").size(15.0));
            let hidden = "•".repeat(self.show.master_password.chars().count().min(16));
            if choice_button(ui, hidden, "Show Lock password".into(), vec2(220.0, 48.0)).clicked() {
                self.entry = Some(Entry::password(Field::MasterPassword, "New show password (unlocks any lock)"));
            }
        });
        ui.label(RichText::new("LockPass uses it when no password is typed, and it opens every lock if a password is forgotten.").color(DIM()));
    }

    pub(super) fn screen_options_dialog(&mut self, ctx: &egui::Context) {
        let Some(index) = self.screen_options else { return };
        let current = self.screens.get(index).and_then(|s| s.grid).unwrap_or(self.device_grid());
        let mut chosen = None;
        let mut close = false;
        let title = format!("Screen {}.{} Options", self.page, index + 1);
        let modal = super::options_modal(ctx, "screen-options", &title, 700.0, |ui| close = super::close_x(ui), |ui| {
            ui.label(RichText::new("GRID · rows x columns. Windows keep their place and scale to the new grid.").monospace().color(DIM()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for grid in self.device.grid_options() {
                    if self.grid_option(ui, grid, grid == current) {
                        chosen = Some(grid);
                    }
                }
            });
        });
        if let Some(grid) = chosen
            && grid != current
        {
            self.checkpoint();
            if let Some(screen) = self.screens.get_mut(index) {
                screen.rescale(current, grid);
                screen.grid = Some(grid);
            }
            self.drag = None;
            self.pool_drag = None;
            self.message = Ok(format!("Screen {}.{} grid is now {}", self.page, index + 1, grid.label()));
        }
        if close || modal.should_close() {
            self.screen_options = None;
        }
    }

    fn grid_option(&mut self, ui: &mut Ui, grid: Grid, selected: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(vec2(210.0, 170.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, grid.label()));
        let painter = ui.painter();
        let border = Stroke::new(if selected || response.hovered() { 3.0 } else { 1.5 }, ACCENT);
        painter.rect(rect, crate::theme::round(8.0), if selected { PANEL3() } else { BG() }, border, StrokeKind::Inside);
        let preview = Rect::from_min_size(rect.min + vec2(14.0, 14.0), vec2(182.0, 102.0));
        painter.rect_filled(preview, crate::theme::round(3.0), BG());
        let cell = vec2(preview.width() / grid.columns as f32, preview.height() / grid.rows as f32);
        for y in 0..grid.rows {
            for x in 0..grid.columns {
                let r = Rect::from_min_size(preview.min + vec2(x as f32 * cell.x, y as f32 * cell.y), cell).shrink(1.0);
                painter.rect_filled(r, crate::theme::round(1.0), if selected { ACCENT.gamma_multiply(0.35) } else { Color32::from_gray(44) });
            }
        }
        let ink = if selected { ACCENT } else { TEXT() };
        painter.text(rect.left_bottom() + vec2(14.0, -14.0), Align2::LEFT_BOTTOM, grid.label(), FontId::monospace(22.0), ink);
        let cells = format!("{} cells", grid.rows as u16 * grid.columns as u16);
        painter.text(rect.right_bottom() + vec2(-14.0, -16.0), Align2::RIGHT_BOTTOM, cells, FontId::monospace(11.0), DIM());
        response.clicked() && !selected
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn set_grid(&mut self, grid: Grid) {
        let old = self.device_grid();
        for screen in self.screens.iter_mut().filter(|s| s.grid.is_none()) {
            screen.rescale(old, grid);
        }
        let (device, current) = (self.device, self.page);
        for (number, page) in &mut self.pages {
            if *number != current {
                for screen in page.screens_for_mut(device) {
                    screen.rescale(old, grid);
                }
            }
        }
        match self.device {
            crate::screens::Device::Console => self.settings.grid = grid,
            crate::screens::Device::Tablet => self.show.devices.tablet = grid,
            crate::screens::Device::Phone => self.show.devices.phone = grid,
        }
        self.drag = None;
        self.pool_drag = None;
        self.message = Ok(format!("Screen grid is now {}", grid.label()));
    }

    fn delete_button(&mut self, ui: &mut Ui, target: Confirm, text: &str, label: String, size: Vec2) -> bool {
        let armed = self.confirm == Some(target);
        let (shown, fill, ink) = if armed { ("Confirm", ERROR.gamma_multiply(0.7), TEXT()) } else { (text, PANEL2(), ERROR) };
        let response = ui.add(egui::Button::new(RichText::new(shown).size(15.0).color(ink)).fill(fill).min_size(size));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
        if response.clicked() {
            if armed {
                self.confirm = None;
                return true;
            }
            self.confirm = Some(target);
        }
        false
    }

    pub(super) fn setup_fixtures(&mut self, ui: &mut Ui) {
        if self.setup_group.is_none_or(|id| !self.show.groups.iter().any(|g| g.id == id)) {
            self.setup_group = self.show.groups.first().map(|g| g.id);
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(240.0);
                ui.label(RichText::new("LAYERS").monospace().color(DIM()));
                let groups = self.show.groups.clone();
                egui::ScrollArea::vertical().id_salt("groups").max_height((ui.available_height() - 70.0).max(100.0)).show(ui, |ui| {
                    for group in &groups {
                        let count = self.show.group_fixtures(group.id).count();
                        let text = RichText::new(format!("{}  ·  {count}", group.name)).size(15.0);
                        let response = ui.add(egui::Button::selectable(self.setup_group == Some(group.id), text).min_size(vec2(228.0, 52.0)));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Layer {}", group.name)));
                        if response.clicked() {
                            self.setup_group = Some(group.id);
                            self.confirm = None;
                        }
                    }
                });
                if big_button(ui, "+ New layer", vec2(228.0, 52.0)).clicked() {
                    let name = format!("Layer {}", self.show.groups.len() + 1);
                    self.entry = Some(Entry::letters(Field::NewGroup, "New layer name (- or = make separators)", name));
                }
                ui.add_space(8.0);
                ui.label(RichText::new(format!("FIXTURE TYPES · {} in show", self.show.types.len())).monospace().color(DIM()));
                if big_button(ui, "Import fixture file", vec2(228.0, 48.0)).clicked() {
                    self.import_fixture_files();
                }
                if big_button(ui, "Fixture library", vec2(228.0, 48.0)).clicked() {
                    self.library_open = true;
                }
            });
            ui.separator();
            ui.vertical(|ui| match self.setup_group {
                Some(group) => self.group_detail(ui, group),
                None => {
                    ui.label(RichText::new("Create a layer to add fixtures").color(DIM()).size(15.0));
                }
            });
        });
    }

    fn group_detail(&mut self, ui: &mut Ui, group: u32) {
        let Some(name) = self.show.groups.iter().find(|g| g.id == group).map(|g| g.name.clone()) else { return };
        ui.horizontal(|ui| {
            ui.label(RichText::new(&name).size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.delete_button(ui, Confirm::Group(group), "Delete layer", "Delete layer".into(), vec2(140.0, 48.0)) {
                    self.show.remove_group(group);
                    self.setup_group = None;
                    self.message = Ok(format!("Layer \"{name}\" deleted with its fixtures"));
                    return;
                }
                if big_button(ui, "Rename", vec2(110.0, 48.0)).clicked() {
                    self.entry = Some(Entry::letters(Field::GroupName(group), "Layer name", name.clone()));
                }
                if accent_button(ui, "+ Add fixtures", vec2(160.0, 48.0)).clicked() {
                    self.adding = Some(AddFixtures::new(&self.show, group));
                }
            });
        });
        ui.label(RichText::new("Tap an ID, name or address to change it. Addresses are universe.address, like 2.001").color(DIM()));
        ui.add_space(6.0);

        let fixtures: Vec<(u32, String, String, u16, Option<Patch>)> = self
            .show
            .group_fixtures(group)
            .filter(|f| f.typed.as_ref().is_none_or(|t| t.parent.is_none()))
            .map(|f| (f.id, f.name.clone(), f.type_label(), f.footprint(), f.patch))
            .collect();
        if fixtures.is_empty() {
            ui.label(RichText::new("No fixtures in this group yet").color(DIM()).size(15.0));
            return;
        }
        egui::ScrollArea::vertical().id_salt(("patch", group)).show(ui, |ui| {
            egui::Grid::new(("patch-grid", group)).striped(true).spacing(vec2(10.0, 6.0)).min_row_height(44.0).show(ui, |ui| {
                for title in ["ID", "NAME", "TYPE", "ADDRESS", "CHANNELS", ""] {
                    ui.label(RichText::new(title).monospace().size(11.0).color(DIM()));
                }
                ui.end_row();
                for (id, name, type_label, footprint, patch) in fixtures {
                    if choice_button(ui, id.to_string(), format!("Fixture {id} ID"), vec2(80.0, 44.0)).clicked() {
                        self.entry = Some(Entry::numbers(Field::FixtureId(id), format!("ID for {name}"), id.to_string()));
                    }
                    if choice_button(ui, &name, format!("Fixture {id} name"), vec2(180.0, 44.0)).clicked() {
                        self.entry = Some(Entry::letters(Field::FixtureName(id), format!("Name for fixture {id}"), name.clone()));
                    }
                    ui.label(RichText::new(type_label).color(DIM()));
                    let shown = patch.map(|p| p.label()).unwrap_or_else(|| "Unpatched".into());
                    if choice_button(ui, shown, format!("Fixture {id} address"), vec2(120.0, 44.0)).clicked() {
                        let text = patch.map(|p| format!("{}.{}", p.universe, p.address)).unwrap_or_default();
                        self.entry = Some(Entry::numbers(Field::FixturePatch(id), format!("Address for {name} (empty = unpatched)"), text));
                    }
                    let channels = match patch {
                        Some(p) => format!("{footprint} ch · {}–{}", p.address, p.last(footprint)),
                        None => format!("{footprint} ch"),
                    };
                    ui.label(RichText::new(channels).monospace().color(DIM()));
                    if self.delete_button(ui, Confirm::Fixture(id), "Remove", format!("Fixture {id} remove"), vec2(100.0, 44.0)) {
                        self.show.remove_fixture(id);
                        self.message = Ok(format!("Fixture {id} removed"));
                    }
                    ui.end_row();
                }
            });
        });
    }

    pub(super) fn add_fixtures_dialog(&mut self, ctx: &egui::Context) {
        let Some(adding) = &mut self.adding else { return };
        let group_name = self.show.groups.iter().find(|g| g.id == adding.group).map(|g| g.name.clone()).unwrap_or_default();
        let mut open_entry = None;
        let mut confirm = false;
        let mut cancel = false;
        let show = &self.show;
        let modal = egui::Modal::new(Id::unique("add-fixtures")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(format!("Add fixtures to {group_name}")).size(18.0).strong());
            ui.add_space(6.0);
            ui.label(RichText::new("TYPE").monospace().color(DIM()));
            ui.horizontal(|ui| {
                for kind in Kind::ALL {
                    let text = RichText::new(format!("{} · {} ch", kind.label(), kind.footprint())).size(15.0);
                    let on = adding.source.is_none() && adding.kind == kind;
                    if ui.add(egui::Button::selectable(on, text).min_size(vec2(176.0, 48.0))).clicked() && !on {
                        adding.kind = kind;
                        adding.source = None;
                        if adding.auto_patch {
                            adding.patch = Some(show.next_free_patch(kind.footprint()));
                        }
                    }
                }
            });
            if !show.types.is_empty() {
                ui.label(RichText::new("IMPORTED").monospace().color(DIM()));
                egui::ScrollArea::vertical().id_salt("imported-types").max_height(200.0).show(ui, |ui| {
                    for fixture_type in &show.types {
                        for mode in &fixture_type.modes {
                            let choice = (fixture_type.key(), mode.name.clone());
                            let cells = mode.cells();
                            let extra = if cells > 0 { format!(" · {cells} modules") } else { String::new() };
                            let text = RichText::new(format!("{} · {} · {} ch{extra}", fixture_type.key(), mode.name, mode.footprint())).size(14.0);
                            let on = adding.source.as_ref() == Some(&choice);
                            let response = ui.add(egui::Button::selectable(on, text).min_size(vec2(540.0, 40.0)));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Type {} {}", choice.0, choice.1)));
                            if response.clicked() && !on {
                                adding.source = Some(choice);
                                adding.kind = fixture_type.base_kind();
                                if adding.auto_patch {
                                    adding.patch = Some(show.next_free_patch(mode.footprint()));
                                }
                            }
                        }
                    }
                });
            }
            ui.add_space(8.0);
            egui::Grid::new("add-fields").spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label(RichText::new("Quantity").size(15.0));
                let field = choice_button(ui, adding.count.to_string(), "Quantity".into(), vec2(180.0, 48.0));
                let steps = value_steps(ui, &field);
                if steps != 0.0 {
                    adding.count = (adding.count as f32 + steps).clamp(1.0, 512.0) as u32;
                }
                if field.clicked() {
                    open_entry = Some(Entry::numbers(Field::AddCount, "Quantity", adding.count.to_string()));
                }
                ui.end_row();
                ui.label(RichText::new("First ID").size(15.0));
                let field = choice_button(ui, adding.first_id.to_string(), "First ID".into(), vec2(180.0, 48.0));
                let steps = value_steps(ui, &field);
                if steps != 0.0 {
                    adding.first_id = (adding.first_id as f32 + steps).max(1.0) as u32;
                    adding.auto_id = false;
                }
                if field.clicked() {
                    open_entry = Some(Entry::numbers(Field::AddFirstId, "First ID", adding.first_id.to_string()));
                }
                ui.end_row();
                ui.label(RichText::new("First address").size(15.0));
                let shown = adding.patch.map(|p| p.label()).unwrap_or_else(|| "Unpatched".into());
                if choice_button(ui, shown, "First address".into(), vec2(180.0, 48.0)).clicked() {
                    let text = adding.patch.map(|p| format!("{}.{}", p.universe, p.address)).unwrap_or_default();
                    open_entry = Some(Entry::numbers(Field::AddPatch, "First address (empty = unpatched)", text));
                }
                ui.end_row();
            });
            let last = adding.first_id + adding.count.saturating_sub(1);
            let ids = if adding.count > 1 { format!("IDs {}–{last}", adding.first_id) } else { format!("ID {}", adding.first_id) };
            let channels = adding.footprint(show) as u32 * adding.count;
            ui.label(RichText::new(format!("{ids} · {channels} channels in total")).monospace().color(DIM()));
            if let Some(error) = &adding.error {
                ui.label(RichText::new(error).color(ERROR));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Add", vec2(140.0, 52.0)).clicked() {
                    confirm = true;
                }
                if big_button(ui, "Cancel", vec2(140.0, 52.0)).clicked() {
                    cancel = true;
                }
            });
        });
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        } else if confirm {
            let adding = self.adding.as_mut().unwrap();
            let added = match adding.source.clone() {
                Some((key, mode)) => self.show.add_typed_fixtures(adding.group, &key, &mode, adding.count, adding.first_id, adding.patch),
                None => self.show.add_fixtures(adding.group, adding.kind, adding.count, adding.first_id, adding.patch),
            };
            match added {
                Ok(ids) => {
                    self.message = Ok(format!("Added {} fixtures", ids.len()));
                    self.adding = None;
                }
                Err(error) => adding.error = Some(error),
            }
        } else if cancel || (modal.should_close() && self.entry.is_none()) {
            self.adding = None;
        }
    }

    fn default_adapter(&self) -> Option<Adapter> {
        if let Some(adapter) = self.settings.output.routes.last().and_then(|r| r.adapter.clone()) {
            return Some(adapter);
        }
        self.adapters.iter().find(|a| !a.ip.is_loopback()).or(self.adapters.first()).cloned()
    }

    pub(super) fn setup_output(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Output").size(20.0).strong());
        ui.label(RichText::new("Each universe goes out through a network adapter (Art-Net or sACN) or straight through a USB-DMX interface. There is no limit of universes or interfaces.").color(DIM()));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let found = format!("{} network adapters · {} USB interfaces found", self.adapters.len(), self.usb_devices.len());
            ui.label(RichText::new(found).color(DIM()));
            if big_button(ui, "Refresh interfaces", vec2(180.0, 44.0)).clicked() {
                self.refresh_interfaces();
            }
        });
        let missing = self.settings.output.unrouted(&self.show.universes());
        if !missing.is_empty() {
            ui.horizontal(|ui| {
                let list = missing.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(", ");
                ui.label(RichText::new(format!("Patched universes without output: {list}")).color(ERROR));
                if big_button(ui, "Add them", vec2(120.0, 44.0)).clicked() {
                    let adapter = self.default_adapter();
                    for universe in missing {
                        self.settings.output.routes.push(Route::new(universe, adapter.clone()));
                    }
                }
            });
        }
        ui.add_space(6.0);
        let routes = self.settings.output.routes.clone();
        egui::ScrollArea::vertical().id_salt("routes").max_height((ui.available_height() - 70.0).max(100.0)).show(ui, |ui| {
            egui::Grid::new("routes-grid").striped(true).spacing(vec2(10.0, 6.0)).min_row_height(48.0).show(ui, |ui| {
                for title in ["UNIVERSE", "PROTOCOL", "INTERFACE", "DESTINATION", ""] {
                    ui.label(RichText::new(title).monospace().size(11.0).color(DIM()));
                }
                ui.end_row();
                for (index, route) in routes.iter().enumerate() {
                    let field = choice_button(ui, route.universe.to_string(), format!("Universe {}", route.universe), vec2(100.0, 48.0));
                    let steps = value_steps(ui, &field);
                    if steps != 0.0 {
                        let _ = self.settings.output.set_universe(index, (route.universe as f32 + steps).max(1.0) as u16);
                    }
                    if field.clicked() {
                        self.entry = Some(Entry::numbers(Field::Universe(index), "Universe", route.universe.to_string()));
                    }
                    let protocol = choice_button(ui, route.protocol.name(), format!("Universe {} protocol", route.universe), vec2(110.0, 48.0));
                    if protocol.clicked() {
                        let next = route.protocol.next();
                        let usb = route.usb.clone().or_else(|| self.usb_devices.iter().find(|d| d.dmx).cloned());
                        let route = &mut self.settings.output.routes[index];
                        route.protocol = next;
                        if next == Protocol::UsbDmx {
                            route.usb = usb;
                        }
                    }
                    let (text, ink) = if route.protocol == Protocol::UsbDmx {
                        match &route.usb {
                            Some(device) if self.usb_devices.iter().any(|d| d.same_device(device)) => (format!("{}  {}", device.name, device.port), TEXT()),
                            Some(device) => (format!("{}  {} (not connected)", device.name, device.port), ERROR),
                            None => ("Choose USB interface".into(), ACCENT),
                        }
                    } else {
                        match &route.adapter {
                            Some(adapter) if self.adapters.contains(adapter) => (format!("{}  {}", adapter.name, adapter.ip), TEXT()),
                            Some(adapter) => (format!("{}  {} (not found)", adapter.name, adapter.ip), ERROR),
                            None => ("Choose adapter".into(), ACCENT),
                        }
                    };
                    let response = ui.add(egui::Button::new(RichText::new(text).size(14.0).color(ink)).min_size(vec2(280.0, 48.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Universe {} interface", route.universe)));
                    if response.clicked() {
                        if route.protocol == Protocol::UsbDmx {
                            self.usb_devices = output::usb_devices();
                            self.usb_picker = Some(index);
                        } else {
                            self.adapter_picker = Some(index);
                        }
                    }
                    if route.protocol == Protocol::UsbDmx {
                        ui.add_sized(vec2(240.0, 48.0), egui::Label::new(RichText::new(route.destination_label()).color(DIM())));
                    } else if choice_button(ui, route.destination_label(), format!("Universe {} destination", route.universe), vec2(240.0, 48.0)).clicked() {
                        let text = route.destination.map(|ip| ip.to_string()).unwrap_or_default();
                        self.entry = Some(Entry::numbers(Field::Destination(index), "Destination IP (empty = broadcast / multicast)", text));
                    }
                    if self.delete_button(ui, Confirm::Route(index), "Remove", format!("Universe {} remove", route.universe), vec2(100.0, 48.0)) {
                        self.settings.output.routes.remove(index);
                    }
                    ui.end_row();
                }
            });
        });
        ui.add_space(6.0);
        if accent_button(ui, "+ Add universe", vec2(200.0, 52.0)).clicked() {
            let adapter = self.default_adapter();
            let universe = self.settings.output.add(adapter);
            self.message = Ok(format!("Universe {universe} added"));
        }
    }

    pub(super) fn adapter_dialog(&mut self, ctx: &egui::Context) {
        let Some(index) = self.adapter_picker else { return };
        let Some(universe) = self.settings.output.routes.get(index).map(|r| r.universe) else {
            self.adapter_picker = None;
            return;
        };
        let mut chosen: Option<Option<Adapter>> = None;
        let mut cancel = false;
        let mut refresh = false;
        let modal = egui::Modal::new(Id::unique("adapter-picker")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(format!("Network adapter for universe {universe}")).size(18.0).strong());
            ui.add_space(6.0);
            for adapter in &self.adapters {
                let text = RichText::new(format!("{}   {}", adapter.name, adapter.ip)).size(15.0);
                let response = ui.add(egui::Button::new(text).min_size(vec2(460.0, 52.0)));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, adapter.name.clone()));
                if response.clicked() {
                    chosen = Some(Some(adapter.clone()));
                }
            }
            if self.adapters.is_empty() {
                ui.label(RichText::new("No network adapters found").color(ERROR));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if big_button(ui, "Refresh", vec2(140.0, 48.0)).clicked() {
                    refresh = true;
                }
                if big_button(ui, "No adapter", vec2(140.0, 48.0)).clicked() {
                    chosen = Some(None);
                }
                if big_button(ui, "Cancel", vec2(140.0, 48.0)).clicked() {
                    cancel = true;
                }
            });
        });
        if refresh {
            self.adapters = output::adapters();
        }
        if let Some(adapter) = chosen {
            self.settings.output.routes[index].adapter = adapter;
            self.adapter_picker = None;
        } else if cancel || modal.should_close() {
            self.adapter_picker = None;
        }
    }

    fn refresh_interfaces(&mut self) {
        self.adapters = output::adapters();
        self.usb_devices = output::usb_devices();
    }

    pub(super) fn usb_dialog(&mut self, ctx: &egui::Context) {
        let Some(index) = self.usb_picker else { return };
        let Some(universe) = self.settings.output.routes.get(index).map(|r| r.universe) else {
            self.usb_picker = None;
            return;
        };
        let mut chosen: Option<Option<UsbDevice>> = None;
        let mut cancel = false;
        let mut refresh = false;
        let modal = egui::Modal::new(Id::unique("usb-picker")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(format!("USB interface for universe {universe}")).size(18.0).strong());
            ui.add_space(6.0);
            for device in &self.usb_devices {
                let used_by: Vec<String> = self
                    .settings
                    .output
                    .routes
                    .iter()
                    .filter(|r| r.universe != universe && r.protocol == Protocol::UsbDmx && r.usb.as_ref().is_some_and(|u| u.same_device(device)))
                    .map(|r| r.universe.to_string())
                    .collect();
                let mut text = format!("{}   {}", device.name, device.port);
                if !used_by.is_empty() {
                    text.push_str(&format!("   (universe {})", used_by.join(", ")));
                }
                let ink = if device.dmx { TEXT() } else { DIM() };
                let response = ui.add(egui::Button::new(RichText::new(text).size(15.0).color(ink)).min_size(vec2(460.0, 52.0)));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, device.port.clone()));
                if response.clicked() {
                    chosen = Some(Some(device.clone()));
                }
            }
            if self.usb_devices.is_empty() {
                ui.label(RichText::new("No USB interfaces connected. Plug one in and tap Refresh.").color(ERROR));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if big_button(ui, "Refresh", vec2(140.0, 48.0)).clicked() {
                    refresh = true;
                }
                if big_button(ui, "No interface", vec2(140.0, 48.0)).clicked() {
                    chosen = Some(None);
                }
                if big_button(ui, "Cancel", vec2(140.0, 48.0)).clicked() {
                    cancel = true;
                }
            });
        });
        if refresh {
            self.usb_devices = output::usb_devices();
        }
        if let Some(device) = chosen {
            self.settings.output.routes[index].usb = device;
            self.usb_picker = None;
        } else if cancel || modal.should_close() {
            self.usb_picker = None;
        }
    }

    fn next_fit(&self) -> Option<String> {
        let (footprint, ignore) = match self.entry.as_ref()?.field {
            Field::FixturePatch(id) => (self.show.fixture(id)?.footprint(), Some(id)),
            Field::AddPatch => {
                let adding = self.adding.as_ref()?;
                let one = adding.footprint(&self.show);
                let all = one as u32 * adding.count;
                (if all <= crate::show::UNIVERSE_SIZE as u32 { all as u16 } else { one }, None)
            }
            _ => return None,
        };
        (1..=crate::show::UNIVERSE_SIZE).contains(&footprint).then(|| {
            let patch = self.show.next_free_patch_for(footprint, ignore);
            format!("{}.{}", patch.universe, patch.address)
        })
    }

    pub(super) fn entry_dialog(&mut self, ctx: &egui::Context) {
        let next_fit = self.next_fit();
        let mut fit = false;
        let Some(entry) = &mut self.entry else { return };
        let mut ok = false;
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let mut function: Option<&str> = None;
        let centre = ctx.content_rect().center();
        let modal = egui::Area::new(Id::unique("entry")).order(egui::Order::Foreground).movable(true).pivot(Align2::CENTER_CENTER).default_pos(centre).show(ctx, |ui| egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            let key = vec2(if entry.letters { 58.0 } else { 84.0 }, 56.0);
            ui.label(RichText::new(&entry.title).size(17.0).strong());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                egui::Frame::new().fill(BG()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(4)).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
                    ui.set_width(if entry.letters { 560.0 } else { 360.0 });
                    let mut edit = egui::TextEdit::singleline(&mut entry.text).id_salt("entry-text").font(FontId::monospace(24.0)).frame(egui::Frame::NONE).desired_width(f32::INFINITY).password(entry.secret);
                    if let Some(generic) = &entry.generic {
                        edit = edit.hint_text(RichText::new(generic).monospace().size(24.0).color(DIM()));
                    }
                    let field = ui.add(edit);
                    field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Entry text"));
                    if !entry.focused {
                        field.request_focus();
                        entry.focused = true;
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field.id) {
                            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(entry.text.chars().count()));
                            state.cursor.set_char_range(Some(all));
                            state.store(ui.ctx(), field.id);
                        }
                    }
                    if field.changed() {
                        entry.fresh = false;
                    }
                    if enter && (field.has_focus() || field.lost_focus()) {
                        ok = true;
                    }
                });
                let close = ui.add(egui::Button::new(RichText::new("X").size(20.0).strong().color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(56.0, 56.0)));
                close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                if close.clicked() {
                    ok = true;
                }
            });
            match &entry.error {
                Some(error) => ui.label(RichText::new(error).color(ERROR)),
                None => ui.label(""),
            };
            if !entry.keyboard {
                return;
            }
            let mut pressed: Option<&str> = None;
            if entry.letters {
                for row in LETTER_ROWS {
                    ui.horizontal(|ui| {
                        for c in row.split("").filter(|c| !c.is_empty()) {
                            let shown = if entry.caps { c.to_string() } else { c.to_lowercase() };
                            let response = ui.add(egui::Button::new(RichText::new(shown).monospace().size(18.0)).min_size(key));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Key {c}")));
                            if response.clicked() {
                                pressed = Some(c);
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let caps = egui::Button::selectable(entry.caps, RichText::new("Caps").size(15.0)).min_size(vec2(100.0, 56.0));
                    if ui.add(caps).clicked() {
                        entry.caps = !entry.caps;
                    }
                    if big_button(ui, "Space", vec2(300.0, 56.0)).clicked() {
                        pressed = Some(" ");
                    }
                    if big_button(ui, "Del", vec2(100.0, 56.0)).clicked() {
                        pressed = Some("Del");
                    }
                    if big_button(ui, "Clear", vec2(100.0, 56.0)).clicked() {
                        pressed = Some("Clear");
                    }
                });
            } else {
                ui.horizontal_top(|ui| {
                    egui::Grid::new("entry-keys").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                        for row in NUMBER_ROWS {
                            for c in row {
                                let response = ui.add(egui::Button::new(RichText::new(c).monospace().size(20.0)).min_size(key));
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Key {c}")));
                                if response.clicked() {
                                    pressed = Some(c);
                                }
                            }
                            ui.end_row();
                        }
                    });
                    ui.vertical(|ui| {
                        if big_button(ui, "Clear", vec2(100.0, 56.0)).clicked() {
                            pressed = Some("Clear");
                        }
                        let minus = ui.add(egui::Button::new(RichText::new("-").monospace().size(20.0)).min_size(vec2(100.0, 56.0)));
                        minus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Key -"));
                        if minus.clicked() {
                            pressed = Some("-");
                        }
                        if entry.thru {
                            let thru = ui.add(egui::Button::new(RichText::new("Thru").monospace().size(18.0)).min_size(vec2(100.0, 56.0)));
                            thru.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Key Thru"));
                            if thru.clicked() {
                                pressed = Some("Thru");
                            }
                        }
                    });
                    if entry.field == Field::ShapeColour {
                        // The colours beside the keypad: tapping one picks it.
                        egui::Grid::new("entry-colours").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                            for (index, colour) in super::history::PALETTE.iter().enumerate() {
                                let (rect, response) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::click());
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Colour {}", index + 1)));
                                let chosen = entry.text.trim() == (index + 1).to_string();
                                let fill = Color32::from_rgb(colour[0], colour[1], colour[2]);
                                ui.painter().rect(rect, crate::theme::round(4.0), fill, Stroke::new(if chosen { 3.0 } else { 1.0 }, if chosen { ACCENT } else { Color32::WHITE }), StrokeKind::Inside);
                                ui.painter().text(rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, (index + 1).to_string(), FontId::monospace(11.0), Color32::BLACK);
                                if response.clicked() {
                                    entry.text = (index + 1).to_string();
                                    ok = true;
                                }
                                if index % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                    }
                    if next_fit.is_some() {
                        let response = ui.add(egui::Button::new(RichText::new("Next Fit").size(16.0).strong().color(INK)).fill(ACCENT).min_size(vec2(130.0, 56.0)));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Next Fit"));
                        if response.clicked() {
                            fit = true;
                        }
                    }
                    if entry.functions {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("FUNCTION SETS").monospace().size(11.0).color(DIM()));
                            for name in ["Off", "Deactivate", "Remove", "Release"] {
                                let response = ui.add(egui::Button::new(RichText::new(name).size(15.0)).min_size(vec2(130.0, 52.0)));
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Function {name}")));
                                if response.clicked() {
                                    function = Some(name);
                                }
                            }
                        });
                    }
                });
            }
            if entry.fresh && pressed.is_some_and(|key| !matches!(key, "Del" | "Clear" | "Thru")) {
                entry.text.clear();
            }
            if pressed.is_some() {
                entry.fresh = false;
            }
            if fit && let Some(text) = &next_fit {
                entry.text = text.clone();
                entry.fresh = false;
            }
            match pressed {
                Some("Del") => {
                    entry.text.pop();
                }
                Some("Clear") => entry.text.clear(),
                Some("Thru") => entry.add_thru(),
                Some(" ") => entry.text.push(' '),
                Some(c) => c.chars().for_each(|c| entry.type_char(c)),
                None => {}
            }
            ui.add_space(8.0);
            if accent_button(ui, "OK", vec2(140.0, 56.0)).clicked() {
                ok = true;
            }
        }));
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !modal.response.rect.contains(p)));
        if let (Some(name), Some(Field::ChannelValue(channel))) = (function, self.entry.as_ref().map(|e| e.field)) {
            self.checkpoint();
            if self.show.selection.is_empty() && self.draft().is_none() {
                self.show.universal.clear(channel);
                self.message = Ok(format!("{name}: {} left the programmer", channel.name()));
                self.entry = None;
                return;
            }
            let mark = match name {
                "Off" => Some(crate::show::Mark::Untouched),
                "Deactivate" => Some(crate::show::Mark::Deactivated),
                "Remove" => Some(crate::show::Mark::Remove),
                _ => None,
            };
            let count = match mark {
                Some(mark) => self.show.set_mark(channel, mark),
                None => self.show.release(channel),
            };
            self.message = Ok(format!("{name} {} on {count} fixtures", channel.name()));
            self.entry = None;
            return;
        }
        if ok {
            match self.apply_entry() {
                Ok(()) => self.entry = None,
                Err(error) => self.entry.as_mut().unwrap().error = Some(error),
            }
        } else if outside {
            if self.apply_entry().is_err() {
                self.entry = None;
                return;
            }
            self.entry = None;
        }
    }

    fn apply_entry(&mut self) -> Result<(), String> {
        let entry = self.entry.as_ref().unwrap();
        let mut text = entry.text.trim().to_string();
        if text.is_empty()
            && let Some(generic) = &entry.generic
        {
            text = generic.clone();
        }
        match entry.field {
            Field::NewGroup => {
                let id = self.show.add_group(non_empty(&text)?);
                self.setup_group = Some(id);
                self.message = Ok(format!("Group \"{text}\" created"));
            }
            Field::GroupName(id) => self.show.rename_group(id, non_empty(&text)?),
            Field::FixtureId(id) => self.show.set_fixture_id(id, parse_number(&text)?)?,
            Field::FixtureName(id) => self.show.set_fixture_name(id, non_empty(&text)?),
            Field::FixturePatch(id) => self.show.set_fixture_patch(id, parse_patch(&text)?)?,
            Field::AddCount => {
                let count: u32 = parse_number(&text)?;
                if !(1..=512).contains(&count) {
                    return Err("Add between 1 and 512 fixtures at a time".into());
                }
                let next_id = self.show.next_free_id(count);
                let adding = self.adding.as_mut().ok_or("Nothing to add")?;
                adding.count = count;
                if adding.auto_id {
                    adding.first_id = next_id;
                }
                adding.error = None;
            }
            Field::AddFirstId => {
                let adding = self.adding.as_mut().ok_or("Nothing to add")?;
                adding.first_id = parse_number(&text)?;
                adding.auto_id = false;
                adding.error = None;
            }
            Field::AddPatch => {
                let patch = parse_patch(&text)?;
                let adding = self.adding.as_mut().ok_or("Nothing to add")?;
                adding.patch = patch;
                adding.auto_patch = false;
                adding.error = None;
            }
            Field::Universe(index) => self.settings.output.set_universe(index, parse_number(&text)?)?,
            Field::Destination(index) => {
                let destination = if text.is_empty() {
                    None
                } else {
                    Some(text.parse::<Ipv4Addr>().map_err(|_| "Type an IP like 192.168.1.50".to_string())?)
                };
                self.settings.output.routes[index].destination = destination;
            }
            Field::PresetName(attribute, number) => self.show.rename_preset(attribute, number, non_empty(&text)?),
            Field::EffectName(id) => {
                let name = non_empty(&text)?.to_string();
                self.show.effect_mut(id).ok_or("Unknown effect")?.name = name;
            }
            Field::EffectGroups(id, layer) => {
                let count: u16 = parse_number(&text)?;
                if count == 0 {
                    return Err("Use 1 or more".into());
                }
                self.show.effect_mut(id).and_then(|e| e.layers.get_mut(layer)).ok_or("Unknown effect")?.groups = count;
            }
            Field::EffectBlocks(id, layer) => {
                let count: u16 = parse_number(&text)?;
                if count == 0 {
                    return Err("Use 1 or more".into());
                }
                self.show.effect_mut(id).and_then(|e| e.layers.get_mut(layer)).ok_or("Unknown effect")?.blocks = count;
            }
            Field::EffectAngle(id, layer) => {
                let angle: f32 = parse_number(&text)?;
                self.show.effect_mut(id).and_then(|e| e.layers.get_mut(layer)).ok_or("Unknown effect")?.rotation = angle.rem_euclid(360.0);
            }
            Field::EffectValue(id, layer, param) => {
                let layer = self.show.effect_mut(id).and_then(|e| e.layers.get_mut(layer)).ok_or("Unknown effect")?;
                param.set(layer, &text)?;
            }
            Field::SequenceName(id) => {
                let name = non_empty(&text)?.to_string();
                self.show.sequences.get_mut(&id).ok_or("Unknown sequence")?.name = name;
            }
            Field::CueName(id, cue) => {
                let name = non_empty(&text)?.to_string();
                self.show.sequences.get_mut(&id).and_then(|s| s.cues.get_mut(cue)).ok_or("Unknown cue")?.name = name;
            }
            Field::CueValue(id, cue, param) => {
                let value: f32 = text.parse().map_err(|_| "Type the seconds, like 0.5".to_string())?;
                if !(0.0..=3600.0).contains(&value) {
                    return Err("Use 0 to 3600 seconds".into());
                }
                let cue = self.show.sequences.get_mut(&id).and_then(|s| s.cues.get_mut(cue)).ok_or("Unknown cue")?;
                match param {
                    CueParam::Time => cue.time = value,
                    CueParam::Fade => cue.fade = value,
                    CueParam::Delay => cue.delay = value,
                }
            }
            Field::ChannelValue(channel) => {
                let value: f32 = text.parse().map_err(|_| "Type a value from 0 to 100".to_string())?;
                if !(0.0..=100.0).contains(&value) {
                    return Err("Type a value from 0 to 100".into());
                }
                self.set_control(channel, value / 100.0);
            }
            Field::WheelValue(target) => self.set_wheel_number(target, &text)?,
            Field::ShapeColour => {
                let count = super::history::PALETTE.len();
                let number: usize = text.trim().parse().map_err(|_| format!("Type a colour from 1 to {count}"))?;
                if !(1..=count).contains(&number) {
                    return Err(format!("Type a colour from 1 to {count}"));
                }
                self.flat_colour(number - 1);
            }
            Field::ShapeText(view, index) => {
                let text = non_empty(&text)?.to_string();
                if let Some(shape) = self.show.views.get_mut(&view).and_then(|v| v.shapes.get_mut(index)) {
                    shape.kind = crate::show::ShapeKind::Text(text);
                }
            }
            Field::PoolGroupName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(group) = self.show.pool_groups.get_mut(&number) {
                    group.name = name;
                }
            }
            Field::PageName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(page) = self.pages.get_mut(&number) {
                    page.name = name;
                }
            }
            Field::WebPort => {
                let port: u16 = parse_number(&text)?;
                if port < 1024 {
                    return Err("Use a port from 1024 to 65535".into());
                }
                self.settings.web.port = port;
            }
            Field::ActionName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(action) = self.show.actions.get_mut(&number) {
                    action.name = name;
                }
            }
            Field::Clock(index) => self.settings.clock.set(index, &text)?,
            Field::Remote(index, column) => {
                self.checkpoint();
                self.set_remote(index, column, &text)?;
            }
            Field::AutoNumber(index) => {
                let value: u32 = parse_number(&text)?;
                let (low, high) = super::autocreate::NUMBER_RANGES[index as usize];
                self.auto.numbers[index as usize] = value.clamp(low, high);
            }
            Field::FilterName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(filter) = self.show.filters.get_mut(&number) {
                    filter.name = name;
                }
            }
            Field::WorldName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(world) = self.show.worlds.get_mut(&number) {
                    world.name = name;
                }
            }
            Field::ItemName(kind, number) => {
                use crate::screens::PoolKind;
                let name = non_empty(&text)?.to_string();
                let show = &mut self.show;
                match kind {
                    PoolKind::Timers => show.timers.get_mut(&number).map(|i| i.name = name),
                    PoolKind::Agenda => show.agenda.get_mut(&number).map(|i| i.name = name),
                    PoolKind::Profiles => show.profiles.get_mut(&number).map(|i| i.name = name),
                    PoolKind::Images => show.images.get_mut(&number).map(|i| i.name = name),
                    PoolKind::Gels => show.gels.get_mut(&number).map(|i| i.name = name),
                    PoolKind::Timecode => show.timecodes.get_mut(&number).map(|i| i.name = name),
                    _ => None,
                };
            }
            Field::TrickName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(trick) = self.show.tricks.get_mut(&number) {
                    trick.name = name;
                }
            }
            Field::PanelColumns(index) => {
                let columns: u16 = parse_number(&text)?;
                if !(1..=64).contains(&columns) {
                    return Err("Use 1 to 64 columns".into());
                }
                if let Some(panel) = self.screens[self.current].panels.get_mut(index) {
                    panel.columns = columns;
                }
            }
            Field::LockPassword => {
                let keys = std::mem::take(&mut self.lock_pending);
                self.lock_with_password(&keys, entry_text(&self.entry));
            }
            Field::UnlockPassword => {
                let keys = self.lock_pending.clone();
                self.unlock_with_password(&keys, entry_text(&self.entry))?;
                self.lock_pending.clear();
            }
            Field::MasterPassword => {
                let password = non_empty(&text)?.to_string();
                self.show.master_password = password;
            }
            Field::DisplayName(id) => {
                let name = non_empty(&text)?.to_string();
                self.rename_display(id, name);
            }
            Field::ScreenName(index) => {
                let name = non_empty(&text)?.to_string();
                if let Some(screen) = self.screens.get_mut(index) {
                    screen.name = Some(name);
                }
            }
            Field::BankName(index) => {
                let name = non_empty(&text)?.to_string();
                self.bank_names.insert(index, name);
            }
            Field::BackLevels => {
                let levels: u32 = parse_number(&text)?;
                if !(1..=100).contains(&levels) {
                    return Err("Use 1 to 100 steps".into());
                }
                self.settings.back = levels;
            }
            Field::BackupMinutes => {
                let minutes: u32 = parse_number(&text)?;
                if !(1..=240).contains(&minutes) {
                    return Err("Use 1 to 240 minutes".into());
                }
                self.backups.minutes = minutes;
            }
            Field::BackupLimit => {
                let limit: u32 = parse_number(&text)?;
                if !(1..=crate::file::MAX_BACKUPS).contains(&limit) {
                    return Err(format!("Keep 1 to {} backups", crate::file::MAX_BACKUPS));
                }
                self.backups.limit = limit;
            }
            Field::ViewName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(view) = self.show.views.get_mut(&number) {
                    view.name = name;
                }
            }
            Field::ShapeValue(index) => {
                let value: f32 = text.replace(',', ".").trim_end_matches('m').trim().parse().map_err(|_| "Type a number".to_string())?;
                self.shape.set(super::shapes::ShapeParam::from_index(index), value);
            }
            Field::MasterName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(master) = self.show.masters.get_mut(number as usize - 1) {
                    master.name = name;
                }
            }
            Field::StageName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(stage) = self.show.stages.get_mut(&number) {
                    stage.name = name;
                }
            }
            Field::IconName(number) => {
                let name = non_empty(&text)?.to_string();
                if let Some(icon) = self.show.icons.get_mut(&number) {
                    icon.name = name;
                }
            }
        }
        Ok(())
    }
}

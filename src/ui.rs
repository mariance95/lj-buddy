use egui::{Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::effects::Channel;
use crate::output::{self, Adapter, Output, UsbDevice};
use crate::file::BackupSettings;
use crate::screens::{self, FaderScreen, Grid, Page, PoolKind, SCREENS_PER_PAGE, Screen, View};
use crate::show::{Camera, POOL_SIZE, Show};
use crate::theme::{ACCENT, BG, DIM, ERROR, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT, INK};

mod actions;
mod autocreate;
mod banks;
mod clock;
mod commands;
mod controls;
mod displays;
mod editing;
mod effects;
mod executors;
mod files;
mod group_edit;
mod locks;
mod masters;
mod midi;
mod more_pools;
mod history;
mod icons;
mod library;
mod live;
mod pages;
mod pools;
mod programmer;
mod remote;
mod setup;
mod setup_home;
mod setup_pages;
mod shapes;
mod sheets;
mod stage;
mod stage3d;
mod terminal;
mod update;
mod wheels;

use programmer::Function;
use setup::{AddFixtures, Confirm, Entry, SetupTab};

const SCREEN_COUNT: usize = SCREENS_PER_PAGE;
const HEADER: f32 = 30.0;
const SQUARE_ZONE: f32 = 30.0;
const SCREEN_BUTTON: f32 = 56.0;
const LONG_PRESS: f64 = 0.5;
const SCREENS_KEY: &str = "screens";
const SESSION_KEY: &str = "session";
const SETTINGS_KEY: &str = "settings";
const SHOW_KEY: &str = "show";

fn ten() -> u32 {
    10
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Settings {
    grid: Grid,
    output: Output,
    #[serde(default = "ten")]
    back: u32,
    #[serde(default)]
    web: remote::WebSettings,
    /// Computer keys ("F1", "Ctrl+S"…) and the console keys they press.
    #[serde(default = "setup_home::default_shortcuts")]
    shortcuts: BTreeMap<String, String>,
    #[serde(default)]
    clock: setup_pages::ClockSettings,
    #[serde(default)]
    theme: crate::theme::Theme,
    /// Night mode: dark panels. Off, they turn light for daylight.
    #[serde(default = "yes")]
    night: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self { grid: Grid::default(), output: Output::default(), back: ten(), web: remote::WebSettings::default(), shortcuts: setup_home::default_shortcuts(), clock: Default::default(), theme: Default::default(), night: true }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Session {
    page: u16,
    pages: BTreeMap<u16, Page>,
    fader_screens: Vec<FaderScreen>,
    backups: BackupSettings,
    path: Option<PathBuf>,
    bank_names: BTreeMap<usize, String>,
    displays: Vec<screens::Display>,
}

impl Default for Session {
    fn default() -> Self {
        Self { page: 1, pages: BTreeMap::new(), fader_screens: vec![FaderScreen::faders()], backups: BackupSettings::default(), path: None, bank_names: BTreeMap::new(), displays: Vec::new() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Main {
    #[default]
    Grid,
    Bank(usize),
}

struct Picker {
    cell: (u8, u8),
    category: usize,
}

#[derive(Clone, Copy)]
enum Drag {
    Move { panel: usize, grab: (i16, i16) },
    Resize { panel: usize },
}

enum Action {
    Open(u8, u8),
    PoolTap(PoolKind, u16, pools::CallMode),
    /// A place of a pool in Flash mode pressed (true) or released.
    PoolFlash(PoolKind, u16, bool),
    /// A range swiped across a pool while Move, Copy, Delete or Assign waits.
    PoolRange(PoolKind, u16, u16),
    SlotHold(PoolKind, u16),
    SlotDouble(PoolKind, u16),
    SlotMenu(PoolKind, u16, Rect),
    Scroll(usize, i16),
    SetScroll(usize, u16),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Screen(usize),
    Panel(usize),
    Sheet(usize),
    Form(u32),
    Bank(usize),
    AddBank,
    Layer(usize),
    Exec(u32, usize),
    Slot(PoolKind, u16),
    Display(u32),
}

struct Menu {
    target: Target,
    anchor: Rect,
}

pub struct Console {
    show: Show,
    line: String,
    message: Result<String, String>,
    focus_line: bool,
    screens: Vec<Screen>,
    current: usize,
    picker: Option<Picker>,
    drag: Option<Drag>,
    grid_rect: Rect,
    press: Option<(Target, f64)>,
    long_pressed: bool,
    menu: Option<Menu>,
    clipboard: Option<Screen>,
    moving: Option<usize>,
    sheet_anchor: Option<usize>,
    pool_drag: Option<(usize, u16, f32)>,
    programmer_open: bool,
    settings: Settings,
    setup_open: bool,
    setup_tab: SetupTab,
    setup_group: Option<u32>,
    entry: Option<Entry>,
    adding: Option<AddFixtures>,
    adapter_picker: Option<usize>,
    confirm: Option<Confirm>,
    adapters: Vec<Adapter>,
    usb_picker: Option<usize>,
    usb_devices: Vec<UsbDevice>,
    function: Option<Function>,
    function_source: Option<(PoolKind, u16)>,
    channel: Channel,
    attribute_bank: bool,
    command_button: Rect,
    effects_open: bool,
    effects_button: Rect,
    effect_edit: Option<u32>,
    effect_slot: Option<u32>,
    effect_store_open: bool,
    form_picker: bool,
    form_anchor: Rect,
    point_drag: Option<usize>,
    pad_drag: Option<effects::PadDrag>,
    camera: Camera,
    pages: BTreeMap<u16, Page>,
    page: u16,
    pages_open: bool,
    pages_button: Rect,
    fader_screens: Vec<FaderScreen>,
    main: Main,
    bank_editor: Option<usize>,
    bank_moving: Option<usize>,
    path: Option<PathBuf>,
    backups: BackupSettings,
    last_backup: f64,
    save_menu: bool,
    save_tap: Option<f64>,
    save_button_rect: Rect,
    confirm_exit: bool,
    confirm_new: bool,
    allow_close: bool,
    colour_picker: Option<(PoolKind, usize)>,
    window_options: Option<usize>,
    /// The pool one square big whose grid is open: (screen, window).
    pool_popup: Option<(usize, usize)>,
    pool_popup_rect: Option<Rect>,
    ramp_stop: Option<usize>,
    ramp_drag: Option<effects::RampDrag>,
    playback: BTreeMap<(u16, u32), crate::playback::ExecState>,
    exec_effects: BTreeSet<u32>,
    exec_editor: Option<executors::ExecEditor>,
    store_choice: Option<(u16, u32)>,
    pressed_keys: BTreeSet<(u32, usize)>,
    effect_layer: usize,
    attribute_picker: bool,
    value_drag: f32,
    undo: Vec<history::Snapshot>,
    master: f32,
    blackout: bool,
    slot_hold: Option<Target>,
    effect_original: Option<crate::effects::Effect>,
    effect_switch: Option<u32>,
    style_editor: Option<history::StyleTarget>,
    style_colour: usize,
    style_width: f32,
    view3d: stage3d::View3d,
    now: f64,
    clear_taps: Vec<f64>,
    wheels_open: bool,
    wheels_button: Rect,
    wheels_rect: Rect,
    wheel_page: usize,
    wheel_attribute: Option<crate::show::Attribute>,
    wheel_accum: egui::Vec2,
    /// How far a wheel turns per pixel dragged: see wheels::RESOLUTIONS.
    wheel_resolution: usize,
    saving: Option<files::Saving>,
    shape: shapes::ShapeTool,
    masters_open: bool,
    masters_button: Rect,
    master_taps: BTreeMap<u8, Vec<f64>>,
    groups_open: bool,
    groups_button: Rect,
    group_holds: BTreeMap<u32, crate::playback::Hold>,
    wheel_turn: [f32; 4],
    current_view: Option<u16>,
    /// Keeps the ids of a playback screen apart when it shows in a window too (0: the main bank view).
    bank_salt: usize,
    /// Store on a View or Stage View that has fixtures: Merge, Overwrite or Cancel.
    layout_store: Option<(PoolKind, u16)>,
    /// Store on a preset or group that exists: waiting for Merge, Overwrite or Remove.
    pool_store_choice: Option<(PoolKind, u16)>,
    /// Pool places waiting for Delete to be confirmed.
    delete_confirm: Option<(PoolKind, Vec<u16>)>,
    /// Delete pressed twice: no question.
    delete_direct: bool,
    /// The Filter being edited.
    filter_editor: Option<u16>,
    auto: autocreate::AutoCreate,
    updater: update::Updater,
    /// The console key waiting for a computer key in the shortcuts page.
    shortcut_capture: Option<String>,
    /// Analog, MIDI or DMX remotes in Remote Inputs Setup.
    remote_tab: usize,
    /// The line of Remote Inputs Setup picked for Delete.
    remote_row: Option<usize>,
    midi: midi::MidiIn,
    /// The remote line waiting for a MIDI message to learn its note and channel.
    midi_learn: Option<usize>,
    /// Remote lines held down by MIDI now.
    midi_held: std::collections::BTreeSet<usize>,
    /// The theme the screen is drawn with now.
    drawn_theme: Option<(crate::theme::Theme, bool)>,
    /// The LJTrick being edited.
    trick_editor: Option<u16>,
    /// The Timer, Agenda, DMX Profile, Image, Gel or Timecode show being edited.
    item_editor: Option<(PoolKind, u16)>,
    tc: more_pools::TcState,
    /// A command being typed to add to a timecode show.
    tc_line: String,
    /// The minute the Agenda last looked at.
    agenda_ran: String,
    /// A range being swiped across a pool window: the window, its pool, first and last place.
    pool_range: Option<(Id, PoolKind, u16, u16)>,
    /// A swiped range waiting for Move or Copy to be told where it goes.
    range_source: Option<(PoolKind, u16, u16)>,
    /// The Icons pool place whose picture is being chosen.
    icon_picker: Option<u16>,
    stage_edit: bool,
    stage_tool: stage::StageTool,
    /// The drawn shapes picked in the 2D edit (fixtures are picked with the selection).
    stage_shapes: Vec<usize>,
    stage_drag: Option<stage::StageDrag>,
    flat_tool: stage::FlatTool,
    flat_amount: [f32; 4],
    /// Pool objects picked in the 2D edit.
    stage_pool: Vec<usize>,
    flat_mouse: stage::MouseMode,
    /// Where the last 2D view was drawn (Zoom to Fit fits in it).
    flat_area: Rect,
    /// Assign of a range of pool objects (Assign Preset 4.1 Thru 4.8) waiting for a tap on a 2D view.
    layout_assign: Vec<(PoolKind, u16)>,
    /// The open tab of the 2D view options.
    layout_tab: usize,
    /// The pool place held down in a Flash mode window.
    pool_flash: Option<(PoolKind, u16)>,
    /// +1 while the + key is held, -1 for the - key: the next group tap adds or takes out.
    pool_held: i8,
    /// Where the picked things of the 2D view were when an align was picked, and which axes it spread.
    flat_align: Option<(Vec<(stage::StageItem, Pos2)>, [bool; 2])>,
    shape_colour: usize,
    remote: remote::Remote,
    device: screens::Device,
    controls_open: Option<controls::Feature>,
    effect_store_choice: Option<u32>,
    attributes_open: bool,
    attributes_button: Rect,
    attributes_rect: Rect,
    library_open: bool,
    controls_raw: bool,
    editing: Option<editing::Editing>,
    copy_plan: Option<commands::CopyPlan>,
    log: Vec<terminal::LogLine>,
    logged: Option<Result<String, String>>,
    console_open: bool,
    console_button: Rect,
    tab_at: f64,
    sheet_link: Option<(usize, usize, View)>,
    sheet_cursor: (usize, usize),
    sheet_hold: bool,
    sheet_reveal: bool,
    sheet_backup: Option<sheets::SheetBackup>,
    world_edit: bool,
    world_tool: stage3d::WorldTool,
    world_axis: stage3d::Axis,
    align_amount: [f32; 4],
    align_base: Option<Vec<(u32, crate::show::Place)>>,
    align_touched: [bool; 4],
    lock_pending: Vec<String>,
    copy_source: Option<CopySource>,
    armed_line: bool,
    controls_anchor: Option<Rect>,
    editor_bottom: f32,
    screen_options: Option<usize>,
    bank_names: BTreeMap<usize, String>,
    group_edit: Option<group_edit::GroupEdit>,
    band_start: Option<Pos2>,
    edit_bar_rect: Rect,
    controls_left: bool,
    action_editor: Option<u16>,
    action_line: String,
    displays: Vec<screens::Display>,
    /// The display being drawn: 0 is the main one, any other number a display id.
    display: u32,
    /// The display whose window shows the menus and dialogs.
    focus_display: u32,
    display_states: BTreeMap<u32, displays::DisplayState>,
    displays_open: bool,
    displays_button: Rect,
    display_delete: Option<u32>,
    #[cfg(not(target_arch = "wasm32"))]
    transmitter: Option<crate::transmit::Transmitter>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum CopySource {
    Screen(usize),
    Exec(u16, u32),
}

/// What a start reads from the saved state, parsed apart from the window so the splash keeps moving.
pub struct Loaded {
    session: Session,
    settings: Settings,
    show: Show,
    live: Option<live::LiveState>,
}

/// A copy of the saved strings that another thread can parse.
#[derive(Default)]
#[cfg(not(target_arch = "wasm32"))]
pub struct Stored(std::collections::HashMap<String, String>);

#[cfg(not(target_arch = "wasm32"))]
impl Stored {
    pub fn copy(storage: Option<&dyn eframe::Storage>) -> Self {
        let keys = [SESSION_KEY, SCREENS_KEY, SETTINGS_KEY, SHOW_KEY, live::LIVE_KEY];
        Self(keys.iter().filter_map(|k| Some((k.to_string(), storage?.get_string(k)?))).collect())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl eframe::Storage for Stored {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

impl Console {
    #[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        Self::from_loaded(Self::load(storage))
    }

    pub fn load(storage: Option<&dyn eframe::Storage>) -> Loaded {
        let mut session: Session = storage.and_then(|s| eframe::get_value(s, SESSION_KEY)).unwrap_or_default();
        if session.pages.is_empty() {
            let mut first = Page::new(1);
            if let Some(old) = storage.and_then(|s| eframe::get_value::<Vec<Screen>>(s, SCREENS_KEY)) {
                first.screens = old;
            }
            session.pages.insert(1, first);
        }
        session.page = session.page.max(1);
        let settings = storage.and_then(|s| eframe::get_value(s, SETTINGS_KEY)).unwrap_or_default();
        let mut show: Show = storage.and_then(|s| eframe::get_value(s, SHOW_KEY)).unwrap_or_else(Show::demo);
        show.normalize();
        let live: Option<live::LiveState> = storage.and_then(|s| eframe::get_value(s, live::LIVE_KEY));
        Loaded { session, settings, show, live }
    }

    pub fn from_loaded(loaded: Loaded) -> Self {
        let Loaded { mut session, settings, show, live } = loaded;
        let mut screens = session.pages.entry(session.page).or_insert_with(|| Page::new(session.page)).screens.clone();
        grow(&mut screens, SCREEN_COUNT);
        let mut console = Self {
            show,
            line: String::new(),
            message: Ok("Tap an empty part of the screen to open a window".into()),
            focus_line: true,
            screens,
            current: 0,
            picker: None,
            drag: None,
            grid_rect: Rect::NOTHING,
            press: None,
            long_pressed: false,
            menu: None,
            clipboard: None,
            moving: None,
            sheet_anchor: None,
            pool_drag: None,
            programmer_open: false,
            settings,
            setup_open: false,
            setup_tab: SetupTab::Home,
            setup_group: None,
            entry: None,
            adding: None,
            adapter_picker: None,
            confirm: None,
            adapters: output::adapters(),
            usb_picker: None,
            usb_devices: output::usb_devices(),
            function: None,
            function_source: None,
            channel: Channel::Dimmer,
            attribute_bank: false,
            command_button: Rect::NOTHING,
            effects_open: false,
            effects_button: Rect::NOTHING,
            effect_edit: None,
            effect_slot: None,
            effect_store_open: false,
            form_picker: false,
            form_anchor: Rect::NOTHING,
            point_drag: None,
            pad_drag: None,
            camera: Camera::default(),
            pages: session.pages,
            page: session.page,
            pages_open: false,
            pages_button: Rect::NOTHING,
            fader_screens: session.fader_screens,
            main: Main::Grid,
            bank_editor: None,
            bank_moving: None,
            path: session.path,
            backups: session.backups,
            last_backup: 0.0,
            save_menu: false,
            save_tap: None,
            save_button_rect: Rect::NOTHING,
            confirm_exit: false,
            confirm_new: false,
            allow_close: false,
            colour_picker: None,
            window_options: None,
            pool_popup: None,
            pool_popup_rect: None,
            ramp_stop: None,
            ramp_drag: None,
            playback: BTreeMap::new(),
            exec_effects: BTreeSet::new(),
            exec_editor: None,
            store_choice: None,
            pressed_keys: BTreeSet::new(),
            effect_layer: 0,
            attribute_picker: false,
            value_drag: 0.0,
            undo: Vec::new(),
            master: 1.0,
            blackout: false,
            slot_hold: None,
            effect_original: None,
            effect_switch: None,
            style_editor: None,
            style_colour: 0,
            style_width: 7.0,
            view3d: stage3d::View3d::default(),
            now: 0.0,
            clear_taps: Vec::new(),
            wheels_open: false,
            wheels_button: Rect::NOTHING,
            wheels_rect: Rect::NOTHING,
            wheel_page: 0,
            wheel_attribute: None,
            wheel_accum: egui::Vec2::ZERO,
            wheel_resolution: 2,
            saving: None,
            shape: shapes::ShapeTool::default(),
            masters_open: false,
            masters_button: Rect::NOTHING,
            master_taps: BTreeMap::new(),
            groups_open: false,
            groups_button: Rect::NOTHING,
            group_holds: BTreeMap::new(),
            wheel_turn: [0.0; 4],
            current_view: None,
            bank_salt: 0,
            layout_store: None,
            pool_store_choice: None,
            delete_confirm: None,
            delete_direct: false,
            filter_editor: None,
            auto: autocreate::AutoCreate::default(),
            updater: update::Updater::default(),
            shortcut_capture: None,
            remote_tab: 1,
            remote_row: None,
            midi: Default::default(),
            midi_learn: None,
            midi_held: Default::default(),
            drawn_theme: None,
            trick_editor: None,
            item_editor: None,
            tc: Default::default(),
            tc_line: String::new(),
            agenda_ran: String::new(),
            pool_range: None,
            range_source: None,
            icon_picker: None,
            stage_edit: false,
            stage_tool: stage::StageTool::Pan,
            stage_shapes: Vec::new(),
            flat_tool: stage::FlatTool::Move,
            flat_amount: stage::FLAT_START,
            stage_pool: Vec::new(),
            flat_mouse: stage::MouseMode::Select,
            flat_area: Rect::NOTHING,
            layout_assign: Vec::new(),
            layout_tab: 0,
            pool_flash: None,
            pool_held: 0,
            flat_align: None,
            stage_drag: None,
            shape_colour: 0,
            remote: remote::Remote::default(),
            device: screens::Device::Console,
            controls_open: None,
            effect_store_choice: None,
            attributes_open: false,
            attributes_button: Rect::NOTHING,
            attributes_rect: Rect::NOTHING,
            library_open: false,
            controls_raw: false,
            editing: None,
            copy_plan: None,
            log: Vec::new(),
            logged: None,
            console_open: false,
            console_button: Rect::NOTHING,
            tab_at: 0.0,
            sheet_link: None,
            sheet_cursor: (0, 0),
            sheet_hold: true,
            sheet_reveal: false,
            sheet_backup: None,
            world_edit: false,
            world_tool: stage3d::WorldTool::Move,
            world_axis: stage3d::Axis::Local,
            align_amount: [0.0; 4],
            align_base: None,
            align_touched: [false; 4],
            lock_pending: Vec::new(),
            copy_source: None,
            armed_line: false,
            controls_anchor: None,
            editor_bottom: 0.0,
            screen_options: None,
            bank_names: session.bank_names.clone(),
            group_edit: None,
            band_start: None,
            edit_bar_rect: Rect::NOTHING,
            controls_left: false,
            action_editor: None,
            action_line: String::new(),
            displays: session.displays,
            display: 0,
            focus_display: 0,
            display_states: BTreeMap::new(),
            displays_open: false,
            displays_button: Rect::NOTHING,
            display_delete: None,
            #[cfg(not(target_arch = "wasm32"))]
            transmitter: None,
        };
        if let Some(live) = live {
            console.restore_live(live);
        }
        console
    }

    fn grid(&self) -> Grid {
        self.screens.get(self.current).and_then(|s| s.grid).unwrap_or(self.device_grid())
    }

    fn device_grid(&self) -> Grid {
        match self.device {
            screens::Device::Console => self.settings.grid,
            screens::Device::Tablet => self.show.devices.tablet,
            screens::Device::Phone => self.show.devices.phone,
        }
    }

    fn device_screens(&mut self) -> Vec<Screen> {
        let device = self.device;
        let grid = self.device_grid();
        let console = self.settings.grid;
        let page = self.pages.entry(self.page).or_insert_with(|| Page::new(self.page));
        if page.screens_for(device).is_empty() {
            let mut screens = if device == screens::Device::Tablet { page.screens.clone() } else { Vec::new() };
            screens.truncate(SCREEN_COUNT);
            grow(&mut screens, SCREEN_COUNT);
            for screen in &mut screens {
                screen.rescale(console, grid);
            }
            *page.screens_for_mut(device) = screens;
        }
        let mut screens = page.screens_for(device).clone();
        grow(&mut screens, SCREEN_COUNT);
        screens
    }

    fn modal_open(&self) -> bool {
        self.picker.is_some()
            || self.entry.is_some()
            || self.adding.is_some()
            || self.adapter_picker.is_some()
            || self.usb_picker.is_some()
            || self.effect_store_open
            || self.bank_editor.is_some()
            || self.confirm_exit
            || self.confirm_new
            || self.exec_editor.is_some()
            || self.store_choice.is_some()
            || self.effect_store_choice.is_some()
            || self.library_open
            || self.copy_plan.is_some()
            || self.action_editor.is_some()
            || self.attribute_picker
            || self.effect_switch.is_some()
            || self.style_editor.is_some()
            || self.colour_picker.is_some()
            || self.window_options.is_some()
            || self.display_delete.is_some()
            || self.layout_store.is_some()
            || self.pool_store_choice.is_some()
            || self.delete_confirm.is_some()
            || self.filter_editor.is_some()
            || self.trick_editor.is_some()
            || self.item_editor.is_some()
            || self.icon_picker.is_some()
    }

    fn long_press(&mut self, ui: &Ui, response: &Response, target: Target) -> bool {
        let now = ui.input(|i| i.time);
        if response.is_pointer_button_down_on() {
            let still = ui.input(|i| match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                (Some(from), Some(to)) => from.distance(to) < 10.0,
                _ => false,
            });
            let started = match self.press {
                Some((pressed, at)) if pressed == target => at,
                _ => {
                    self.press = Some((target, now));
                    self.long_pressed = false;
                    now
                }
            };
            ui.ctx().request_repaint();
            if still && now - started >= LONG_PRESS && !self.long_pressed {
                self.long_pressed = true;
                return true;
            }
        } else if self.press.is_some_and(|(pressed, _)| pressed == target) {
            self.press = None;
        }
        false
    }

    fn select_screen(&mut self, index: usize) {
        if let Some(source) = self.moving.take()
            && source != index
        {
            self.screens.swap(source, index);
            self.message = Ok(format!("Screen {} moved to Screen {}", source + 1, index + 1));
        }
        self.current = index;
        self.drag = None;
        if self.display == 0 {
            self.setup_open = false;
        }
        self.main = Main::Grid;
    }

    fn screen_menu_action(&mut self, screen: usize, action: &str) {
        if matches!(action, "Clear" | "Paste" | "Move") && self.refuse(self.screen_locked(screen), format!("Screen {}.{}", self.page, screen + 1)) {
            return;
        }
        match action {
            "Copy" => {
                self.clipboard = Some(self.screens[screen].clone());
                self.message = Ok(format!("Screen {} copied", screen + 1));
            }
            "Paste" => {
                if let Some(copy) = &self.clipboard {
                    self.screens[screen] = copy.clone();
                    self.message = Ok(format!("Pasted into Screen {}", screen + 1));
                }
            }
            "Move" => {
                self.moving = Some(screen);
                self.message = Ok(format!("Click the screen where Screen {} should go", screen + 1));
            }
            "Clear" => {
                self.screens[screen].panels.clear();
                self.message = Ok(format!("Screen {} cleared", screen + 1));
            }
            "Options" => self.screen_options = Some(screen),
            _ => {}
        }
        self.drag = None;
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        if ui.available_width() < 900.0 {
            egui::ScrollArea::horizontal()
                .id_salt("narrow-bar")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        for index in self.screen_range() {
                            self.screen_button(ui, index);
                        }
                        ui.separator();
                        self.bank_buttons(ui);
                        ui.separator();
                        self.link_status(ui);
                    });
                });
            return;
        }
        ui.horizontal_centered(|ui| {
            let logo = ui.add(egui::Label::new(RichText::new("LJ").strong().size(18.0).color(ACCENT)).sense(Sense::click()));
            ui.add_space(-6.0);
            let buddy = ui.add(egui::Label::new(RichText::new("Buddy").strong().size(18.0)).sense(Sense::click()));
            if logo.double_clicked() || buddy.double_clicked() {
                let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            ui.add_space(20.0);
            for index in self.screen_range() {
                self.screen_button(ui, index);
            }
            ui.add_space(4.0);
            ui.separator();
            let room = (ui.available_width() - files::SAVE_WIDTH - files::SETUP_WIDTH - 32.0).max(60.0);
            let top = ui.min_rect().top();
            let strip = Rect::from_min_size(pos2(ui.cursor().left(), top), vec2(room, SCREEN_BUTTON + 18.0));
            ui.allocate_rect(strip, Sense::hover());
            ui.scope_builder(UiBuilder::new().max_rect(strip).layout(Layout::left_to_right(Align::Min)), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("fader-screens")
                    .max_width(room)
                    .max_height(SCREEN_BUTTON + 18.0)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| self.bank_buttons(ui));
                    });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.display != 0 {
                    ui.label(RichText::new(self.display_name(self.display)).strong().size(16.0).color(ACCENT));
                } else if self.device != screens::Device::Console && !cfg!(target_arch = "wasm32") {
                    self.device_done(ui);
                } else if cfg!(target_arch = "wasm32") {
                    self.link_status(ui);
                } else {
                    self.save_button(ui);
                    self.setup_button(ui);
                }
            });
        });
    }

    fn screen_name(&self, index: usize) -> String {
        self.screens.get(index).and_then(|s| s.name.clone()).unwrap_or_else(|| format!("Screen {}", index + 1))
    }

    fn screen_button(&mut self, ui: &mut Ui, index: usize) {
        let (whole, response) = ui.allocate_exact_size(vec2(SCREEN_BUTTON, SCREEN_BUTTON + 18.0), Sense::click());
        let rect = Rect::from_min_size(whole.min, vec2(SCREEN_BUTTON, SCREEN_BUTTON));
        let label = Rect::from_min_max(pos2(whole.left(), rect.bottom() + 2.0), whole.max);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Screen {}", index + 1)));

        if self.long_press(ui, &response, Target::Screen(index)) || response.secondary_clicked() {
            self.menu = Some(Menu { target: Target::Screen(index), anchor: rect });
        }
        if response.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else if self.lock_function().is_some() {
                self.lock_tap(vec![format!("screen/{}.{}", self.page, index + 1)]);
            } else if self.screen_style_tap(index) {
            } else if matches!(self.function, Some(Function::Delete | Function::Copy | Function::Move)) && self.refuse(self.screen_locked(index), format!("Screen {}.{}", self.page, index + 1)) {
                self.function = None;
            } else if self.function == Some(Function::Label) {
                self.function = None;
                self.entry = Some(setup::Entry::letters(setup::Field::ScreenName(index), format!("Name for Screen {}.{}", self.page, index + 1), self.screen_name(index)));
            } else if self.function == Some(Function::Delete) {
                self.checkpoint();
                self.screens[index].panels.clear();
                self.function = None;
                self.message = Ok(format!("Screen {}.{} deleted", self.page, index + 1));
            } else if matches!(self.function, Some(Function::Copy | Function::Move)) {
                let moving = self.function == Some(Function::Move);
                match self.copy_source {
                    Some(CopySource::Screen(from)) if from != index => {
                        self.checkpoint();
                        self.screens[index] = self.screens[from].clone();
                        if moving {
                            self.screens[from] = Screen::default();
                        }
                        self.function = None;
                        self.copy_source = None;
                        self.message = Ok(format!("Screen {}.{} {} to {}.{}", self.page, from + 1, if moving { "moved" } else { "copied" }, self.page, index + 1));
                    }
                    _ => {
                        self.copy_source = Some(CopySource::Screen(index));
                        self.message = Ok(format!("Screen {}.{}: now tap where it goes", self.page, index + 1));
                    }
                }
            } else {
                self.select_screen(index);
            }
        }

        let active = index == self.current && !(self.setup_open && self.display == 0) && self.main == Main::Grid;
        let painter = ui.painter();
        let border = if self.moving == Some(index) {
            Stroke::new(2.0, ERROR)
        } else if active {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::new(1.0, if response.hovered() { DIM() } else { LINE() })
        };
        painter.rect(rect, crate::theme::round(6.0), if active { PANEL3() } else { PANEL2() }, border, StrokeKind::Inside);
        painter.text(rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, format!("{}.{}", self.page, index + 1), FontId::monospace(11.0), if active { ACCENT } else { DIM() });
        if self.screen_locked(index) && !self.global_locked() {
            locks::lock_icon(painter, rect.right_top() + vec2(-9.0, 9.0), 12.0, locks::LOCK);
        }

        painter.rect(label, crate::theme::round(3.0), if active { PANEL3() } else { PANEL() }, Stroke::new(1.0, if active { ACCENT.gamma_multiply(0.6) } else { LINE() }), StrokeKind::Inside);
        painter.with_clip_rect(label).text(label.center(), Align2::CENTER_CENTER, self.screen_name(index), FontId::proportional(10.0), if active { ACCENT } else { DIM() });
        if let Some(style) = &self.screens[index].style {
            let square = Rect::from_center_size(rect.center() + vec2(0.0, 6.0), vec2(SCREEN_BUTTON - 20.0, SCREEN_BUTTON - 20.0));
            pools::draw_style(&painter.with_clip_rect(square), square, style);
            return;
        }
        let preview = Rect::from_center_size(rect.center() + vec2(0.0, 7.0), vec2(SCREEN_BUTTON - 10.0, (SCREEN_BUTTON - 10.0) / 2.0));
        painter.rect_filled(preview, crate::theme::round(2.0), BG());
        let grid = self.screens[index].grid.unwrap_or(self.device_grid());
        let mut sizes = self.device.grid_options();
        sizes.sort_by_key(|g| g.rows as u16 * g.columns as u16);
        let rank = sizes.iter().position(|g| *g == grid).unwrap_or(1).min(3);
        let lines = [4, 6, 8, 10][rank];
        for step in 1..lines {
            let x = preview.left() + preview.width() * step as f32 / lines as f32;
            painter.line_segment([pos2(x, preview.top()), pos2(x, preview.bottom())], Stroke::new(1.0, Color32::from_gray(34)));
        }
        for step in 1..lines / 2 {
            let y = preview.top() + preview.height() * step as f32 / (lines / 2) as f32;
            painter.line_segment([pos2(preview.left(), y), pos2(preview.right(), y)], Stroke::new(1.0, Color32::from_gray(34)));
        }
        let cell = vec2(preview.width() / grid.columns as f32, preview.height() / grid.rows as f32);
        for panel in &self.screens[index].panels {
            let a = panel.area;
            let block = Rect::from_min_size(preview.min + vec2(a.x as f32 * cell.x, a.y as f32 * cell.y), vec2(a.w as f32 * cell.x, a.h as f32 * cell.y));
            let colour = panel.view.pool().map_or(ACCENT.gamma_multiply(0.7), |kind| self.pool_colour(kind));
            painter.rect_filled(block.shrink(0.5), crate::theme::round(1.0), colour);
        }
    }

    fn menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = &self.menu else { return };
        let (target, anchor) = (menu.target, menu.anchor);
        let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let (title, actions): (String, Vec<String>) = match target {
            Target::Screen(screen) => (format!("Screen {}", screen + 1), words(&["Options", "Copy", "Paste", "Move", "Clear"])),
            Target::Panel(panel) | Target::Sheet(panel) => match self.screens[self.current].panels.get(panel) {
                Some(p) if matches!(target, Target::Panel(_)) => (p.view.name().to_string(), words(&["Remove"])),
                Some(p) => (p.view.name().to_string(), self.sheet_options(p.view)),
                None => {
                    self.menu = None;
                    return;
                }
            },
            Target::Form(form) => (self.show.forms.iter().find(|f| f.id == form).map(|f| f.name.clone()).unwrap_or_default(), words(&["Delete"])),
            Target::Bank(screen) => (format!("Fader screen {}", screen + 1), words(&["Edit", "Copy", "Move", "Delete"])),
            Target::AddBank => ("New fader screen".into(), words(&["Faders", "Buttons"])),
            Target::Layer(_) => ("Attribute".into(), words(&["Remove"])),
            Target::Exec(index, _) => (format!("Exec {}.{index}", self.page), words(&["Edit"])),
            Target::Slot(kind, number) => {
                let mut actions = words(&["Label", "Style"]);
                if self.show.styles.contains_key(&pools::style_key(kind, number)) {
                    actions.push("Delete style".into());
                }
                actions.push("Delete".into());
                (format!("{} {number}", pools::pool_name(kind)), actions)
            }
            Target::Display(id) => (self.display_name(id), words(&["Rename", "Delete"])),
        };
        let mut chosen = None;
        let area = egui::Area::new(Id::unique("menu"))
            .order(egui::Order::Tooltip)
            .fixed_pos(anchor.left_bottom() + vec2(0.0, 6.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.label(RichText::new(title).monospace().color(DIM()));
                    let height = if actions.len() > 8 { 420.0 } else { f32::INFINITY };
                    egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height.min(420.0)).show(ui, |ui| {
                        for action in &actions {
                            let enabled = action != "Paste" || self.clipboard.is_some();
                            let danger = !matches!(target, Target::Sheet(_)) && matches!(action.as_str(), "Clear" | "Remove" | "Delete");
                            let text = RichText::new(action).size(15.0).color(if danger { ERROR } else { TEXT() });
                            if ui.add_enabled(enabled, egui::Button::new(text).min_size(vec2(150.0, 44.0))).clicked() {
                                chosen = Some(action.clone());
                            }
                        }
                    });
                });
            });
        if let Some(action) = chosen {
            match target {
                Target::Screen(screen) => self.screen_menu_action(screen, &action),
                Target::Panel(_) if self.screen_locked(self.current) => {
                    self.message = Err(format!("Screen {}.{} is locked", self.page, self.current + 1));
                }
                Target::Panel(panel) => {
                    self.screens[self.current].panels.remove(panel);
                    self.drag = None;
                    self.message = Ok("Window removed".into());
                }
                Target::Sheet(panel) => self.sheet_choice(panel, &action),
                Target::Form(form) => {
                    self.show.remove_form(form);
                    self.message = Ok("Custom form deleted".into());
                }
                Target::Bank(screen) => self.bank_action(screen, &action),
                Target::AddBank => self.bank_action(0, &action),
                Target::Layer(layer) => {
                    if let Some(effect) = self.effect_edit.and_then(|id| self.show.effect_mut(id)) {
                        if effect.layers.len() > 1 {
                            effect.layers.remove(layer);
                            self.effect_layer = 0;
                        } else {
                            self.message = Err("An effect needs at least one attribute".into());
                        }
                    }
                }
                Target::Exec(index, _) => self.open_exec_editor(self.page, index, None),
                Target::Slot(kind, number) => self.slot_menu_action(kind, number, &action),
                Target::Display(id) => self.display_menu_action(id, &action),
            }
            self.menu = None;
        } else if ctx.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && !area.response.rect.contains(pos)
            && !anchor.contains(pos)
        {
            self.menu = None;
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let attributes = small_toggle(ui, "<< Attributes", self.attributes_open, width, ACCENT);
        attributes.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Attributes"));
        self.attributes_button = attributes.rect;
        if attributes.clicked() {
            self.attributes_open = !self.attributes_open;
            if !self.attributes_open {
                self.controls_open = None;
            }
        }
        self.display_button(ui, width);
        self.masters_button(ui, width);
        self.groups_button(ui, width);
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let wheels = main_button(ui, "Wheels", self.wheels_open, width, ACCENT);
            self.wheels_button = wheels.rect;
            if wheels.clicked() {
                self.wheels_open = !self.wheels_open;
            }
            let command = main_button(ui, "Command", self.programmer_open, width, ACCENT);
            if command.clicked() {
                self.programmer_open = !self.programmer_open;
                if self.programmer_open {
                    self.controls_open = None;
                    self.effects_open = false;
                    self.pages_open = false;
                }
            }
            self.command_button = command.rect;
            let running = self.show.effects.iter().filter(|e| e.running()).count();
            let effects = main_button(ui, "FX", self.effects_open, width, crate::theme::PINK);
            effects.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Effects"));
            self.effects_button = effects.rect;
            if running > 0 {
                let dot = egui::Rect::from_center_size(effects.rect.right_top() + vec2(-12.0, 12.0), vec2(18.0, 18.0));
                ui.painter().rect(dot, crate::theme::round(9.0), GREEN, Stroke::new(1.5, BG()), StrokeKind::Outside);
                ui.painter().text(dot.center(), Align2::CENTER_CENTER, running.to_string(), FontId::monospace(10.0), INK);
            }
            if effects.clicked() {
                self.open_effects(!self.effects_open);
            }
            let pages = small_toggle(ui, "Pages", self.pages_open, width, ACCENT);
            self.pages_button = pages.rect;
            if pages.clicked() {
                self.pages_open = !self.pages_open;
                if self.pages_open {
                    self.controls_open = None;
                    self.programmer_open = false;
                    self.open_effects(false);
                }
            }
        });
    }

    fn screen(&mut self, ui: &mut Ui) {
        let grid = self.grid();
        let available = ui.available_rect_before_wrap();
        ui.allocate_rect(available, Sense::hover());
        let area = self.device_area(ui, available);
        let background = ui.interact(area, Id::unique(("screen-background", self.display)), Sense::click_and_drag());
        self.grid_rect = area;
        let cell = vec2(area.width() / grid.columns as f32, area.height() / grid.rows as f32);
        let cell_rect = |x: u8, y: u8, w: u8, h: u8| {
            Rect::from_min_size(area.min + vec2(x as f32 * cell.x, y as f32 * cell.y), vec2(w as f32 * cell.x, h as f32 * cell.y))
        };
        let cell_at = |pos: Pos2| -> (i16, i16) { (((pos.x - area.left()) / cell.x).floor() as i16, ((pos.y - area.top()) / cell.y).floor() as i16) };

        let painter = ui.painter_at(area);
        painter.rect_filled(area, crate::theme::round(0.0), BG());
        for y in 0..grid.rows {
            for x in 0..grid.columns {
                painter.rect_stroke(cell_rect(x, y, 1, 1).shrink(2.0), crate::theme::round(3.0), Stroke::new(1.0, Color32::from_gray(26)), StrokeKind::Inside);
            }
        }

        let mut actions = Vec::new();
        let now = ui.input(|i| i.time);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let hovered_pointer = ui.input(|i| i.pointer.hover_pos());

        if background.clicked()
            && !self.modal_open()
            && let Some(pos) = pointer
        {
            let (x, y) = cell_at(pos);
            let screen = &self.screens[self.current];
            if (0..grid.columns as i16).contains(&x) && (0..grid.rows as i16).contains(&y) && screen.panel_at(x as u8, y as u8).is_none() {
                actions.push(Action::Open(x as u8, y as u8));
            }
        }

        let panels = self.screens[self.current].panels.clone();
        for (index, panel) in panels.iter().enumerate() {
            let a = panel.area;
            let rect = cell_rect(a.x, a.y, a.w, a.h).shrink(2.0);
            let id = Id::unique(("panel", self.current, index));
            let handle = match panel.view.pool() {
                Some(kind) => {
                    let body = self.pool(ui, id, rect, cell, panel, kind, &mut actions);
                    if body.drag_started()
                        && !self.range_function()
                        && self.menu.is_none()
                        && self.slot_hold.is_none()
                        && let Some(pos) = pointer
                    {
                        self.pool_drag = Some((index, panel.scroll, pos.y));
                    }
                    if let Some((dragged, start, from)) = self.pool_drag
                        && dragged == index
                    {
                        if body.dragged()
                            && let Some(pos) = pointer
                        {
                            let rows = ((from - pos.y) / cell.y).round() as i32;
                            let max = max_scroll(a.w, a.h) as i32;
                            actions.push(Action::SetScroll(index, (start as i32 + rows).clamp(0, max) as u16));
                        }
                        if !body.dragged() && !body.drag_started() {
                            self.pool_drag = None;
                        }
                    }
                    cell_rect(a.x, a.y, 1, 1).shrink(2.0)
                }
                None => {
                    let edit = self.window(ui, id, rect, index, panel);
                    Rect::from_min_size(rect.min + vec2(SQUARE_ZONE, 0.0), vec2(rect.width() - SQUARE_ZONE - edit, HEADER))
                }
            };

            let grab = ui.interact(handle, id.with("grab"), Sense::click_and_drag());
            grab.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} handle", panel.view.name())));
            let pool = panel.view.pool();
            // Right click (or a long press) on a pool's name opens its options.
            if let Some(kind) = pool
                && (self.long_press(ui, &grab, Target::Panel(index)) || grab.secondary_clicked())
            {
                self.colour_picker = Some((kind, index));
                self.drag = None;
            }
            if grab.clicked()
                && let Some(kind) = pool
            {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if a.w == 1 && a.h == 1 {
                    // A pool one square big opens its grid over the other windows, and closes the same way.
                    self.pool_popup = if self.pool_popup == Some((self.current, index)) { None } else { Some((self.current, index)) };
                } else {
                    self.colour_picker = Some((kind, index));
                }
            }
            if grab.drag_started()
                && self.menu.is_none()
                && !self.screen_locked(self.current)
                && let Some(pos) = pointer
            {
                let (cx, cy) = cell_at(pos);
                self.drag = Some(Drag::Move { panel: index, grab: (cx - a.x as i16, cy - a.y as i16) });
            }
            if grab.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }

            let corner = Rect::from_min_size(rect.right_bottom() - vec2(26.0, 26.0), vec2(26.0, 26.0));
            let resize = ui.interact(corner, id.with("resize"), Sense::drag());
            let corner_colour = if resize.hovered() || resize.dragged() { ACCENT } else { DIM() };
            for step in [5.0, 10.0, 15.0] {
                ui.painter().line_segment(
                    [pos2(corner.right() - step, corner.bottom() - 3.0), pos2(corner.right() - 3.0, corner.bottom() - step)],
                    Stroke::new(2.0, corner_colour),
                );
            }
            if resize.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            }
            if resize.drag_started() && !self.screen_locked(self.current) {
                self.drag = Some(Drag::Resize { panel: index });
            }

            if let Some(pos) = hovered_pointer
                && rect.contains(pos)
                && panel.view.pool().is_some()
                && !(a.w == 1 && a.h == 1)
                && !self.pool_popup_rect.is_some_and(|r| r.contains(pos))
            {
                let delta: f32 = ui.input(|i| {
                    i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum()
                });
                if delta.abs() > 0.5 {
                    actions.push(Action::Scroll(index, if delta > 0.0 { -1 } else { 1 }));
                }
            }
        }

        if let Some(drag) = self.drag {
            if ui.input(|i| i.pointer.any_down())
                && let Some(pos) = pointer
            {
                let (cx, cy) = cell_at(pos);
                let screen = &mut self.screens[self.current];
                match drag {
                    Drag::Move { panel, grab } => {
                        let (x, y) = (cx - grab.0, cy - grab.1);
                        if x >= 0 && y >= 0 {
                            screen.try_move(panel, x as u8, y as u8, grid);
                        }
                    }
                    Drag::Resize { panel } => {
                        let a = screen.panels[panel].area;
                        let (w, h) = (cx - a.x as i16 + 1, cy - a.y as i16 + 1);
                        if w > 0 && h > 0 {
                            screen.try_resize(panel, w.min(grid.columns as i16) as u8, h.min(grid.rows as i16) as u8, grid);
                        }
                    }
                }
            } else {
                self.drag = None;
            }
        }

        let open = self.pool_popup.filter(|(screen, index)| {
            *screen == self.current && panels.get(*index).is_some_and(|p| p.view.pool().is_some() && p.area.w == 1 && p.area.h == 1)
        });
        self.pool_popup = open;
        self.pool_popup_rect = None;
        if let Some((_, index)) = open {
            self.pool_popup_area(ui, area, cell, index, &panels[index], &mut actions);
        }

        self.group_layer(ui, area, cell, grid, &background);
        self.pool_held = ui.input(|i| if i.key_down(egui::Key::Plus) { 1 } else if i.key_down(egui::Key::Minus) { -1 } else { 0 });
        for action in actions {
            match action {
                Action::Open(_, _) if self.screen_locked(self.current) => {
                    self.message = Err(format!("Screen {}.{} is locked", self.page, self.current + 1));
                }
                Action::Open(x, y) => self.picker = Some(Picker { cell: (x, y), category: 0 }),
                Action::PoolTap(kind, number, mode) => self.pool_call(kind, number, mode, now),
                Action::PoolFlash(kind, number, on) => self.pool_flash(kind, number, on, now),
                Action::PoolRange(kind, first, last) => self.pool_range(kind, first, last),
                Action::SlotHold(kind, number) => self.slot_hold(kind, number),
                Action::SlotDouble(kind, number) => self.slot_double(kind, number),
                Action::SlotMenu(kind, number, anchor) => self.slot_menu(kind, number, anchor),
                Action::Scroll(index, rows) => {
                    let panel = &mut self.screens[self.current].panels[index];
                    let max = max_scroll(panel.area.w, panel.area.h);
                    panel.scroll = (panel.scroll as i16 + rows).clamp(0, max as i16) as u16;
                }
                Action::SetScroll(index, scroll) => self.screens[self.current].panels[index].scroll = scroll,
            }
        }
    }

    /// Draws a window and returns how wide the buttons on the right of its title bar are.
    fn window(&mut self, ui: &mut Ui, id: Id, rect: Rect, index: usize, panel: &screens::Panel) -> f32 {
        let view = panel.view;
        let painter = ui.painter();
        painter.rect(rect, crate::theme::round(6.0), PANEL(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER));
        painter.rect_filled(header, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, PANEL2());
        painter.text(header.left_center() + vec2(SQUARE_ZONE, 0.0), Align2::LEFT_CENTER, view.name().to_uppercase(), FontId::monospace(11.0), DIM());
        let square = Rect::from_center_size(header.left_center() + vec2(15.0, 0.0), vec2(18.0, 18.0));
        let options = ui.interact(square.expand(5.0), id.with("options"), Sense::click());
        options.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} options", view.name())));
        ui.painter().rect_filled(square, crate::theme::round(3.0), if options.hovered() || options.is_pointer_button_down_on() { ACCENT } else { ACCENT.gamma_multiply(0.85) });
        if self.long_press(ui, &options, Target::Panel(index)) || options.secondary_clicked() {
            self.window_options(index, view, square);
        }
        if options.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else if self.lock_function().is_some() {
                let key = match view {
                    _ if view.pool().is_some() => locks::pool_key(view.pool().unwrap()),
                    View::Stage | View::Stage3d => "views".into(),
                    View::Fixtures | View::DmxSheet | View::CueSheet | View::SequenceSheet | View::EffectSheet | View::PresetSheet => "sheets".into(),
                    _ => format!("screen/{}.{}", self.page, self.current + 1),
                };
                self.lock_tap(vec![key]);
            } else {
                self.window_options(index, view, square);
            }
        }
        let window_locked = match view {
            _ if view.pool().is_some() => self.pool_locked(view.pool().unwrap()),
            View::Stage | View::Stage3d => self.pool_locked(PoolKind::Views),
            View::Fixtures | View::DmxSheet | View::CueSheet | View::SequenceSheet | View::EffectSheet | View::PresetSheet => self.sheets_locked(),
            _ => false,
        };
        if window_locked && !self.global_locked() {
            let at = header.left_center() + vec2(SQUARE_ZONE + 8.0 + view.name().len() as f32 * 7.0, 0.0);
            locks::lock_icon(ui.painter(), at, 13.0, locks::LOCK);
        }
        let mut buttons = header_button(view).map_or(0.0, |(width, _)| width + 6.0);
        if view == View::Stage {
            buttons = self.stage_header(ui, id, header, index, panel.option) + 6.0;
        }
        let painter = ui.painter();
        let info = match view {
            View::Fixtures | View::Programmer => format!("{} selected", self.show.selection.len()),
            _ => String::new(),
        };
        let button_width = header_button(view).map_or(0.0, |(width, _)| width + 6.0);
        painter.text(header.right_center() - vec2(12.0 + button_width, 0.0), Align2::RIGHT_CENTER, info, FontId::monospace(11.0), ACCENT);
        if let Some((width, _)) = header_button(view)
            && matches!(view, View::PlaybackFaders | View::PlaybackButtons)
        {
            let button = Rect::from_min_max(pos2(header.right() - 6.0 - width, header.top() + 3.0), header.right_bottom() - vec2(6.0, 3.0));
            self.playback_selector(ui, id, button, index, view, panel.option);
        } else if view == View::Stage {
        } else if let Some((mut width, name)) = header_button(view) {
            if matches!(view, View::Stage | View::Stage3d) {
                width -= LINK_WIDTH + 6.0;
                let selector = Rect::from_min_max(pos2(header.right() - 12.0 - width - LINK_WIDTH, header.top() + 3.0), pos2(header.right() - 12.0 - width, header.bottom() - 3.0));
                self.link_selector(ui, id, selector, index, view, panel.option);
            }
            let button = Rect::from_min_max(pos2(header.right() - 6.0 - width, header.top() + 3.0), header.right_bottom() - vec2(6.0, 3.0));
            let response = ui.interact(button, id.with("header-button"), Sense::click());
            let label = match view {
                View::Stage3d => "Stage edit",
                View::Stage => "2D edit",
                _ => name,
            };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            let on = match view {
                View::Stage3d => self.world_edit,
                View::Stage => self.stage_edit,
                _ => self.sheet_linked(index),
            };
            ui.painter().rect(button, crate::theme::round(4.0), if on { ACCENT } else { PANEL3() }, Stroke::new(1.0, if on { ACCENT } else { LINE() }), StrokeKind::Inside);
            ui.painter().text(button.center(), Align2::CENTER_CENTER, name, FontId::proportional(13.0), if on { INK } else { TEXT() });
            if response.clicked() {
                if !matches!(view, View::Stage3d | View::Stage) {
                    self.toggle_sheet_link(index);
                } else {
                    self.header_edit(view, on);
                }
            }
        }
        let content = Rect::from_min_max(pos2(rect.left() + 8.0, header.bottom() + 6.0), rect.max - vec2(8.0, 26.0));
        ui.scope_builder(UiBuilder::new().id_salt(id).max_rect(content), |ui| {
            ui.set_clip_rect(content);
            match view {
                View::Clock => self.clock(ui, panel.option),
                View::Controls => self.controls_window(ui),
                View::ColourPicker => self.colour_picker_window(ui),
                View::EffectEditor => self.effect_editor_window(ui),
                View::Stage => self.stage(ui, panel.option),
                View::Stage3d => self.stage3d(ui, panel.option),
                View::PlaybackFaders | View::PlaybackButtons => self.playback_window(ui, index, view, panel.option, panel.columns),
                View::Programmer => self.scaled_window(ui, "command-window", vec2(programmer::DRAWER_WIDTH, 590.0), |this, ui| this.programmer_keys(ui)),
                View::Wheels => self.scaled_window(ui, "wheels-window", vec2(wheels::WHEELS_WIDTH, 330.0), |this, ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    this.wheels_body(ui);
                }),
                _ => self.sheet(ui, index, view, panel.option),
            }
        });
        buttons
    }

    /// The Edit button of a 2D view or Stage view window.
    fn header_edit(&mut self, view: View, on: bool) {
        if !on && self.refuse(self.view_locked(self.current_view), "The layout") {
        } else if view == View::Stage && !on && self.current_view().is_none() {
            self.message = Err("Store a 2D view first: select fixtures, Store and tap the Views pool".into());
        } else {
            if view == View::Stage3d {
                self.world_edit = !on;
            } else {
                self.stage_edit = !on;
                self.stage_tool = stage::StageTool::Pan;
            }
            if !on {
                // One editor at a time drives the wheels.
                if view == View::Stage3d { self.stage_edit = false } else { self.world_edit = false }
                self.flat_amount = stage::FLAT_START;
                self.flat_align = None;
                self.wheels_open = true;
                self.checkpoint();
            }
        }
    }

    /// "Linked" follows the active View or Stage View; a number pins the window to that one.
    fn link_selector(&mut self, ui: &mut Ui, id: Id, rect: Rect, index: usize, view: View, link: u16) {
        let names: Vec<(u16, String)> = if view == View::Stage {
            self.show.views.iter().map(|(n, v)| (*n, v.name.clone())).collect()
        } else {
            self.show.stages.iter().map(|(n, s)| (*n, s.name.clone())).collect()
        };
        let pinned = names.iter().find(|(n, _)| *n == link && link > 0);
        let text = pinned.map_or("Linked".to_string(), |(_, name)| name.clone());
        let response = ui.interact(rect, id.with("link-selector"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Link {text}")));
        let fill = if pinned.is_some() { ACCENT } else { PANEL3() };
        ui.painter().rect(rect, crate::theme::round(4.0), fill, Stroke::new(1.0, if pinned.is_some() { ACCENT } else { LINE() }), StrokeKind::Inside);
        let ink = if pinned.is_some() { INK } else { TEXT() };
        let galley = ui.painter().layout(text.clone(), FontId::proportional(13.0), ink, rect.width() - 22.0);
        let at = rect.center() - galley.size() / 2.0 - egui::vec2(6.0, 0.0);
        caret(ui.painter(), egui::pos2(at.x + galley.size().x + 8.0, rect.center().y), ink);
        ui.painter().with_clip_rect(rect).galley(at, galley, TEXT());
        let choices: Vec<String> = std::iter::once("Linked".to_string()).chain(names.iter().map(|(number, name)| format!("{number}  {name}"))).collect();
        let current = if pinned.is_none() { Some(0) } else { names.iter().position(|(n, _)| *n == link).map(|i| i + 1) };
        let chosen = hold_menu(ui, &response, &choices, current, 180.0).map(|i| if i == 0 { 0 } else { names[i - 1].0 });
        if let Some(number) = chosen
            && let Some(panel) = self.screens[self.current].panels.get_mut(index)
        {
            panel.option = number;
        }
    }

    fn picker(&mut self, ctx: &egui::Context) {
        let Some(picker) = &mut self.picker else { return };
        let categories = screens::categories();
        let mut chosen = None;
        let mut cancel = false;
        let mut clear = false;
        let modal = egui::Modal::new(Id::unique("picker")).show(ctx, |ui| {
            ui.set_width(930.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (index, category) in categories.iter().enumerate() {
                    let selected = index == picker.category;
                    let (rect, response) = ui.allocate_exact_size(vec2(124.0, 44.0), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Category {}", category.name)));
                    let fill = if selected { PANEL3() } else { PANEL() };
                    ui.painter().rect(rect, CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, fill, Stroke::new(1.0, if selected { ACCENT } else { LINE() }), StrokeKind::Inside);
                    if selected {
                        ui.painter().rect_filled(Rect::from_min_size(rect.left_top() + vec2(1.0, 1.0), vec2(rect.width() - 2.0, 3.0)), crate::theme::round(2.0), ACCENT);
                    }
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, category.name, FontId::proportional(15.0), if selected { ACCENT } else { TEXT() });
                    if response.clicked() {
                        picker.category = index;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    cancel = close_x(ui);
                    if ui.add(egui::Button::new(RichText::new("Clear Screen").size(14.0).color(TEXT())).fill(crate::theme::RED).min_size(vec2(120.0, 44.0))).clicked() {
                        clear = true;
                    }
                });
            });
            let frame = egui::Frame::new().fill(PANEL3()).stroke(Stroke::new(1.0, LINE())).inner_margin(egui::Margin::same(10));
            frame.show(ui, |ui| {
                ui.set_min_size(vec2(906.0, 280.0));
                if categories[picker.category].views.is_empty() {
                    ui.label(RichText::new("Nothing here yet").color(DIM()));
                }
                egui::Grid::new("views").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                    for (i, &view) in categories[picker.category].views.iter().enumerate() {
                        let button = egui::Button::new(RichText::new(view.name()).color(TEXT()).strong()).fill(PANEL2()).stroke(Stroke::new(1.0, ACCENT.gamma_multiply(0.7))).min_size(vec2(112.0, 56.0));
                        if ui.add(button).clicked() {
                            chosen = Some(view);
                        }
                        if i % 5 == 4 {
                            ui.end_row();
                        }
                    }
                });
            });
        });
        if clear {
            self.picker = None;
            let screen = (self.page as u32, Some(self.current as u32 + 1));
            self.message = self.clear_screens(Some(screen), None, false);
            return;
        }
        if let Some(view) = chosen {
            let (x, y) = picker.cell;
            let grid = self.grid();
            let placed = self.screens[self.current].place(view, x, y, grid);
            if placed
                && let Some((option, columns)) = self.show.window_defaults.get(view.name()).copied()
                && let Some(panel) = self.screens[self.current].panels.last_mut()
            {
                panel.option = option;
                panel.columns = columns;
            }
            self.message = if placed {
                Ok(format!("{} opened on Screen {}", view.name(), self.current + 1))
            } else {
                Err(format!("Not enough free space here for {}", view.name()))
            };
            self.picker = None;
        } else if cancel || modal.should_close() {
            self.picker = None;
        }
    }

    fn command_line(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < 600.0;
        ui.horizontal_centered(|ui| {
            if self.display == 0 {
                self.console_button(ui);
            }
            ui.label(RichText::new("[Console]>").monospace().color(DIM()));
            let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                let mut job = egui::text::LayoutJob::default();
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                for piece in text.as_str().split_inclusive(' ') {
                    let word = piece.trim_end();
                    let colour = if crate::command::is_keyword(word) { ACCENT } else { TEXT() };
                    job.append(piece, 0.0, egui::TextFormat { font_id: font.clone(), color: colour, ..Default::default() });
                }
                job.keep_trailing_whitespace = true;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let edit = egui::TextEdit::singleline(&mut self.line)
                .layouter(&mut layouter)
                .font(egui::TextStyle::Monospace)
                .frame(egui::Frame::NONE)
                .desired_width(ui.available_width() * if narrow { 0.62 } else { 0.45 })
                .hint_text("Fixture 1 Thru 8 At 80")
                .align(Align2::LEFT_CENTER);
            let response = ui.add(edit);
            if self.focus_line && self.display == 0 && !self.modal_open() && !self.setup_open && !cfg!(target_arch = "wasm32") {
                response.request_focus();
                self.focus_line = false;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.run();
                self.focus_line = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if narrow {
                    ui.label(RichText::new(format!("{} sel", self.show.selection.len())).monospace().color(DIM()));
                    return;
                }
                let total = self.show.fixtures.len();
                let universes = self.universes_out();
                ui.label(RichText::new(format!("{total} fixtures · {} selected · {universes} universes out", self.show.selection.len())).monospace().color(DIM()));
                ui.add_space(16.0);
                if self.saving_bar(ui) {
                    return;
                }
                let (text, colour) = match &self.message {
                    Ok(text) => (text.as_str(), TEXT()),
                    Err(text) => (text.as_str(), ERROR),
                };
                ui.add(egui::Label::new(RichText::new(text).monospace().color(colour)).truncate());
            });
        });
    }
}


impl Console {
    /// One window of the console: the main one (with the side bar and its drawers) or an extra display.
    fn console_frame(&mut self, ui: &mut Ui, main: bool) {
        let salt = self.display;
        let gap = egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(6));
        egui::Panel::top(Id::unique(("bar", salt))).exact_size(SCREEN_BUTTON + 34.0).frame(gap.inner_margin(egui::Margin::symmetric(12, 7))).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom(Id::unique(("command", salt)))
            .exact_size(42.0)
            .frame(egui::Frame::new().fill(PANEL2()).stroke(Stroke::new(1.0, LINE())).inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.command_line(ui));
        if main {
            let narrow = ui.available_width() < 600.0;
            egui::Panel::right("sidebar").exact_size(if narrow { 84.0 } else { 110.0 }).frame(gap).show(ui, |ui| self.sidebar(ui));
        }
        egui::CentralPanel::default().frame(gap).show(ui, |ui| match (main && self.setup_open, self.main) {
            (true, _) => self.setup(ui),
            (false, Main::Grid) => self.screen(ui),
            (false, Main::Bank(screen)) => self.bank_view(ui, screen),
        });
        let ctx = ui.ctx().clone();
        if main {
            self.wheels_drawer(&ctx);
            self.command_drawer(&ctx);
            self.edit_bar(&ctx);
            self.console(&ctx);
            self.attributes_list(&ctx);
            self.controls_drawer(&ctx);
            self.effects_drawer(&ctx);
            self.attribute_dialog(&ctx);
            self.pages_drawer(&ctx);
            self.save_menu(&ctx);
            self.display_list(&ctx);
            self.masters_panel(&ctx);
            self.groups_panel(&ctx);
            self.display_delete_dialog(&ctx);
        }
        if self.focus_display == self.display {
            self.dialogs(&ctx);
        }
        if self.screens[self.current].panels.iter().any(|p| p.view == View::Clock) {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        self.global_lock_overlay(&ctx);
    }

    /// Menus and dialogs: they open in the window that was used last.
    fn dialogs(&mut self, ctx: &egui::Context) {
        self.menu(ctx);
        self.copy_plan_dialog(ctx);
        self.bank_editor(ctx);
        self.exec_editor_dialog(ctx);
        self.effect_switch_dialog(ctx);
        self.style_dialog(ctx);
        self.pool_colour_dialog(ctx);
        self.window_options_dialog(ctx);
        self.screen_options_dialog(ctx);
        self.action_editor_dialog(ctx);
        self.store_choice_dialog(ctx);
        self.effect_overwrite_dialog(ctx);
        self.picker(ctx);
        self.add_fixtures_dialog(ctx);
        self.library_dialog(ctx);
        self.adapter_dialog(ctx);
        self.usb_dialog(ctx);
        self.entry_dialog(ctx);
        self.confirm_dialogs(ctx);
        self.saving_dialog(ctx);
        self.layout_store_dialog(ctx);
        self.shortcut_keys(ctx);
        self.filter_editor_dialog(ctx);
        self.trick_editor_dialog(ctx);
        self.item_editor_dialog(ctx);
        self.pool_ticks(ctx);
        self.midi_tick(ctx);
        self.pool_store_dialog(ctx);
        self.delete_confirm_dialog(ctx);
        self.icon_picker_dialog(ctx);
        self.shape_window(ctx);
    }
}

fn max_scroll(w: u8, h: u8) -> u16 {
    let visible = w as u32 * h as u32;
    let missing = (POOL_SIZE as u32 + 1).saturating_sub(visible);
    missing.div_ceil(w as u32) as u16
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum HoldMenu {
    #[default]
    Closed,
    /// Open while the button is held: letting go on a choice picks it.
    Held,
    /// A tap left it open: the next tap picks a choice or closes it.
    Open,
}

/// A drop-down that opens while its button is held: let go on a choice to pick it, anywhere else to close.
/// A quick tap leaves it open for a second tap. Returns the picked choice.
fn hold_menu(ui: &Ui, button: &Response, choices: &[String], current: Option<usize>, width: f32) -> Option<usize> {
    let id = button.id.with("hold-menu");
    let mut state: HoldMenu = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let held = button.is_pointer_button_down_on();
    let mut fresh = false;
    if state == HoldMenu::Closed {
        if held {
            state = HoldMenu::Held;
        } else if button.clicked() {
            state = HoldMenu::Open;
            fresh = true;
        }
    }
    if state == HoldMenu::Closed {
        return None;
    }
    let (pointer, released, down) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.primary_released(), i.pointer.primary_down()));
    let mut over = None;
    let mut tapped = None;
    let row = vec2(width.max(button.rect.width()), 36.0);
    let below = button.rect.left_bottom() + vec2(0.0, 2.0);
    let room_below = ui.ctx().content_rect().bottom() - below.y;
    let height = row.y * choices.len() as f32 + 8.0;
    let at = if room_below >= height { below } else { button.rect.left_top() - vec2(0.0, height + 2.0) };
    egui::Area::new(id.with("area")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        egui::Frame::new().fill(PANEL2()).stroke(Stroke::new(1.5, ACCENT)).corner_radius(crate::theme::round(4.0)).inner_margin(4.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (index, text) in choices.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(row, Sense::click());
                let on = current == Some(index);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text.clone()));
                let hovered = pointer.is_some_and(|p| rect.contains(p));
                if hovered {
                    over = Some(index);
                }
                if response.clicked() {
                    tapped = Some(index);
                }
                let fill = if hovered { ACCENT } else if on { ACCENT.gamma_multiply(0.25) } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(rect, crate::theme::round(3.0), fill);
                ui.painter().text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(15.0), if hovered { INK } else if on { ACCENT } else { TEXT() });
            }
        });
    });
    let mut picked = None;
    match state {
        HoldMenu::Held if !down => {
            picked = over;
            let on_button = pointer.is_some_and(|p| button.rect.contains(p));
            state = if picked.is_none() && on_button { HoldMenu::Open } else { HoldMenu::Closed };
        }
        HoldMenu::Open if !fresh => {
            if tapped.is_some() || (released && over.is_some()) {
                picked = tapped.or(over);
                state = HoldMenu::Closed;
            } else if released || ui.input(|i| i.key_pressed(Key::Escape)) {
                state = HoldMenu::Closed;
            }
        }
        _ => {}
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    picked
}

/// A drop-down field: the chosen value on a button that opens its choices while held, and its name beside it.
fn hold_combo(ui: &mut Ui, name: &str, choices: &[String], current: Option<usize>, width: f32) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        let text = current.and_then(|i| choices.get(i)).cloned().unwrap_or_default();
        let response = ui.add(egui::Button::new(RichText::new(format!("{text}      ")).size(15.0).color(TEXT())).fill(PANEL3()).min_size(vec2(width, 36.0)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
        dropdown_arrow(ui.painter(), response.rect, DIM());
        picked = hold_menu(ui, &response, choices, current, width);
        if !name.is_empty() {
            ui.label(RichText::new(name).size(15.0));
        }
    });
    picked
}

fn dropdown_arrow(painter: &egui::Painter, rect: Rect, colour: Color32) {
    let center = rect.right_center() - vec2(14.0, 0.0);
    let points = vec![center + vec2(-5.0, -3.0), center + vec2(5.0, -3.0), center + vec2(0.0, 3.0)];
    painter.add(egui::Shape::convex_polygon(points, colour, Stroke::NONE));
}

impl Console {
    fn scaled_window(&mut self, ui: &mut Ui, key: &str, natural: egui::Vec2, add: impl FnOnce(&mut Self, &mut Ui)) {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let scale = (rect.width() / natural.x).min(rect.height() / natural.y).clamp(0.6, 1.0);
        let ctx = ui.ctx().clone();
        let area = egui::Area::new(Id::unique(("scaled", key))).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(&ctx, |ui| {
            ui.set_clip_rect(Rect::from_min_size(rect.min, rect.size() / scale));
            ui.set_width(natural.x);
            add(self, ui);
        });
        ctx.set_transform_layer(area.response.layer_id, egui::emath::TSTransform::new(rect.min.to_vec2() * (1.0 - scale), scale));
    }

    fn drawer_area(ctx: &egui::Context, id: &str, pivot: Pos2) -> egui::Area {
        let narrow = ctx.content_rect().width() < 900.0;
        egui::Area::new(Id::unique(id)).pivot(Align2::RIGHT_BOTTOM).fixed_pos(pivot).constrain(!narrow)
    }

    fn fit_drawer(ctx: &egui::Context, response: &Response, pivot: Pos2) -> Rect {
        if ctx.content_rect().width() >= 900.0 {
            ctx.set_transform_layer(response.layer_id, egui::emath::TSTransform::IDENTITY);
            return response.rect;
        }
        let rect = response.rect;
        let scale = ((pivot.x - 4.0) / rect.width()).min((pivot.y - 4.0) / rect.height()).clamp(0.3, 1.0);
        let transform = egui::emath::TSTransform::new(pivot.to_vec2() * (1.0 - scale), scale);
        ctx.set_transform_layer(response.layer_id, transform);
        transform * rect
    }

    fn drawer_bottom(&self, anchor: Rect) -> f32 {
        let mut floor = if self.wheels_button.is_positive() { self.wheels_button.bottom() } else { anchor.bottom() };
        if self.editing.is_some() && self.edit_bar_rect.is_positive() {
            floor = floor.min(self.edit_bar_rect.top() - 6.0);
        }
        if self.wheels_open && self.wheels_rect.is_positive() { self.wheels_rect.top() - 6.0 } else { floor }
    }
}

fn unclip(ui: &mut Ui) {
    if ui.ctx().content_rect().width() < 900.0 {
        ui.set_clip_rect(Rect::EVERYTHING);
    }
}

fn close_x(ui: &mut Ui) -> bool {
    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(TEXT())).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
    response.clicked()
}

/// Every options window looks the same: a yellow title bar with the title in black and the
/// window's own buttons (`bar`, laid right to left), then the body with room around it.
/// In the body every button is framed in yellow on a ground darker than the window.
fn options_modal<R>(ctx: &egui::Context, key: &str, title: &str, width: f32, bar: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let radius = ctx.global_style().visuals.window_corner_radius;
    let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::ZERO);
    egui::Modal::new(Id::unique(key)).frame(frame).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::Frame::new().fill(ACCENT).corner_radius(CornerRadius { nw: radius.nw, ne: radius.ne, sw: 0, se: 0 }).inner_margin(egui::Margin::symmetric(18, 8)).show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                ui.label(RichText::new(title).size(18.0).strong().color(Color32::BLACK));
                ui.with_layout(Layout::right_to_left(Align::Center), bar);
            });
        });
        egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 6.0;
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
                state.weak_bg_fill = BG();
                state.bg_fill = BG();
            }
            widgets.inactive.bg_stroke = Stroke::new(1.5, ACCENT);
            widgets.hovered.bg_stroke = Stroke::new(2.0, ACCENT);
            widgets.active.bg_stroke = Stroke::new(2.0, ACCENT);
            steady(ui, key, body)
        })
        .inner
    })
}

/// A choice in an options window: framed in yellow on a darker ground, filled yellow when on.
fn option_button(ui: &mut Ui, on: bool, text: impl Into<String>, size: egui::Vec2) -> Response {
    let text = text.into();
    let response = ui.add(
        egui::Button::new(RichText::new(&text).size(15.0).color(if on { INK } else { TEXT() }))
            .fill(if on { ACCENT } else { BG() })
            .stroke(Stroke::new(1.5, ACCENT))
            .min_size(size),
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &text));
    response
}

fn steady<R>(ui: &mut Ui, key: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::unique(("steady", key));
    let height: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    ui.set_min_height(height);
    let result = add(ui);
    let grown = ui.min_rect().height().max(height);
    ui.data_mut(|d| d.insert_temp(id, grown));
    result
}

fn main_button(ui: &mut Ui, text: &str, open: bool, width: f32, fill: Color32) -> Response {
    let size = if width < 100.0 { 13.0 } else { 15.0 };
    let stroke = if open { Stroke::new(3.0, TEXT()) } else { Stroke::NONE };
    ui.add(egui::Button::new(RichText::new(text).strong().size(size).color(INK)).fill(fill).stroke(stroke).wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(width, 60.0)))
}

fn small_toggle(ui: &mut Ui, text: &str, on: bool, width: f32, accent: Color32) -> Response {
    let (fill, ink) = if on { (accent, BG()) } else { (PANEL2(), TEXT()) };
    let size = if width < 100.0 { 13.0 } else { 14.0 };
    ui.add(egui::Button::new(RichText::new(text).strong().size(size).color(ink)).fill(fill).wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(width, 40.0)))
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn toggle_button(ui: &mut Ui, text: &str, on: bool, width: f32, accent: Color32) -> Response {
    let (fill, ink) = if on { (accent, BG()) } else { (PANEL2(), TEXT()) };
    let size = if width < 100.0 { 13.0 } else { 15.0 };
    ui.add(egui::Button::new(RichText::new(text).strong().size(size).color(ink)).fill(fill).wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(width, 60.0)))
}

impl eframe::App for Console {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let now = ui.input(|i| i.time);
        self.now = now;
        if self.drawn_theme != Some((self.settings.theme, self.settings.night)) {
            self.drawn_theme = Some((self.settings.theme, self.settings.night));
            crate::theme::use_theme(ui.ctx(), self.settings.theme, self.settings.night);
        }
        let size = ui.ctx().content_rect().size();
        if cfg!(target_arch = "wasm32") && self.device == screens::Device::Console && size.x > 0.0 {
            self.device = if size.x.min(size.y) < 600.0 { screens::Device::Phone } else { screens::Device::Tablet };
            self.screens = self.device_screens();
            self.current = 0;
        }
        self.sync_remote(ui.ctx(), now);
        let context = ui.ctx().clone();
        self.log_messages(&context);
        self.display = 0;
        self.fit_screens();
        self.take_focus(ui);
        if self.focus_display == 0 && ui.input(|i| !i.pointer.any_down() && !i.pointer.any_released()) {
            self.long_pressed = false;
        }
        self.show.tick(now);
        self.playback_tick(now);
        self.transmit_tick(now);
        if self.show.running() || self.effects_open || self.exec_running() {
            ui.ctx().request_repaint();
        }
        self.console_frame(ui, true);
        let ctx = ui.ctx().clone();
        if !cfg!(target_arch = "wasm32") {
            self.auto_backup(&ctx, now);
        }
        self.saving_tick(&ctx);
        if self.armed_line && self.function.is_none() {
            self.armed_line = false;
            self.line.clear();
        }
        self.display_viewports(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.sync_page();
        let session = Session {
            page: self.page,
            pages: self.pages.clone(),
            fader_screens: self.fader_screens.clone(),
            backups: self.backups,
            path: self.path.clone(),
            bank_names: self.bank_names.clone(),
            displays: self.displays.clone(),
        };
        eframe::set_value(storage, SESSION_KEY, &session);
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
        eframe::set_value(storage, SHOW_KEY, &self.show);
        eframe::set_value(storage, live::LIVE_KEY, &self.live_state());
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(5)
    }
}

/// Adds empty screens up to `count`; never drops any, so screens past the main nine stay in the pool.
fn grow(screens: &mut Vec<Screen>, count: usize) {
    if screens.len() < count {
        screens.resize_with(count, Screen::default);
    }
}

/// A small downward triangle after the text of a button that opens a list.
pub(super) fn caret(painter: &egui::Painter, center: egui::Pos2, colour: Color32) {
    let (w, h) = (4.0, 3.0);
    painter.add(egui::Shape::convex_polygon(vec![center + egui::vec2(-w, -h / 2.0), center + egui::vec2(w, -h / 2.0), center + egui::vec2(0.0, h)], colour, Stroke::NONE));
}

/// The Linked selector left of Edit on the 2D and stage views.
const LINK_WIDTH: f32 = 96.0;

/// The button some windows carry on the right of their title bar: width and name.
fn header_button(view: View) -> Option<(f32, &'static str)> {
    match view {
        View::Stage3d | View::Stage => Some((58.0 + LINK_WIDTH + 6.0, "Edit")),
        View::Fixtures | View::DmxSheet => Some((112.0, "Link Encoders")),
        View::PlaybackFaders | View::PlaybackButtons => Some((140.0, "Screen")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::max_scroll;

    #[test]
    fn last_preset_is_reachable() {
        for (w, h) in [(2, 1), (8, 2), (16, 8), (3, 3)] {
            let first = max_scroll(w, h) as u32 * w as u32;
            assert!(first + (w as u32 * h as u32) > 999, "{w}x{h}");
        }
        assert_eq!(max_scroll(16, 8), 55);
    }
}

#[cfg(test)]
mod screen_tests {
    use std::collections::HashMap;

    use egui::{Pos2, pos2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::{Console, Function, SCREEN_COUNT, Target};
    use crate::output::{Protocol, UsbDevice};
    use crate::screens::{Area, FaderScreen, Grid, PoolKind, View};
    use crate::effects::{Channel, Form, Phasing, Range, Scope};
    use crate::playback::Assignment;
    use crate::show::{Attribute, DRAFT, Kind, Patch};

    #[derive(Default)]
    struct Memory(HashMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    impl Console {
        fn executor_mut_for_test(&mut self, page: u16, index: u32) {
            let id = self.show.new_sequence(None);
            self.executor_mut(page, index).assignment = crate::playback::Assignment::Sequence(id);
        }
    }

    fn harness() -> Harness<'static, Console> {
        let mut harness = Harness::builder().with_size([1600.0, 900.0]).with_pixels_per_point(1.0).build_eframe(|cc| {
            crate::theme::apply(&cc.egui_ctx);
            Console::new(None)
        });
        harness.run();
        harness
    }

    fn cell(harness: &Harness<'_, Console>, x: u8, y: u8) -> Pos2 {
        let grid = harness.state().grid_rect;
        let size = harness.state().grid();
        let (w, h) = (grid.width() / size.columns as f32, grid.height() / size.rows as f32);
        pos2(grid.left() + (x as f32 + 0.5) * w, grid.top() + (y as f32 + 0.5) * h)
    }

    fn settle(harness: &mut Harness<'_, Console>) {
        harness.step();
        if harness.state().effects_open || harness.state().show.running() || harness.state().exec_running() {
            harness.run_steps(3);
        } else {
            harness.run();
        }
    }

    fn click(harness: &mut Harness<'_, Console>, pos: Pos2) {
        harness.hover_at(pos);
        settle(harness);
        harness.drag_at(pos);
        harness.step();
        harness.drop_at(pos);
        settle(harness);
    }

    fn open(harness: &mut Harness<'_, Console>, at: (u8, u8), category: &str, view: &str) {
        let pos = cell(harness, at.0, at.1);
        click(harness, pos);
        assert!(harness.state().picker.is_some(), "picker should open at {at:?}");
        tap(harness, &format!("Category {category}"));
        tap(harness, view);
        assert!(harness.state().picker.is_none());
    }

    fn topmost(harness: &mut Harness<'_, Console>, label: &str) {
        harness.get_all_by_label(label).min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        harness.run();
    }

    fn hold(harness: &mut Harness<'_, Console>, label: &str) {
        let pos = harness.get_by_label(label).rect().center();
        harness.hover_at(pos);
        settle(harness);
        harness.drag_at(pos);
        for _ in 0..8 {
            harness.step();
        }
        harness.drop_at(pos);
        settle(harness);
    }

    fn save(harness: &mut Harness<'_, Console>, name: &str) {
        if let Ok(dir) = std::env::var("LJ_SHOTS") {
            harness.render().expect("render").save(format!("{dir}/{name}.png")).expect("save");
        }
    }

    fn layout(harness: &mut Harness<'_, Console>) {
        open(harness, (0, 0), "Presets", "Dimmer");
        open(harness, (0, 2), "Presets", "Colour");
        open(harness, (8, 0), "Sheets", "Fixture sheet");
        open(harness, (0, 4), "Others", "2D view");
        open(harness, (8, 4), "Pools", "Effects");
        open(harness, (8, 6), "Presets", "Position");
    }

    #[test]
    fn screens_open_pools_and_windows() {
        let mut harness = harness();
        save(&mut harness, "01-empty");

        let pos = cell(&harness, 3, 3);
        click(&mut harness, pos);
        save(&mut harness, "02-picker");
        harness.get_by_label("Close").click();
        harness.run();
        assert!(harness.state().picker.is_none());

        layout(&mut harness);
        let areas: Vec<(View, Area)> = harness.state().screens[0].panels.iter().map(|p| (p.view, p.area)).collect();
        assert_eq!(
            areas,
            vec![
                (View::Pool(Attribute::Dimmer), Area { x: 0, y: 0, w: 8, h: 2 }),
                (View::Pool(Attribute::Colour), Area { x: 0, y: 2, w: 8, h: 2 }),
                (View::Fixtures, Area { x: 8, y: 0, w: 8, h: 4 }),
                (View::Stage, Area { x: 0, y: 4, w: 8, h: 4 }),
                (View::EffectPool, Area { x: 8, y: 4, w: 8, h: 2 }),
                (View::Pool(Attribute::Position), Area { x: 8, y: 6, w: 8, h: 2 }),
            ]
        );

        harness.state_mut().show.select(&[]);
        let pos = cell(&harness, 2, 2);
        click(&mut harness, pos);
        assert_eq!(harness.state().show.selection.len(), harness.state().show.fixtures.len(), "with nothing selected the first tap selects the preset's fixtures");
        assert_eq!(harness.state().show.fixtures[4].colour.name, "Amber");
        harness.run_steps(3);
        click(&mut harness, pos);
        assert!(harness.state().show.fixtures.iter().filter(|f| Channel::Red.applies(f.kind)).all(|f| f.colour.name == "Red"), "the second tap applies it");

        let pos = cell(&harness, 7, 3);
        click(&mut harness, pos);
        assert!(!harness.state().show.pool(Attribute::Colour).presets.contains_key(&15), "tapping an empty place does nothing");
        harness.state_mut().function = Some(Function::Store);
        harness.run_steps(3);
        click(&mut harness, pos);
        assert!(harness.state().show.pool(Attribute::Colour).presets.contains_key(&15));
        assert!(harness.state().entry.is_none(), "storing does not ask for a name");
        assert_eq!(harness.state().show.pool(Attribute::Colour).presets[&15].name, "Colour 15");

        let pos = cell(&harness, 1, 0);
        click(&mut harness, pos);
        assert!(harness.state().show.fixtures[..4].iter().all(|f| f.dimmer == 0.0));
        save(&mut harness, "03-layout");

        let wheel = |delta: f32| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, delta),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        let from = cell(&harness, 5, 1);
        let to = cell(&harness, 5, 0);
        harness.hover_at(from);
        harness.run();
        harness.drag_at(from);
        harness.step();
        for i in 1..=6 {
            harness.hover_at(from + (to - from) * (i as f32 / 6.0));
            harness.step();
        }
        harness.drop_at(to);
        harness.run();
        assert_eq!(harness.state().screens[0].panels[0].scroll, 1, "dragging a pool up scrolls it");
        harness.state_mut().screens[0].panels[0].scroll = 0;

        let pos = cell(&harness, 5, 1);
        harness.hover_at(pos);
        harness.run();
        for _ in 0..3 {
            harness.event(wheel(-1.0));
            harness.run();
        }
        assert_eq!(harness.state().screens[0].panels[0].scroll, 3);
        for _ in 0..200 {
            harness.event(wheel(-1.0));
            harness.step();
        }
        harness.run();
        assert_eq!(harness.state().screens[0].panels[0].scroll, 123);
        harness.event(wheel(1.0));
        harness.run();
        assert_eq!(harness.state().screens[0].panels[0].scroll, 122);

        harness.get_by_label("Screen 2").click();
        harness.run();
        assert_eq!(harness.state().current, 1);
        assert!(harness.state().screens[1].panels.is_empty());
    }

    #[test]
    fn sheets_link_the_encoders() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Sheets", "Fixture sheet");
        harness.state_mut().screens[0].panels[0].area = Area { x: 0, y: 0, w: 16, h: 8 };
        harness.run();
        save(&mut harness, "sheet-fixtures");
        tap(&mut harness, "Link Encoders");
        assert_eq!(harness.state().wheel_pages().0, "SHEET");
        let dimmer = harness.state().fixture_columns(0).iter().position(|c| *c == super::sheets::FixtureColumn::Channel(Channel::Dimmer)).unwrap();
        let wheel = super::wheels::WheelTarget::Sheet;
        harness.state_mut().turn_wheel(wheel(0), 5.0);
        assert!(harness.state().message.is_err(), "the ID column is read only");
        harness.state_mut().turn_wheel(wheel(1), dimmer as f32);
        harness.state_mut().turn_wheel(wheel(2), 1.0);
        let before = harness.state().show.fixture(2).unwrap().dimmer;
        harness.state_mut().turn_wheel(wheel(0), 10.0);
        let level = harness.state().show.fixture(2).unwrap().dimmer;
        assert!((level - (before + 0.1).min(1.0)).abs() < 1e-4, "encoder 1 changes the cell: {before} -> {level}");
        harness.state_mut().turn_wheel(wheel(3), 1.0);
        assert!(!harness.state().sheet_hold, "encoder 4 switches to Release");
        harness.state_mut().turn_wheel(wheel(0), 10.0);
        harness.state_mut().turn_wheel(wheel(2), 1.0);
        assert!((harness.state().show.fixture(2).unwrap().dimmer - level).abs() < 1e-4, "release puts the value back when the cell changes");
        harness.state_mut().turn_wheel(wheel(2), 60.0);
        harness.run();
        save(&mut harness, "sheet-linked-bottom");
        assert_eq!(harness.state().sheet_cursor.0, harness.state().show.fixtures.len() - 1);
        tap(&mut harness, "Fixture sheet options");
        tap(&mut harness, "DMX value");
        tap(&mut harness, "Close");
        assert!(harness.state().screens[0].panels[0].option & super::sheets::SHEET_DMX != 0);

        harness.state_mut().screens[0].panels.clear();
        open(&mut harness, (0, 0), "Sheets", "DMX sheet");
        tap(&mut harness, "Link Encoders");
        assert_eq!(harness.state().wheel_pages().0, "SHEET", "a new sheet window starts its own link");
        harness.state_mut().show.set_fixture_channel(1, Channel::Dimmer, 0.0);
        let address = harness.state().show.fixture(1).unwrap().patch.unwrap().address as usize;
        harness.state_mut().sheet_move_to(((address - 1) / 20, (address - 1) % 20 + 1));
        harness.state_mut().turn_wheel(wheel(0), 100.0);
        let (_, values) = harness.state().dmx_values(0).remove(0);
        assert_eq!(values[address - 1], 100, "encoder 1 writes the DMX value of the patched channel");
        harness.run();
        save(&mut harness, "sheet-dmx-linked");
    }

    #[test]
    fn fixture_sheet_drag_selects_a_range() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Sheets", "Fixture sheet");
        let from = harness.get_by_label("Spot 2").rect().center();
        let to = harness.get_by_label("Spot 6").rect().center();
        harness.hover_at(from);
        harness.run();
        harness.drag_at(from);
        harness.run();
        for i in 1..=6 {
            harness.hover_at(from + (to - from) * (i as f32 / 6.0));
            harness.run();
        }
        harness.drop_at(to);
        harness.run();
        assert_eq!(harness.state().show.selection, vec![2, 3, 4, 5, 6]);
        save(&mut harness, "05-sheet-drag");

        let single = harness.get_by_label("Spot 1").rect().center();
        click(&mut harness, single);
        assert_eq!(harness.state().show.selection, vec![1], "a new tap replaces the selection");
    }

    #[test]
    fn screen_menu_copy_paste_move_clear() {
        let mut harness = harness();
        layout(&mut harness);
        assert_eq!(SCREEN_COUNT, 9);
        assert!(harness.query_by_label("Screen 9").is_some());

        hold(&mut harness, "Screen 1");
        assert_eq!(harness.state().menu.as_ref().map(|m| m.target), Some(Target::Screen(0)));
        assert_eq!(harness.state().current, 0);
        save(&mut harness, "06-screen-menu");
        topmost(&mut harness, "Copy");
        assert!(harness.state().menu.is_none());

        hold(&mut harness, "Screen 3");
        harness.get_by_label("Paste").click();
        harness.run();
        assert_eq!(harness.state().screens[2], harness.state().screens[0]);

        hold(&mut harness, "Screen 3");
        topmost(&mut harness, "Move");
        harness.get_by_label("Screen 5").click();
        harness.run();
        assert!(harness.state().screens[2].panels.is_empty());
        assert_eq!(harness.state().screens[4], harness.state().screens[0]);
        assert_eq!(harness.state().current, 4);

        hold(&mut harness, "Screen 5");
        topmost(&mut harness, "Clear");
        assert!(harness.state().screens[4].panels.is_empty());
        assert_eq!(harness.state().screens[0].panels.len(), 6);
        save(&mut harness, "07-after-clear");
    }

    #[test]
    fn command_drawer_is_docked_to_the_sidebar() {
        let mut harness = harness();
        assert!(!harness.state().programmer_open);
        tap(&mut harness, "Command");
        assert!(harness.state().programmer_open);
        let button = harness.get_by_label("Command").rect();
        let enter = harness.get_by_label("Enter").rect();
        let store = harness.get_by_label("Store").rect();
        save(&mut harness, "08-programmer");
        assert!(enter.right() < button.left() && button.left() - enter.right() < 40.0, "drawer sits right next to the sidebar");
        assert!(button.bottom() - enter.bottom() < 60.0, "drawer bottom lines up with the Command button");
        assert!(store.top() < enter.top());
        tap(&mut harness, "Enter");
        assert!(harness.state().programmer_open);
        tap(&mut harness, "Setup");
        assert!(harness.state().programmer_open && harness.state().setup_open);
        tap(&mut harness, "Setup");
        tap(&mut harness, "Command");
        assert!(!harness.state().programmer_open);
        assert!(harness.query_by_label("Store").is_none());
    }

    #[test]
    fn setup_home_shows_its_two_columns_under_a_thin_bar() {
        let mut harness = harness();
        tap(&mut harness, "Setup");
        assert!(harness.state().setup_open);
        save(&mut harness, "setup-home");
        let grid = harness.state().grid_rect;
        let patch = harness.get_by_label("Patch & Fixture Schedule").rect();
        let update = harness.get_by_label("Software Update").rect();
        assert!(patch.top() - grid.top() < 160.0, "the columns sit right under the bar, not under a page-high one: {patch:?} {grid:?}");
        assert!((patch.top() - update.top()).abs() < 80.0 && update.left() > patch.right(), "Show on the left, Console on the right");
        for label in ["Remote Inputs Setup", "Auto Create", "Show Settings", "Date & Time", "Edit Keyboard Shortcuts"] {
            assert!(harness.query_by_label(label).is_some(), "{label} missing");
        }
        tap(&mut harness, "Auto Create");
        let close = harness.get_all_by_label("Close").last().expect("close").rect();
        assert!(close.top() - grid.top() < 80.0, "the page bar is thin too");
        save(&mut harness, "setup-auto-create");
        tap(&mut harness, "Close");
        assert!(harness.query_by_label("Patch & Fixture Schedule").is_some(), "Close goes back to the Setup home");

        tap(&mut harness, "Remote Inputs Setup");
        tap(&mut harness, "Add");
        tap(&mut harness, "Add");
        let midi: Vec<_> = harness.state().show.remote_inputs.iter().map(|r| (r.input, r.executor)).collect();
        assert_eq!(midi, vec![(0, 1), (1, 2)], "Add puts a line after the last one");
        tap(&mut harness, "Remote 1 Type");
        tap(&mut harness, "Exec");
        assert_eq!(harness.state().show.remote_inputs[0].kind, crate::extras::RemoteType::Exec, "Type is a selector");
        tap(&mut harness, "Remote 2 Note");
        type_in(&mut harness, "60");
        assert_eq!(harness.state().show.remote_inputs[1].input, 60);
        tap(&mut harness, "Remote row 2");
        tap(&mut harness, "Delete");
        assert_eq!(harness.state().show.remote_inputs.len(), 1);
        save(&mut harness, "setup-remote-inputs");
        tap(&mut harness, "Close");

        tap(&mut harness, "Date & Time");
        tap(&mut harness, "Year");
        type_in(&mut harness, "2031");
        assert_eq!(chrono::Datelike::year(&harness.state().console_time()), 2031, "the console clock moves, not the computer's");
        save(&mut harness, "setup-date-time");
        tap(&mut harness, "Back to the computer clock");
        assert_eq!(harness.state().settings.clock.offset, 0);
        tap(&mut harness, "Close");

        tap(&mut harness, "Themes");
        tap(&mut harness, "Use this theme");
        assert_eq!(harness.state().settings.theme, crate::theme::Theme::Brutal);
        settle(&mut harness);
        assert!(crate::theme::brutal());
        save(&mut harness, "setup-themes-brutal");
        tap(&mut harness, "Close");
        tap(&mut harness, "Auto Create");
        save(&mut harness, "setup-auto-create-brutal");
        tap(&mut harness, "Close");
        tap(&mut harness, "Setup");
        settle(&mut harness);
        save(&mut harness, "brutal-console");
        harness.state_mut().settings.theme = crate::theme::Theme::Original;
        settle(&mut harness);
        assert!(!crate::theme::brutal());
        assert!(harness.state().settings.night, "night mode is on by default");
        tap(&mut harness, "Themes");
        tap(&mut harness, "Night mode");
        assert!(!harness.state().settings.night);
        settle(&mut harness);
        assert!(!crate::theme::night(), "off, the panels turn light");
        save(&mut harness, "setup-themes-day");
        tap(&mut harness, "Close");
        harness.state_mut().setup_open = false;
        settle(&mut harness);
        layout(&mut harness);
        save(&mut harness, "day-console");
        harness.state_mut().settings.night = true;
        settle(&mut harness);
        assert!(crate::theme::night());
    }

    #[test]
    fn gels_timers_profiles_and_timecode_pools() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Pools", "Gels");
        tap(&mut harness, "Gel 1");
        assert_eq!(harness.state().show.gels.len(), crate::extras::GEL_LIBRARY.len(), "the first tap on an empty Gels pool loads the library");
        harness.state_mut().show.select(&[11]);
        tap(&mut harness, "Gel 1");
        let rgb = crate::extras::GEL_LIBRARY[0].2;
        let colour = harness.state().show.fixture(11).unwrap().colour.rgb;
        assert_eq!([colour.r(), colour.g(), colour.b()], rgb, "a gel gives its color to the selection");

        open(&mut harness, (0, 2), "Pools", "Timers");
        tap(&mut harness, "Timer 1");
        assert!(harness.state().item_editor == Some((PoolKind::Timers, 1)), "an empty place makes a timer and opens it");
        tap(&mut harness, "Close");
        tap(&mut harness, "Timer 1");
        assert!(harness.state().show.timers[&1].started.is_some(), "a tap starts it");
        tap(&mut harness, "Timer 1");
        assert!(harness.state().show.timers[&1].started.is_none(), "another stops it");

        open(&mut harness, (8, 0), "Pools", "DMX Profiles");
        tap(&mut harness, "Profile 1");
        tap(&mut harness, "Close");
        harness.state_mut().show.profiles.get_mut(&1).unwrap().curve = crate::extras::Curve::Switch;
        harness.state_mut().show.select(&[1]);
        tap(&mut harness, "Profile 1");
        assert_eq!(harness.state().show.profile_links.get(&1), Some(&1), "a tap links the selection");
        {
            let show = &mut harness.state_mut().show;
            show.select(&[1]);
            show.set_dimmer(0.1);
            let patch = show.fixture(1).unwrap().patch.expect("patched");
            let looks = show.live(0.0);
            let out = show.dmx(&looks);
            assert_eq!(out[&patch.universe][patch.address as usize - 1], 255, "a Switch profile sends any level as full");
        }

        open(&mut harness, (8, 2), "Pools", "Timecode");
        tap(&mut harness, "Timecode 1");
        tap(&mut harness, "Close");
        harness.state_mut().show.timecodes.get_mut(&1).unwrap().add(0.0, crate::extras::TcAction::Command("Fixture 21 At 50".into()));
        tap(&mut harness, "Timecode 1");
        assert!(harness.state().tc.playing, "a tap plays it");
        harness.run_steps(3);
        assert_eq!(harness.state().show.fixture(21).unwrap().dimmer, 0.5, "its events run as it plays");
    }

    #[test]
    fn midi_notes_play_executors_and_commands() {
        use super::midi::{MidiKind, MidiMessage};
        use crate::extras::{RemoteInput, RemoteSource, RemoteType};
        let mut harness = harness();
        harness.state_mut().executor_mut(1, 1).assignment = Assignment::Preset { attribute: Attribute::Dimmer, number: 1, fixtures: vec![1, 2] };
        let note = |number: u8, value: u8| MidiMessage { kind: MidiKind::Note, channel: 1, number, value };
        {
            let state = harness.state_mut();
            let mut fader = RemoteInput::new(RemoteSource::Midi, 36, 1);
            fader.kind = RemoteType::Exec;
            fader.button = 0;
            let mut go = RemoteInput::new(RemoteSource::Midi, 37, 1);
            go.kind = RemoteType::Exec;
            go.button = 1;
            go.channel = 2;
            let mut command = RemoteInput::new(RemoteSource::Midi, 38, 1);
            command.kind = RemoteType::Cmd;
            command.command = "Fixture 21 At 50".into();
            state.show.remote_inputs = vec![fader, go, command];
        }
        harness.state().midi.inject(note(36, 127));
        settle(&mut harness);
        assert_eq!(harness.state().fader_level(1, 1), Some(1.0), "Button Fader follows the velocity");
        assert!(harness.state().exec_state(1, 1).active);
        harness.state().midi.inject(note(36, 0));
        settle(&mut harness);
        assert!(!harness.state().exec_state(1, 1).active, "the note off pulls it down");

        harness.state().midi.inject(note(37, 100));
        settle(&mut harness);
        assert!(!harness.state().exec_state(1, 1).active, "channel 2 only: channel 1 does nothing");
        harness.state().midi.inject(MidiMessage { channel: 2, ..note(37, 100) });
        settle(&mut harness);
        assert!(harness.state().exec_state(1, 1).active, "Button 1 runs the executor's first action (Go+)");

        harness.state().midi.inject(note(38, 90));
        settle(&mut harness);
        assert_eq!(harness.state().show.fixture(21).unwrap().dimmer, 0.5, "CMD runs its command");

        harness.state_mut().midi_learn = Some(2);
        harness.state().midi.inject(MidiMessage { kind: MidiKind::Control, channel: 5, number: 7, value: 10 });
        settle(&mut harness);
        let learned = &harness.state().show.remote_inputs[2];
        assert_eq!((learned.input, learned.channel), (7, 5), "Learn takes the number and the channel");
        assert!(harness.state().midi_learn.is_none());

        harness.state_mut().show.remotes_off.push(RemoteSource::Midi);
        harness.state_mut().show.fixtures.iter_mut().find(|f| f.id == 21).unwrap().dimmer = 0.0;
        harness.state().midi.inject(MidiMessage { kind: MidiKind::Control, channel: 5, number: 7, value: 127 });
        settle(&mut harness);
        assert_eq!(harness.state().show.fixture(21).unwrap().dimmer, 0.0, "Disabled MIDI remotes play nothing");
    }

    #[test]
    fn function_keys_work_on_presets() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Colour");
        tap(&mut harness, "Command");
        let preset = |harness: &Harness<'_, Console>, n: u16| harness.state().show.pool(Attribute::Colour).presets.get(&n).map(|p| p.name.clone());

        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Store");
        assert_eq!(harness.state().function, Some(Function::Store));
        let pos = cell(&harness, 5, 0);
        click(&mut harness, pos);
        if harness.state().show.pool(Attribute::Colour).presets.contains_key(&5) {
            assert!(harness.state().pool_store_choice.is_some(), "Store on a preset that exists asks Merge, Overwrite or Remove");
            tap(&mut harness, "Overwrite");
        }
        assert_eq!(harness.state().function, None);
        assert!(harness.state().entry.is_none(), "storing does not ask for a name");
        assert!(preset(&harness, 5).is_some());

        tap(&mut harness, "Copy");
        let (from, to) = (cell(&harness, 1, 0), cell(&harness, 3, 1));
        click(&mut harness, from);

        save(&mut harness, "18-copy-source");
        click(&mut harness, to);
        assert_eq!(preset(&harness, 11).as_deref(), Some("White"));
        assert_eq!(preset(&harness, 1).as_deref(), Some("White"));

        tap(&mut harness, "Move");
        let (from, to) = (cell(&harness, 2, 0), cell(&harness, 6, 1));
        click(&mut harness, from);
        click(&mut harness, to);
        assert_eq!(preset(&harness, 14).as_deref(), Some("Red"));
        assert_eq!(preset(&harness, 2), None);

        tap(&mut harness, "Delete");
        let pos = cell(&harness, 4, 0);
        click(&mut harness, pos);
        assert!(harness.state().delete_confirm.is_some(), "Delete asks first");
        tap(&mut harness, "Delete");
        assert_eq!(preset(&harness, 4), None);

        tap(&mut harness, "Label");
        let pos = cell(&harness, 1, 0);
        click(&mut harness, pos);
        type_in(&mut harness, "cool");
        assert_eq!(preset(&harness, 1).as_deref(), Some("Cool"));

        tap(&mut harness, "Store");
        tap(&mut harness, "Clear");
        assert_eq!(harness.state().function, None);

        tap(&mut harness, "Highlight");
        assert!(harness.state().show.highlight);
        tap(&mut harness, "Blind");
        assert!(harness.state().show.blind.is_some());
        tap(&mut harness, "Blind");
        assert!(harness.state().show.blind.is_none());

        tap(&mut harness, "Attribute");
        tap(&mut harness, "Attribute Pan");
        assert_eq!(harness.state().channel, Channel::Pan);
        for key in ["Fixture", "3", "At", "2", "5", "Enter"] {
            tap(&mut harness, key);
        }
        assert_eq!(harness.state().show.fixture(3).unwrap().pan, 0.25);
        assert_eq!(harness.state().show.fixture(3).unwrap().dimmer, 0.8);
        save(&mut harness, "19-functions");

        for key in ["Group", "2", "Enter"] {
            tap(&mut harness, key);
        }
        assert_eq!(harness.state().show.selection, vec![11, 12, 13, 14]);
        for key in ["Fixture", "1", "1", "At", "Preset", "4", ".", "3", "Enter"] {
            tap(&mut harness, key);
        }
        assert_eq!(harness.state().show.fixture(11).unwrap().colour.name, "Amber");
        assert_eq!(harness.state().show.fixture(12).unwrap().colour.name, "Sky");
        let store = harness.get_by_label("Store").rect();
        let delete = harness.get_by_label("Delete").rect();
        let back = harness.get_by_label("Back!").rect();
        assert!(store.top() > back.top() && back.top() > delete.top(), "the first column counts from the bottom up");
        assert!(harness.get_by_label("Highlight").rect().top() == store.top(), "Store, Highlight, Exec and Blind share the bottom row");
        assert!(delete.top() < harness.get_by_label("Group").rect().top(), "Delete, Move and Copy sit on top");
        let master = harness.get_by_label("Master").rect();
        assert!(master.left() > harness.get_by_label("BlackOut").rect().right(), "the master fader sits right of the keys");

        let before = preset(&harness, 3);
        tap(&mut harness, "Delete");
        let pos = cell(&harness, 3, 0);
        click(&mut harness, pos);
        tap(&mut harness, "Delete");
        assert_eq!(preset(&harness, 3), None);
        tap(&mut harness, "Back!");
        assert_eq!(preset(&harness, 3), before, "Back! undoes the delete");

        harness.state_mut().show.highlight = false;
        harness.state_mut().show.select(&[11]);
        harness.state_mut().show.set_dimmer(1.0);
        let dimmer = |harness: &Harness<'_, Console>| harness.state().live(0.0).iter().find(|l| l.id == 11).unwrap().dimmer;
        click(&mut harness, master.center());
        assert!((dimmer(&harness) - 0.5).abs() < 0.05, "the master scales every dimmer");
        tap(&mut harness, "BlackOut");
        assert_eq!(dimmer(&harness), 0.0);
        save(&mut harness, "19b-command");
        tap(&mut harness, "BlackOut");
        assert!(dimmer(&harness) > 0.4);
    }

    #[test]
    fn effects_drawer_builds_stores_and_runs_effects() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Pools", "Effects");
        open(&mut harness, (0, 4), "Others", "2D view");
        harness.state_mut().show.select(&[1, 2, 3, 4, 5, 6, 7, 8]);
        tap(&mut harness, "Command");
        tap(&mut harness, "Effects");
        assert!(harness.state().effects_open && !harness.state().programmer_open, "only one drawer at a time");
        tap(&mut harness, "+ Attribute");
        assert!(harness.query_by_label("Effect Gobo").is_some(), "spots bring gobo");
        assert!(harness.query_by_label("Effect Pan").is_none(), "pan and tilt go together");
        save(&mut harness, "20-effects-start");
        tap(&mut harness, "Effect Intensity");
        assert_eq!(harness.state().effect_edit, Some(DRAFT));
        let effect = |harness: &Harness<'_, Console>| {
            let id = harness.state().effect_edit.unwrap();
            harness.state().show.effect(id).unwrap().clone()
        };
        let layer = |harness: &Harness<'_, Console>| effect(harness).layers[harness.state().effect_layer].clone();
        assert_eq!(effect(&harness).fixtures, (1..=8).collect::<Vec<_>>());
        assert!(harness.query_by_label("Run effect").is_none() && harness.query_by_label("New").is_none());

        tap(&mut harness, "Selective");
        tap(&mut harness, "Center out");
        tap(&mut harness, "Speed");
        type_in(&mut harness, "120");
        tap(&mut harness, "Low");
        type_in(&mut harness, "-50");
        tap(&mut harness, "Width");
        type_in(&mut harness, "0");
        assert!(harness.state().entry.as_ref().unwrap().error.is_some());
        type_in(&mut harness, "50");
        tap(&mut harness, "Phase");
        type_in(&mut harness, "0 thru 90");
        let l = layer(&harness);
        assert_eq!((effect(&harness).scope, l.phasing), (Scope::Selective, Phasing::CenterOut));
        assert_eq!((l.speed, l.low, l.width, l.phase), (Range::single(120.0), Range::single(-50.0), Range::single(50.0), Range::span(0.0, 90.0)));

        let speed = harness.get_by_label("Speed").rect().center();
        harness.hover_at(speed);
        settle(&mut harness);
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
        settle(&mut harness);
        assert_eq!(layer(&harness).speed, Range::single(121.0), "the mouse wheel nudges the value");
        harness.drag_at(speed);
        harness.step();
        for i in 1..=6 {
            harness.hover_at(speed - egui::vec2(0.0, 5.0 * i as f32));
            harness.step();
        }
        harness.drop_at(speed - egui::vec2(0.0, 30.0));
        settle(&mut harness);
        assert!(layer(&harness).speed.from > 121.0, "dragging up raises the value");

        tap(&mut harness, "Form");
        tap(&mut harness, "New custom form");
        assert_eq!(layer(&harness).form, Form::Custom(1));
        let plot = super::effects::graph_plot(harness.get_by_label("Effect shape").rect());
        let at = |x: f32, y: f32| pos2(plot.left() + x / 360.0 * plot.width(), plot.center().y - y / 100.0 * plot.height() / 2.0);
        click(&mut harness, at(135.0, 25.0));
        let points = harness.state().show.forms[0].points.clone();
        assert_eq!(points.len(), 4);
        assert!(points.iter().any(|p| (p.x - 270.0).abs() <= 2.0 && p.y.abs() <= 2.0), "{points:?}");
        save(&mut harness, "21-custom-form");
        click(&mut harness, at(45.0, 100.0));
        assert_eq!(harness.state().show.forms[0].points.len(), 3, "tapping a point removes it");
        tap(&mut harness, "Form");
        hold(&mut harness, "Form Custom 1");
        tap(&mut harness, "Delete");
        assert!(harness.state().show.forms.is_empty());
        assert_eq!(layer(&harness).form, Form::Sine);

        tap(&mut harness, "+ Attribute");
        tap(&mut harness, "Effect Pan / Tilt");
        assert_eq!(effect(&harness).layers.len(), 2);
        assert_eq!(layer(&harness).target, crate::effects::Target::Position);
        if harness.state().form_picker {
            tap(&mut harness, "Form");
        }
        tap(&mut harness, "Form");
        tap(&mut harness, "Form Figure 8");
        assert_eq!(layer(&harness).path, crate::effects::Path::Eight);
        let pad = super::effects::pad_rect(harness.get_by_label("Position pad").rect());
        click(&mut harness, pad.center() + egui::vec2(pad.width() / 4.0, 0.0));
        assert_eq!(layer(&harness).center.x, 50.0);
        let drag = |harness: &mut Harness<'_, Console>, from: Pos2, to: Pos2| {
            harness.hover_at(from);
            harness.step();
            harness.drag_at(from);
            harness.step();
            for i in 1..=6 {
                harness.hover_at(from + (to - from) * (i as f32 / 6.0));
                harness.step();
            }
            harness.drop_at(to);
            settle(harness);
        };
        drag(&mut harness, pad.left_top() + egui::vec2(12.0, 12.0), pad.left_bottom() + egui::vec2(12.0, -12.0));
        assert_eq!(layer(&harness).rotation, 0.0, "dragging only moves the shape; two fingers turn it");
        tap(&mut harness, "Angle");
        type_in(&mut harness, "45");
        assert_eq!(layer(&harness).rotation, 45.0);
        tap(&mut harness, "Form");
        tap(&mut harness, "New custom form");
        let center = pad.center() + egui::vec2(pad.width() / 4.0, 0.0);
        drag(&mut harness, center, pad.center());
        assert!(layer(&harness).center.x.abs() < 3.0, "the center of a custom shape moves too: {:?}", layer(&harness).center);
        save(&mut harness, "22-position");
        tap(&mut harness, "Layer Intensity");
        assert_eq!(harness.state().effect_layer, 0);

        assert!(harness.query_by_label("Store effect").is_none(), "Store lives in the Command panel");
        assert!(harness.state().show.effect(DRAFT).unwrap().running(), "the effect in the programmer runs right away");
        tap(&mut harness, "Command");
        tap(&mut harness, "Store");
        tap(&mut harness, "Effect 3");
        assert_eq!(harness.state().show.effect(3).unwrap().name, "Effect 3");
        assert!(harness.state().show.effect(DRAFT).is_none());
        harness.state_mut().show.selection.clear();
        tap(&mut harness, "Effect 3");
        assert_eq!(harness.state().show.selection, (1..=8).collect::<Vec<_>>(), "a selective effect selects its fixtures first");
        harness.run_steps(3);
        tap(&mut harness, "Effect 3");
        assert_eq!(harness.state().show.effect(3).unwrap().run.as_ref().unwrap().fixtures, (1..=8).collect::<Vec<_>>());
        save(&mut harness, "23-effect-running");
        harness.run_steps(3);
        tap(&mut harness, "Effect 3");
        assert!(harness.state().show.effect(3).unwrap().running(), "tapping a running effect keeps it running");
        type_line(&mut harness, "Off Fx 3");
        assert!(!harness.state().show.running());

        harness.state_mut().show.select(&[21, 22]);
        tap(&mut harness, "Effect 5");
        assert_eq!(harness.state().effect_slot, None, "tapping an empty place does nothing");
        right_click(&mut harness, "Effect 5");
        assert_eq!(harness.state().effect_slot, Some(5));
        tap(&mut harness, "+ Attribute");
        tap(&mut harness, "Effect Intensity");
        assert_eq!(harness.state().effect_edit, Some(5), "an effect made from an empty pool place is stored right there");
        assert_eq!(harness.state().show.effect(5).unwrap().fixtures, vec![21, 22]);

        tap(&mut harness, "Command");
        tap(&mut harness, "Delete");
        tap(&mut harness, "Effect 3");
        tap(&mut harness, "Delete");
        assert!(harness.state().show.effect(3).is_none());
    }

    #[test]
    fn groups_add_up_and_pool_items_have_options() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Pools", "Groups");
        tap(&mut harness, "Group 1");
        tap(&mut harness, "Group 2");
        assert_eq!(harness.state().show.selection.len(), 4, "a new group replaces the selection");
        harness.state_mut().line = "+".into();
        tap(&mut harness, "Group 1");
        assert_eq!(harness.state().show.selection.len(), 12, "+ before a group adds it");
        hold(&mut harness, "Group 1");
        assert!(harness.state().editing.as_ref().is_some_and(|e| e.kind == PoolKind::Groups && e.number == 1), "holding a group edits it");
        assert_eq!(harness.state().show.selection.len(), 8, "editing a group selects its fixtures");
        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Update");
        tap(&mut harness, "Update");
        assert_eq!(harness.state().show.pool_groups[&1].fixtures, vec![1, 2], "Update stores the new selection");
        assert!(harness.state().editing.is_none());
        harness.state_mut().slot_double(PoolKind::Groups, 3);
        assert_eq!(harness.state().show.selection, vec![21, 22, 23, 24], "a double tap keeps only that group");

        let open_menu = |harness: &mut Harness<'_, Console>, label: &str| {
            let pos = harness.get_by_label(label).rect().center();
            harness.hover_at(pos);
            harness.step();
            harness.drag_at(pos);
            for _ in 0..4 {
                harness.step();
            }
            harness.hover_at(pos + egui::vec2(30.0, 0.0));
            harness.step();
            harness.drop_at(pos + egui::vec2(30.0, 0.0));
            settle(harness);
        };
        open_menu(&mut harness, "Group 2");
        assert_eq!(harness.state().menu.as_ref().map(|m| m.target), Some(Target::Slot(PoolKind::Groups, 2)));
        save(&mut harness, "33-pool-menu");
        tap(&mut harness, "Style");
        assert_eq!(harness.state().style_editor, Some(super::history::StyleTarget::Slot(PoolKind::Groups, 2)));
        let canvas = harness.get_by_label("Style canvas").rect();
        let (from, to) = (canvas.left_top() + egui::vec2(60.0, 60.0), canvas.right_bottom() - egui::vec2(60.0, 60.0));
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        for i in 1..=6 {
            harness.hover_at(from + (to - from) * (i as f32 / 6.0));
            harness.step();
        }
        harness.drop_at(to);
        settle(&mut harness);
        assert!(harness.state().show.styles["Group 2"].lines[0].points.len() > 3);
        save(&mut harness, "34-style");
        tap(&mut harness, "Close");
        save(&mut harness, "35-pool-style");

        open_menu(&mut harness, "Group 3");
        tap(&mut harness, "Delete");
        tap(&mut harness, "Delete");
        assert_eq!(harness.state().show.pool_groups.len(), 2);
        assert!(harness.state().show.fixture(21).is_some(), "pool groups only hold a selection");
        tap(&mut harness, "Command");
        tap(&mut harness, "Back!");
        assert_eq!(harness.state().show.pool_groups.len(), 3);
        tap(&mut harness, "Delete");
        tap(&mut harness, "Style");
        assert_eq!(harness.state().function, Some(Function::DeleteStyle));
        tap(&mut harness, "Group 2");
        assert!(harness.state().show.styles.is_empty());
    }

    #[test]
    fn switching_effects_asks_about_changes() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Pools", "Effects");
        harness.state_mut().show.select(&[1, 2, 3, 4]);
        for slot in [1, 2] {
            harness.state_mut().show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
            harness.state_mut().show.effect_mut(DRAFT).unwrap().scope = Scope::Universal;
            harness.state_mut().show.store_effect(DRAFT, slot);
        }
        tap(&mut harness, "Effects");
        right_click(&mut harness, "Effect 1");
        assert_eq!(harness.state().effect_edit, Some(1));
        tap(&mut harness, "Selective");
        right_click(&mut harness, "Effect 2");
        assert_eq!(harness.state().effect_switch, Some(2));
        save(&mut harness, "36-effect-switch");
        tap(&mut harness, "Ignore");
        assert_eq!(harness.state().effect_edit, Some(2));
        assert_eq!(harness.state().show.effect(1).unwrap().scope, Scope::Universal, "ignored changes go back");
        tap(&mut harness, "Selective");
        right_click(&mut harness, "Effect 1");
        tap(&mut harness, "Store");
        assert_eq!(harness.state().effect_edit, Some(1));
        assert_eq!(harness.state().show.effect(2).unwrap().scope, Scope::Selective, "stored changes stay");
    }

    #[test]
    fn three_d_view() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Others", "Stage view");
        harness.state_mut().show.select(&[1, 2]);
        harness.state_mut().show.set_dimmer(1.0);
        tap(&mut harness, "Stage view options");
        let haze = harness.get_by_label("Haze slider").rect();
        click(&mut harness, pos2(haze.right() - 10.0, haze.center().y));
        assert!(harness.state().view3d.haze > 0.9, "the haze slider goes up to heavy");
        let grid = harness.get_by_label("Grid slider").rect();
        click(&mut harness, pos2(grid.left() + 2.0, grid.center().y));
        assert!(harness.state().view3d.grid < 0.05, "the grid fades out");
        save(&mut harness, "37-3d-options");
        tap(&mut harness, "Close");
        save(&mut harness, "37-3d");
        let view = harness.get_by_label("Stage view").rect();
        let start = harness.state().view3d.yaw;
        let from = view.center();
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        harness.hover_at(from + egui::vec2(80.0, 0.0));
        harness.step();
        harness.drop_at(from + egui::vec2(80.0, 0.0));
        settle(&mut harness);
        assert!(harness.state().view3d.yaw < start, "dragging orbits the camera");
    }

    fn drag_between(harness: &mut Harness<'_, Console>, from: Pos2, to: Pos2) {
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        for i in 1..=6 {
            harness.hover_at(from + (to - from) * (i as f32 / 6.0));
            harness.step();
        }
        harness.drop_at(to);
        settle(harness);
    }

    #[test]
    fn pool_colours_window_squares_and_clock() {
        let mut harness = harness();
        layout(&mut harness);
        tap(&mut harness, "Dimmer handle");
        assert_eq!(harness.state().colour_picker.map(|(kind, _)| kind), Some(PoolKind::Preset(Attribute::Dimmer)), "tapping a pool header opens its options");
        save(&mut harness, "43-pool-colour");
        tap(&mut harness, "Swatch 2");
        assert_eq!(harness.state().show.pool_colours["Dimmer"], [255, 64, 64]);
        let dimmer = harness.state().colour_picker.unwrap().1;
        tap(&mut harness, "Show Label Off");
        assert_eq!(harness.state().screens[0].panels[dimmer].option & super::pools::POOL_NO_LABEL, super::pools::POOL_NO_LABEL, "Show Label Off stays on this window");
        tap(&mut harness, "Save to Default");
        assert_eq!(harness.state().show.window_defaults.get("Dimmer").map(|d| d.0), Some(super::pools::POOL_NO_LABEL));
        tap(&mut harness, "Show Label On");
        assert_eq!(harness.state().screens[0].panels[dimmer].option & super::pools::POOL_NO_LABEL, 0);
        tap(&mut harness, "Load from Default");
        assert_eq!(harness.state().screens[0].panels[dimmer].option & super::pools::POOL_NO_LABEL, super::pools::POOL_NO_LABEL);
        tap(&mut harness, "Show Label On");
        tap(&mut harness, "Close");
        harness.state_mut().show.pool_colours.insert("Dimmer".into(), [64, 110, 255]);
        harness.run();
        save(&mut harness, "44-pool-coloured");

        tap(&mut harness, "Fixture sheet options");
        assert_eq!(harness.state().window_options, Some(2), "a tap on the square opens the options window");
        assert!(harness.state().menu.is_none());
        save(&mut harness, "46-window-options");
        tap(&mut harness, "DMX value");
        tap(&mut harness, "Show Patch Address");
        tap(&mut harness, "Close");
        assert_eq!(harness.state().screens[0].panels[2].option, super::sheets::SHEET_DMX | super::sheets::SHEET_PATCH);

        tap(&mut harness, "Screen 2");
        open(&mut harness, (0, 0), "System", "System time");
        save(&mut harness, "45-clock");
        tap(&mut harness, "System time options");
        tap(&mut harness, "HH:MM:SS.MS");
        tap(&mut harness, "Close");
        assert_eq!(harness.state().screens[1].panels[0].option, 2);
        assert_eq!(crate::show::Show::demo().fixture(1).unwrap().shutter, 0.0);
    }

    #[test]
    fn colour_mix_ramp() {
        let mut harness = harness();
        harness.state_mut().show.select(&[11, 12]);
        tap(&mut harness, "Effects");
        tap(&mut harness, "+ Attribute");
        tap(&mut harness, "Effect Colour Mix");
        let layer = |harness: &Harness<'_, Console>| harness.state().show.effect(DRAFT).unwrap().layers[0].clone();
        assert_eq!(layer(&harness).target, crate::effects::Target::ColourMix);
        tap(&mut harness, "Form");
        tap(&mut harness, "Palette Rainbow");
        assert_eq!(layer(&harness).ramp.len(), 8);
        let ramp = harness.get_by_label("Colour ramp").rect();
        let bar = egui::Rect::from_min_max(ramp.min + egui::vec2(24.0, 26.0), pos2(ramp.right() - 24.0, ramp.bottom() - 48.0));
        click(&mut harness, pos2(bar.left() + bar.width() * 0.06, bar.center().y));
        assert_eq!(layer(&harness).ramp.len(), 9, "tapping the ramp adds a colour");
        let stop = harness.state().ramp_stop.unwrap();
        tap(&mut harness, "Ramp colour 2");
        assert_eq!(layer(&harness).ramp[stop].colour, [255, 64, 64]);
        tap(&mut harness, "Softness");
        type_in(&mut harness, "0");
        assert!(layer(&harness).ramp.iter().all(|s| s.soft_left == 0.0));
        let marker = pos2(bar.left() + layer(&harness).ramp[stop].at * bar.width(), bar.bottom() + 20.0);
        drag_between(&mut harness, marker, marker + egui::vec2(-30.0, 0.0));
        assert!(layer(&harness).custom_softness, "dragging a softness dot switches to per point softness");
        save(&mut harness, "47-colour-mix");
    }

    #[test]
    fn strobe_is_its_own_attribute() {
        let mut show = crate::show::Show::demo();
        show.select(&[1]);
        show.set_dimmer(1.0);
        show.set_channel(Channel::Shutter, 0.7);
        for time in [0.0, 0.03, 0.07, 0.11] {
            let look = show.live(time);
            assert_eq!(look[0].dimmer, 1.0, "strobe does not touch the dimmer");
            assert_eq!(show.dmx(&look)[&1][8], 179, "it has its own DMX channel");
        }
        assert_eq!(Channel::Shutter.name(), "StrobeIntensity");
        assert_eq!(Channel::Shutter.group(), Attribute::Dimmer);
        assert!(!Channel::Shutter.applies(crate::show::Kind::Blinder), "only fixtures with a strobe show it");
    }

    #[test]
    fn sizes_stay_put() {
        let mut harness = harness();
        let screen = harness.get_by_label("Screen 1").rect();
        let bank = harness.get_by_label("Fader screen 1").rect();
        assert!((screen.top() - bank.top()).abs() < 1.0 && (screen.bottom() - bank.bottom()).abs() < 1.0, "{screen:?} {bank:?}");

        tap(&mut harness, "Wheels");
        assert!(harness.state().show.selection.is_empty());
        let wheels = harness.get_by_label("Wheel 1").rect();
        let dimmer = harness.get_by_label("Wheels Dimmer").rect();
        assert!(dimmer.bottom() < wheels.top(), "attribute buttons sit above the wheels");
        assert_eq!(harness.state().wheel_pages().1[0][0], super::wheels::WheelTarget::Channel(Channel::Dimmer), "wheels show something even with nothing selected");
        tap(&mut harness, "Wheels");

        harness.state_mut().show.select(&[1]);
        tap(&mut harness, "Effects");
        tap(&mut harness, "+ Attribute");
        tap(&mut harness, "Effect Intensity");
        let width = harness.get_by_label("Effect shape").rect().width();
        tap(&mut harness, "Form");
        tap(&mut harness, "Form PWM");
        assert_eq!(harness.get_by_label("Effect shape").rect().width(), width, "PWM does not stretch the panel");

        harness.state_mut().open_exec_editor(1, 1, None);
        settle(&mut harness);
        let close = harness.get_by_label("Close").rect();
        tap(&mut harness, "Tab Priority");
        assert_eq!(harness.get_by_label("Close").rect(), close, "changing tabs keeps the window size");
        tap(&mut harness, "Tab Cues");
        assert_eq!(harness.get_by_label("Close").rect(), close);
        save(&mut harness, "42-exec-steady");
    }

    #[test]
    fn delete_takes_screens_fader_screens_and_pages() {
        let mut harness = harness();
        layout(&mut harness);
        tap(&mut harness, "Command");
        tap(&mut harness, "Delete");
        tap(&mut harness, "Screen 1");
        assert!(harness.state().screens[0].panels.is_empty());
        tap(&mut harness, "Back!");
        assert_eq!(harness.state().screens[0].panels.len(), 6);
        tap(&mut harness, "Delete");
        tap(&mut harness, "Fader screen 1");
        assert!(harness.state().fader_screens.is_empty());
        tap(&mut harness, "Back!");
        assert_eq!(harness.state().fader_screens.len(), 1);
        harness.state_mut().go_page(2);
        harness.state_mut().go_page(1);
        tap(&mut harness, "Pages");
        harness.state_mut().function = Some(Function::Delete);
        save(&mut harness, "38-pages-column");
        tap(&mut harness, "Go to page 2");
        assert!(!harness.state().pages.contains_key(&2));
    }

    #[test]
    fn store_command_and_clear_taps() {
        let mut harness = harness();
        tap(&mut harness, "Command");
        for key in ["Store", "Fixture", "1", "Thru", "3", "Group", "5", "Enter"] {
            tap(&mut harness, key);
        }
        assert_eq!(harness.state().show.pool_groups[&5].fixtures, vec![1, 2, 3]);
        assert_eq!(harness.state().show.selection, vec![1, 2, 3]);
        let state = harness.state_mut();
        state.now = 10.0;
        state.press("Clear");
        assert!(state.show.selection.is_empty());
        assert!(!state.show.programmer.is_empty(), "one Clear keeps the programmer");
        state.show.select(&[4]);
        state.now = 10.2;
        state.press("Clear");
        assert!(state.show.programmer.is_empty(), "two quick Clears empty the programmer");
        state.now = 10.4;
        state.press("Clear");
        assert!(!state.programmer_open, "three close the windows");
    }

    #[test]
    fn stage_views_are_edited_on_a_grid() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Others", "2D view");
        tap(&mut harness, "2D edit");
        assert!(harness.state().stage_edit);
        let stage = harness.get_by_label("2D view").rect();
        // One meter is as long both ways: the stage keeps its shape inside the window.
        let span = super::stage::stage_span(stage);
        let at = |p: Pos2| stage.center() + egui::vec2((p.x - 0.5) * span.x, (p.y - 0.5) * span.y);
        tap(&mut harness, "Square");
        let shapes = harness.state().show.views[&1].shapes.len();
        harness.state_mut().show.views.get_mut(&1).unwrap().options.snap_always = true;
        click(&mut harness, at(pos2(0.61, 0.4)));
        let view = harness.state().show.views[&1].clone();
        assert_eq!(view.shapes.len(), shapes + 1);
        let added = view.shapes.last().unwrap().pos;
        let step = view.options.snap[0] / super::stage::STAGE_WIDTH;
        assert!(((added.x / step).round() * step - added.x).abs() < 1e-4, "with Snap Always new shapes land on the snap grid");
        harness.state_mut().show.views.get_mut(&1).unwrap().options.snap_always = false;
        let spot = view.fixtures[&1];
        // Select mode marks with a drag; Move mode moves what is grabbed, freely without Snap Always.
        harness.state_mut().flat_mouse = super::stage::MouseMode::Move;
        drag_between(&mut harness, at(spot), at(spot + egui::vec2(0.1, 0.13)));
        let moved = harness.state().show.views[&1].fixtures[&1];
        assert!((moved.x - (spot.x + 0.1)).abs() < 0.03 && (moved.y - (spot.y + 0.13)).abs() < 0.03, "{moved:?}");
        save(&mut harness, "39-stage-edit");
    }

    #[test]
    fn wheels_follow_the_context() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Sheets", "DMX sheet");
        assert!(harness.query_by_label("1.001").is_some());
        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Wheels");
        assert!(harness.query_by_label("Wheels Colour").is_some());
        let wheel = harness.get_by_label("Wheel 1").rect().center();
        drag_between(&mut harness, wheel, wheel - egui::vec2(0.0, 30.0));
        let up = harness.state().show.fixture(1).unwrap().dimmer;
        assert!((0.81..=0.851).contains(&up), "up adds 1% per step: {up}");
        drag_between(&mut harness, wheel, wheel + egui::vec2(48.0, 0.0));
        let sideways = harness.state().show.fixture(1).unwrap().dimmer;
        assert!(sideways >= up + 0.099, "sideways adds 10%: {up} → {sideways}");
        tap(&mut harness, "Wheel 1 value");
        let entry = harness.state().entry.as_ref().unwrap();
        assert!(entry.keyboard && entry.functions, "the value opens the keypad with the function sets");
        save(&mut harness, "40b-wheel-keypad");
        tap(&mut harness, "Function Deactivate");
        assert_eq!(harness.state().show.mark(1, Channel::Dimmer), crate::show::Mark::Deactivated);
        tap(&mut harness, "Wheel 1 value");
        tap(&mut harness, "Clear");
        for key in ["Key 4", "Key 0"] {
            tap(&mut harness, key);
        }
        tap(&mut harness, "OK");
        assert_eq!(harness.state().show.fixture(1).unwrap().dimmer, 0.4);
        assert_eq!(harness.state().show.mark(1, Channel::Dimmer), crate::show::Mark::Active);
        tap(&mut harness, "Wheels Position");
        save(&mut harness, "40-wheels");

        harness.state_mut().show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
        tap(&mut harness, "Effects");
        tap(&mut harness, "Effect page Speed");
        let speed = harness.get_by_label("Wheel 1").rect().center();
        drag_between(&mut harness, speed, speed - egui::vec2(0.0, 30.0));
        let bpm = harness.state().show.effect(DRAFT).unwrap().layers[0].speed.from;
        assert!((61.0..=65.0).contains(&bpm), "the wheels follow the effect pages: {bpm}");
        save(&mut harness, "41-wheels-effects");

        tap(&mut harness, "Effects");
        tap(&mut harness, "Wheels");
        open(&mut harness, (8, 0), "Others", "Stage view");
        let view = harness.get_by_label("Stage view").rect().center();
        let target = harness.state().view3d.target;
        let yaw = harness.state().view3d.yaw;
        let button = |harness: &mut Harness<'_, Console>, pos: Pos2, pressed: bool| {
            harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
            harness.step();
        };
        harness.hover_at(view);
        harness.step();
        button(&mut harness, view, true);
        for i in 1..=6 {
            harness.hover_at(view + egui::vec2(10.0 * i as f32, 0.0));
            harness.step();
        }
        button(&mut harness, view + egui::vec2(60.0, 0.0), false);
        settle(&mut harness);
        assert_ne!(harness.state().view3d.target, target, "right drag pans");
        assert_eq!(harness.state().view3d.yaw, yaw, "right drag does not orbit");
    }

    #[test]
    fn executors_store_cues_and_play_them() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        tap(&mut harness, "Fader screen 1");
        tap(&mut harness, "Command");
        harness.state_mut().show.select(&[1, 2]);
        harness.state_mut().show.set_dimmer(1.0);
        tap(&mut harness, "Store");
        tap(&mut harness, "Fader 1.1 key 1");
        assert_eq!(harness.state().executor(1, 1).assignment, Assignment::Sequence(1));
        assert!(harness.state().entry.is_none(), "storing does not ask for a name");
        assert_eq!(harness.state().show.sequences[&1].name, "Sequence 1");

        harness.state_mut().show.set_dimmer(0.5);
        tap(&mut harness, "Store");
        tap(&mut harness, "Fader 1.1 key 1");
        assert_eq!(harness.state().store_choice, Some((1, 1)));
        save(&mut harness, "30-store-choice");
        tap(&mut harness, "Add Cue");
        assert_eq!(harness.state().show.sequences[&1].cues.len(), 2);
        harness.state_mut().show.clear_programmer();

        let dimmer = |harness: &Harness<'_, Console>| harness.state().live(10_000.0).iter().find(|l| l.id == 1).unwrap().dimmer;
        assert_eq!(dimmer(&harness), 0.0);
        let fader = harness.get_by_label("Fader 1.1").rect();
        click(&mut harness, fader.center_top() + egui::vec2(0.0, 1.0));
        assert!(harness.state().exec_state(1, 1).active, "raising the fader starts the executor");
        assert!(dimmer(&harness) > 0.95);
        tap(&mut harness, "Fader 1.1 key 1");
        assert_eq!(harness.state().exec_state(1, 1).cue, 1, "Go + moves to cue 2");
        assert!((dimmer(&harness) - 0.5).abs() < 0.02);

        for key in ["Edit", "Exec", "1", ".", "1", "Cue", "2", "Enter"] {
            tap(&mut harness, key);
        }
        let editor = harness.state().exec_editor.unwrap();
        assert_eq!((editor.index, editor.cue), (1, Some(1)));
        save(&mut harness, "31-exec-editor");
        tap(&mut harness, "Cue 2 fade");
        type_in(&mut harness, "0.5");
        tap(&mut harness, "Cue 2 run");
        let cue = harness.state().show.sequences[&1].cues[1].clone();
        assert_eq!((cue.fade, cue.trigger), (0.5, crate::playback::Trigger::Follow));
        tap(&mut harness, "Tab Priority");
        tap(&mut harness, "OTP");
        assert_eq!(harness.state().executor(1, 1).priority, crate::playback::Priority::Otp);
        tap(&mut harness, "Tab Actions");
        assert!(harness.query_all_by_label("Top 1").next().is_some());
        save(&mut harness, "32-exec-actions");
        tap(&mut harness, "Close");
        assert!(harness.state().exec_editor.is_none());

        harness.state_mut().function = Some(Function::Assign);
        harness.state_mut().function_source = Some((crate::screens::PoolKind::Groups, 1));
        tap(&mut harness, "Fader 1.2 key 1");
        assert_eq!(harness.state().executor(1, 2).assignment, Assignment::Group(1));
        assert_eq!(harness.state().fader_level(1, 2), Some(1.0), "a group master starts at full");
        let master = harness.get_by_label("Fader 1.2").rect();
        click(&mut harness, master.center());
        assert!((dimmer(&harness) - 0.25).abs() < 0.03, "{}", dimmer(&harness));

        let flash = harness.get_by_label("Fader 1.3 key 3").rect().center();
        harness.state_mut().function = Some(Function::Assign);
        harness.state_mut().function_source = Some((crate::screens::PoolKind::Sequences, 1));
        tap(&mut harness, "Fader 1.3 key 1");
        harness.hover_at(flash);
        harness.step();
        harness.drag_at(flash);
        harness.step();
        assert_eq!(harness.state().exec_state(1, 3).hold, Some(crate::playback::Hold::Flash), "Flash works while held");
        harness.drop_at(flash);
        harness.step();
        settle(&mut harness);
        assert!(!harness.state().exec_state(1, 3).shown());
    }

    #[test]
    fn sheets_and_views() {
        let mut harness = harness();
        let pos = cell(&harness, 0, 0);
        click(&mut harness, pos);
        tap(&mut harness, "Category System");
        assert!(harness.query_by_label("System time").is_some());
        tap(&mut harness, "Close");

        open(&mut harness, (0, 0), "Sheets", "Preset sheet");
        open(&mut harness, (8, 0), "Sheets", "Effects sheet");
        open(&mut harness, (0, 4), "Pools", "Views");
        open(&mut harness, (8, 4), "Others", "2D view");
        assert!(harness.query_by_label("No All presets stored").is_some());
        tap(&mut harness, "Preset sheet option");
        assert_eq!(harness.state().screens[0].panels[0].option, 1);
        hold(&mut harness, "Preset sheet option");
        tap(&mut harness, "Colour");
        assert_eq!(harness.state().screens[0].panels[0].option, 4);
        assert!(harness.query_all_by_label("Amber").next().is_some());
        assert!(harness.query_by_label("No effects stored").is_some());

        let pos = cell(&harness, 1, 4);
        click(&mut harness, pos);
        assert_eq!(harness.state().current_view, Some(1));
        harness.state_mut().camera.zoom = 1.25;
        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Command");
        tap(&mut harness, "Store");
        let pos = cell(&harness, 5, 4);
        click(&mut harness, pos);
        let view = harness.state().show.views[&5].clone();
        assert_eq!((view.name.as_str(), view.fixtures.len(), view.camera.zoom), ("View 5", 2, 1.25));
        assert_eq!(harness.state().current_view, Some(5));
        tap(&mut harness, "Command");
        assert!(!harness.state().programmer_open, "the drawer would cover the title buttons");
        tap(&mut harness, "Zoom to Fit");
        assert_ne!(harness.state().camera.zoom, 1.25, "Zoom to Fit frames what the view holds");
        tap(&mut harness, "2D view options");
        tap(&mut harness, "Show Name");
        assert!(harness.state().show.views[&5].options.fixtures.show_name);
        tap(&mut harness, "Close");
        save(&mut harness, "24-sheets-views");
    }

    #[test]
    fn pages_switch_screens() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Dimmer");
        tap(&mut harness, "Pages");
        assert!(harness.state().pages_open);
        save(&mut harness, "25-pages");
        tap(&mut harness, "Go to page 2");
        assert_eq!(harness.state().page, 2);
        assert!(harness.state().screens[0].panels.is_empty(), "page 2 starts empty");
        open(&mut harness, (0, 0), "Pools", "Pages");
        tap(&mut harness, "Command");
        for key in ["Page", "1", "Enter"] {
            tap(&mut harness, key);
        }
        assert_eq!(harness.state().page, 1);
        assert_eq!(harness.state().screens[0].panels[0].view, View::Pool(Attribute::Dimmer));
        assert_eq!(harness.state().show.history.last().unwrap().command, "Page 1");
        tap(&mut harness, "Pages");
        tap(&mut harness, "Go to page 3");
        assert_eq!(harness.state().page, 3);
        let pages: Vec<u16> = harness.state().pages.keys().copied().collect();
        assert_eq!(pages, vec![1, 2, 3]);
    }

    #[test]
    fn fader_screens_number_their_faders() {
        let mut harness = harness();
        tap(&mut harness, "Fader screen 1");
        assert_eq!(harness.state().main, super::Main::Bank(0));
        assert!(harness.query_by_label("Fader 1.12").is_some());
        assert!(harness.query_by_label("Fader 1.12 key 5").is_some());
        save(&mut harness, "26-faders");
        let empty = harness.get_by_label("Fader 1.3").rect();
        click(&mut harness, empty.center());
        assert!(!harness.state().pages[&1].levels.contains_key(&3), "an empty executor's fader stays put");
        harness.state_mut().executor_mut_for_test(1, 2);
        let fader = harness.get_by_label("Fader 1.2").rect();
        click(&mut harness, fader.center());
        let level = harness.state().pages[&1].levels[&2];
        assert!((level - 0.5).abs() < 0.05, "{level}");

        tap(&mut harness, "Add fader screen");
        tap(&mut harness, "Buttons");
        assert_eq!(harness.state().main, super::Main::Bank(1));
        assert!(harness.query_by_label("Button 1.13").is_some());
        assert!(harness.query_by_label("Button 1.108").is_some());
        save(&mut harness, "27-buttons");

        hold(&mut harness, "Fader screen 1");
        tap(&mut harness, "Edit");
        assert_eq!(harness.state().bank_editor, Some(0));
        harness.state_mut().fader_screens[0] = FaderScreen::Faders { count: 4 };
        tap(&mut harness, "Close");
        tap(&mut harness, "Fader screen 2");
        assert!(harness.query_by_label("Button 1.5").is_some());
        hold(&mut harness, "Fader screen 2");
        tap(&mut harness, "Delete");
        assert_eq!(harness.state().fader_screens.len(), 1);
        tap(&mut harness, "Screen 1");
        assert_eq!(harness.state().main, super::Main::Grid);
    }

    #[test]
    fn shows_save_and_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Gig.buddy");
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Colour");
        harness.state_mut().show.select(&[1]);
        harness.state_mut().show.new_draft(crate::effects::Target::Channel(crate::effects::Channel::Dimmer));
        harness.state_mut().show.store_effect(DRAFT, 4);
        harness.state_mut().go_page(2);
        harness.state_mut().save_to(&path).unwrap();
        assert_eq!(harness.state().show.name, "Gig");

        tap(&mut harness, "Save");
        assert!(harness.state().save_menu, "one tap opens the save menu");
        save(&mut harness, "28-save-menu");
        tap(&mut harness, "New show");
        tap(&mut harness, "New show");
        assert!(harness.state().show.fixtures.is_empty());
        assert_eq!(harness.state().path, None);

        harness.state_mut().open_from(&path, crate::file::SHOW).unwrap();
        let state = harness.state();
        assert_eq!((state.show.name.as_str(), state.page, state.show.fixtures.len()), ("Gig", 2, 16));
        assert!(state.show.effect(4).is_some());
        assert_eq!(state.pages[&1].screens[0].panels[0].view, View::Pool(Attribute::Colour));

        let mut fast = Harness::builder().with_size([1600.0, 900.0]).with_pixels_per_point(1.0).with_step_dt(0.02).build_eframe(|cc| {
            crate::theme::apply(&cc.egui_ctx);
            Console::new(None)
        });
        fast.run_steps(2);
        fast.state_mut().path = Some(path.clone());
        let pos = fast.get_by_label("Save").rect().center();
        fast.hover_at(pos);
        fast.step();
        for _ in 0..2 {
            fast.drag_at(pos);
            fast.step();
            fast.drop_at(pos);
            fast.step();
        }
        fast.run_steps(30);
        assert!(!fast.state().save_menu, "two taps make a quick backup instead");
        assert_eq!(crate::file::backups(&path).unwrap().len(), 1);
        assert!(fast.state().message.as_ref().unwrap().starts_with("Quick backup"));
    }

    #[test]
    fn closing_always_asks_first() {
        let mut harness = harness();
        harness.state_mut().confirm_exit = true;
        harness.run();
        save(&mut harness, "29-exit");
        assert!(harness.query_by_label("Exit LJ Buddy?").is_some());
        tap(&mut harness, "Cancel");
        assert!(!harness.state().confirm_exit && !harness.state().allow_close);
    }

    #[test]
    fn the_show_goes_on_after_a_restart() {
        let mut harness = harness();
        type_line(&mut harness, "Fixture 1 At 50");
        let now = harness.state().now;
        harness.state_mut().master = 0.7;
        harness.state_mut().blackout = true;
        harness.state_mut().playback.insert((1, 3), crate::playback::ExecState { active: true, cue: 1, started: now - 2.0, ..Default::default() });
        let effect = harness.state().show.effects.first().map(|e| e.id);
        if let Some(id) = effect {
            let run = crate::effects::Run { fixtures: vec![1, 2], started: now - 1.0, released: None, trick: Default::default() };
            harness.state_mut().show.effects.iter_mut().find(|e| e.id == id).unwrap().run = Some(run);
        }
        let mut storage = Memory::default();
        eframe::App::save(harness.state_mut(), &mut storage);
        let restored = Console::new(Some(&storage));
        assert_eq!((restored.master, restored.blackout), (0.7, true));
        let exec = &restored.playback[&(1, 3)];
        assert!(exec.active && exec.cue == 1 && (exec.started + 2.0).abs() < 1e-6, "the executor keeps its cue and its time");
        assert!(restored.show.programmer.contains_key(&1), "the programmer comes back");
        if let Some(id) = effect {
            let run = restored.show.effects.iter().find(|e| e.id == id).unwrap().run.as_ref().unwrap();
            assert_eq!(run.fixtures, vec![1, 2]);
            assert!((run.started + 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn screens_survive_a_restart() {
        let mut storage = Memory::default();
        let mut harness = harness();
        layout(&mut harness);
        eframe::App::save(harness.state_mut(), &mut storage);
        let restored = Console::new(Some(&storage));
        assert_eq!(restored.screens.len(), SCREEN_COUNT);
        assert_eq!(restored.screens[0], harness.state().screens[0]);
        assert!(restored.screens[1].panels.is_empty());
    }

    fn right_click(harness: &mut Harness<'_, Console>, label: &str) {
        let pos = harness.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).rect().center();
        harness.hover_at(pos);
        settle(harness);
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        }
        settle(harness);
    }

    fn tap(harness: &mut Harness<'_, Console>, label: &str) {
        harness.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
        settle(harness);
    }

    fn type_in(harness: &mut Harness<'_, Console>, text: &str) {
        if !harness.state().entry.as_ref().unwrap().keyboard {
            tap(harness, "Keyboard");
        }
        tap(harness, "Clear");
        for (i, word) in text.split(' ').enumerate() {
            if word == "thru" {
                tap(harness, "Key Thru");
                continue;
            }
            if i > 0 && harness.state().entry.as_ref().unwrap().letters {
                tap(harness, "Space");
            }
            for c in word.chars() {
                tap(harness, &format!("Key {}", c.to_ascii_uppercase()));
            }
        }
        tap(harness, "OK");
    }

    #[test]
    fn setup_changes_the_grid() {
        let mut harness = harness();
        layout(&mut harness);
        right_click(&mut harness, "Screen 1");
        tap(&mut harness, "Options");
        assert_eq!(harness.state().screen_options, Some(0));
        save(&mut harness, "09-screen-options");
        tap(&mut harness, "18x22");
        assert_eq!(harness.state().grid(), Grid::new(18, 22));
        assert_eq!(harness.state().screens[0].panels[2].area, Area { x: 11, y: 0, w: 11, h: 9 });
        tap(&mut harness, "Close");
        save(&mut harness, "10-grid-18x22");
        tap(&mut harness, "Screen 2");
        assert_eq!(harness.state().grid(), harness.state().settings.grid, "other screens keep their grid");
        tap(&mut harness, "Screen 1");
        right_click(&mut harness, "Screen 1");
        tap(&mut harness, "Options");
        tap(&mut harness, "8x12");
        tap(&mut harness, "Close");
        save(&mut harness, "11-grid-8x12");
        assert_eq!(harness.state().screens[0].panels.len(), 6);
    }

    #[test]
    fn panels_open_a_menu_on_long_press() {
        let mut harness = harness();
        layout(&mut harness);
        let pos = harness.get_by_label("Fixture sheet options").rect().center();
        harness.hover_at(pos);
        harness.run();
        harness.drag_at(pos);
        for _ in 0..8 {
            harness.step();
        }
        harness.drop_at(pos);
        harness.run();
        assert_eq!(harness.state().window_options, Some(2), "a long press opens the window's options");
        tap(&mut harness, "Close window");
        assert_eq!(harness.state().screens[0].panels.len(), 5);
        assert!(harness.state().screens[0].panels.iter().all(|p| p.view != View::Fixtures));
    }

    #[test]
    fn setup_groups_and_fixtures() {
        let mut harness = harness();
        tap(&mut harness, "Setup");
        tap(&mut harness, "Patch & Fixture Schedule");
        save(&mut harness, "12-setup-fixtures");
        tap(&mut harness, "+ New layer");
        type_in(&mut harness, "front");
        let group = harness.state().setup_group.unwrap();
        assert_eq!(harness.state().show.groups.last().unwrap().name, "Front");

        tap(&mut harness, "+ Add fixtures");
        tap(&mut harness, "LED wash · 8 ch");
        tap(&mut harness, "Quantity");
        type_in(&mut harness, "6");
        tap(&mut harness, "First ID");
        type_in(&mut harness, "8");
        tap(&mut harness, "Add");
        assert!(harness.state().adding.as_ref().unwrap().error.as_ref().unwrap().contains("ID 8"));
        tap(&mut harness, "First ID");
        type_in(&mut harness, "31");
        tap(&mut harness, "First address");
        type_in(&mut harness, "2.1");
        save(&mut harness, "13-add-fixtures");
        tap(&mut harness, "Add");
        assert!(harness.state().adding.is_none());
        let show = &harness.state().show;
        let ids: Vec<u32> = show.group_fixtures(group).map(|f| f.id).collect();
        assert_eq!(ids, vec![31, 32, 33, 34, 35, 36]);
        assert_eq!(show.fixture(32).unwrap().patch, Some(Patch::new(2, 9)));
        assert_eq!(show.fixture(36).unwrap().kind, Kind::Wash);
        save(&mut harness, "14-group");

        tap(&mut harness, "Fixture 33 address");
        type_in(&mut harness, "2.9");
        assert!(harness.state().entry.as_ref().unwrap().error.as_ref().unwrap().contains("fixture 32"));
        type_in(&mut harness, "3.1");
        assert_eq!(harness.state().show.fixture(33).unwrap().patch, Some(Patch::new(3, 1)));

        tap(&mut harness, "Fixture 34 ID");
        type_in(&mut harness, "140");
        assert!(harness.state().show.fixture(140).is_some());

        tap(&mut harness, "Fixture 140 remove");
        assert!(harness.state().show.fixture(140).is_some());
        tap(&mut harness, "Fixture 140 remove");
        assert!(harness.state().show.fixture(140).is_none());
    }

    #[test]
    fn setup_output_routes_universes() {
        let mut harness = harness();
        harness.state_mut().show.set_fixture_patch(21, Some(Patch::new(4, 1))).unwrap();
        tap(&mut harness, "Setup");
        tap(&mut harness, "Output Configuration");
        tap(&mut harness, "Add them");
        let universes: Vec<u16> = harness.state().settings.output.routes.iter().map(|r| r.universe).collect();
        assert_eq!(universes, vec![1, 4]);
        tap(&mut harness, "+ Add universe");
        assert_eq!(harness.state().settings.output.routes[2].universe, 2);

        tap(&mut harness, "Universe 2 protocol");
        assert_eq!(harness.state().settings.output.routes[2].protocol, Protocol::Sacn);
        tap(&mut harness, "Universe 2 destination");
        type_in(&mut harness, "10.0.0.300");
        assert!(harness.state().entry.as_ref().unwrap().error.is_some());
        type_in(&mut harness, "10.0.0.30");
        assert_eq!(harness.state().settings.output.routes[2].destination, Some("10.0.0.30".parse().unwrap()));

        tap(&mut harness, "Universe 4");
        type_in(&mut harness, "1");
        assert!(harness.state().entry.is_some(), "universe 1 is taken");
        type_in(&mut harness, "12");
        assert_eq!(harness.state().settings.output.routes[1].universe, 12);

        tap(&mut harness, "Universe 12 interface");
        assert!(harness.state().adapter_picker.is_some());
        save(&mut harness, "15-adapters");
        tap(&mut harness, "No adapter");
        assert_eq!(harness.state().settings.output.routes[1].adapter, None);

        let device = |port: &str, name: &str, dmx: bool| UsbDevice { port: port.into(), name: name.into(), serial: Some(format!("S{port}")), dmx };
        let fakes = vec![device("COM4", "DMX USB PRO", true), device("COM9", "Arduino Uno", false)];
        harness.state_mut().usb_devices = fakes.clone();
        assert_eq!(harness.state().settings.output.routes[2].protocol, Protocol::Sacn);
        tap(&mut harness, "Universe 2 protocol");
        let route = &harness.state().settings.output.routes[2];
        assert_eq!(route.protocol, Protocol::UsbDmx);
        assert_eq!(route.usb.as_ref().map(|d| d.port.as_str()), Some("COM4"));
        assert!(harness.query_by_label("Universe 2 destination").is_none());
        save(&mut harness, "16-output");

        tap(&mut harness, "Universe 2 interface");
        assert!(harness.state().usb_picker.is_some());
        harness.state_mut().usb_devices = fakes;
        harness.run();
        save(&mut harness, "17-usb-picker");
        tap(&mut harness, "COM9");
        assert_eq!(harness.state().settings.output.routes[2].usb.as_ref().map(|d| d.port.as_str()), Some("COM9"));
        tap(&mut harness, "Universe 2 protocol");
        assert_eq!(harness.state().settings.output.routes[2].protocol, Protocol::ArtNet);

        let mut storage = Memory::default();
        eframe::App::save(harness.state_mut(), &mut storage);
        let restored = Console::new(Some(&storage));
        assert_eq!(restored.settings, harness.state().settings);
        assert_eq!(restored.show.fixture(21).unwrap().patch, Some(Patch::new(4, 1)));
    }

    #[test]
    fn webserver_tab_edits_tablet_and_phone_layouts() {
        let mut harness = harness();
        layout(&mut harness);
        let console = harness.state().screens.clone();
        tap(&mut harness, "Setup");
        tap(&mut harness, "Webserver");
        assert!(harness.query_by_label("Tablet preview").is_some());
        save(&mut harness, "webserver");
        harness.get_all_by_label("6x3").last().expect("6x3").scroll_to_me();
        settle(&mut harness);
        tap(&mut harness, "6x3");
        assert_eq!(harness.state().show.devices.phone, Grid::new(6, 3));
        assert_eq!(harness.state().screens, console, "changing the phone grid leaves the console alone");
        tap(&mut harness, "Edit phone layout");
        assert_eq!(harness.state().device, crate::screens::Device::Phone);
        assert!(harness.state().screens[0].panels.is_empty());
        open(&mut harness, (0, 0), "Presets", "Dimmer");
        save(&mut harness, "edit-phone");
        tap(&mut harness, "Done");
        assert_eq!(harness.state().device, crate::screens::Device::Console);
        assert_eq!(harness.state().screens, console);
        let page = &harness.state().pages[&1];
        assert_eq!(page.phone[0].panels[0].view, View::Pool(Attribute::Dimmer));
        assert_eq!(page.tablet[0].panels.len(), console[0].panels.len(), "the tablet starts from the console layout");
        save(&mut harness, "webserver-after");
    }

    #[test]
    fn attribute_controls_in_bar_and_window() {
        let mut harness = harness();
        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Attributes");
        assert!(harness.state().attributes_open);
        tap(&mut harness, "Attribute Colour");
        assert_eq!(harness.state().controls_open, Some(super::controls::Feature::Colour));
        tap(&mut harness, "Colour wheel slot Blue");
        assert_eq!(harness.state().show.fixture(1).unwrap().channel(Channel::ColourWheel), 2.5 / 14.0);
        save(&mut harness, "controls-list-colour");
        tap(&mut harness, "RAW");
        assert!(harness.query_by_label("Color Wheel fader").is_some(), "RAW turns the colour controls into faders");
        save(&mut harness, "controls-raw-colour");
        tap(&mut harness, "RAW");
        tap(&mut harness, "Attribute Beam");
        tap(&mut harness, "Prism wheel slot 8-Facet");
        assert!(harness.state().show.fixture(2).unwrap().channel(Channel::Prism) > 0.75);
        save(&mut harness, "controls-list-beam");
        harness.state_mut().show.select(&[21]);
        tap(&mut harness, "Attribute Beam");
        tap(&mut harness, "Attribute Beam");
        assert!(harness.query_by_label("Prism wheel").is_none(), "a blinder has no beam wheels");
        tap(&mut harness, "Attribute Beam");
        tap(&mut harness, "Attributes");
        assert!(harness.state().controls_open.is_none());

        harness.state_mut().show.select(&[1, 2]);
        open(&mut harness, (0, 0), "System", "Attribute controls");
        tap(&mut harness, "Window Gobo");
        assert_eq!(harness.state().controls_open, Some(super::controls::Feature::Gobo));
        tap(&mut harness, "Gobo wheel slot Star");
        assert!(harness.state().show.fixture(1).unwrap().gobo > 0.1);
        save(&mut harness, "controls-window");
        tap(&mut harness, "Window Gobo");
        assert!(harness.state().controls_open.is_none());

        open(&mut harness, (8, 0), "Others", "Color picker");
        tap(&mut harness, "Swatch colour 9");
        assert_eq!(harness.state().show.fixture(2).unwrap().colour.rgb, egui::Color32::from_rgb(0, 0, 255));
        save(&mut harness, "colour-picker-window");
    }

    #[test]
    fn effects_select_run_and_merge() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        open(&mut harness, (0, 0), "Pools", "Effects");
        {
            let show = &mut harness.state_mut().show;
            show.select(&[1, 2]);
            show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
            show.effect_mut(DRAFT).unwrap().scope = Scope::Selective;
            show.store_effect(DRAFT, 1);
            show.select(&[]);
        }
        tap(&mut harness, "Effect 1");
        assert_eq!(harness.state().show.selection, vec![1, 2], "the first tap selects its fixtures");
        harness.run_steps(3);
        tap(&mut harness, "Effect 1");
        assert!(harness.state().show.effect(1).unwrap().running());
        save(&mut harness, "effect-running-badge");
        tap(&mut harness, "Command");
        tap(&mut harness, "Off");
        tap(&mut harness, "Effect 1");
        assert!(!harness.state().show.effect(1).unwrap().running(), "Off stops it");
        tap(&mut harness, "Command");
        harness.state_mut().show.select(&[5]);
        harness.run_steps(3);
        tap(&mut harness, "Effect 1");
        assert!(!harness.state().show.effect(1).unwrap().running(), "another selection switches to the effect's own first");
        assert_eq!(harness.state().show.selection, vec![1, 2]);

        harness.state_mut().show.select(&[3]);
        harness.state_mut().show.new_draft(crate::effects::Target::Position);
        harness.state_mut().effect_edit = Some(DRAFT);
        tap(&mut harness, "Command");
        tap(&mut harness, "Store");
        tap(&mut harness, "Effect 1");
        assert_eq!(harness.state().effect_store_choice, Some(1));
        tap(&mut harness, "Merge");
        let effect = harness.state().show.effect(1).unwrap();
        assert_eq!(effect.layers.len(), 2);
        assert!(effect.fixtures.contains(&3));
        assert_eq!(effect.layers[1].speed.from, 3.0, "pan/tilt effects start at 3 bpm");
    }

    #[test]
    fn imported_fixtures_show_modules_in_the_sheet() {
        let mut harness = harness();
        let bar = crate::library::FixtureType::read(crate::library::tests::BAR.as_bytes()).unwrap();
        harness.state_mut().show.import_type(bar);
        tap(&mut harness, "Setup");
        tap(&mut harness, "Patch & Fixture Schedule");
        tap(&mut harness, "+ Add fixtures");
        tap(&mut harness, "Type Test Bar 3 Cells");
        save(&mut harness, "add-imported");
        tap(&mut harness, "Add");
        let state = harness.state();
        let added = state.show.fixtures.iter().filter(|f| f.typed.is_some()).count();
        assert_eq!(added, 3, "the fixture and its two modules");
        let first = state.show.fixtures.iter().find(|f| f.typed.as_ref().is_some_and(|t| t.parent.is_none())).unwrap().id;
        assert!(state.show.fixture(crate::show::module_id(first, 2)).is_some());
        tap(&mut harness, "Setup");
        open(&mut harness, (0, 0), "Sheets", "Fixture sheet");
        harness.state_mut().screens[0].panels[0].area = Area { x: 0, y: 0, w: 16, h: 8 };
        harness.state_mut().show.fixtures.retain(|f| f.id < 9 || f.typed.is_some());
        harness.state_mut().show.select(&[1]);
        harness.state_mut().show.set_dimmer(0.5);
        harness.run();
        save(&mut harness, "sheet-modules");
        assert!(harness.query_by_label(&format!("{first}.2")).is_some());
    }

    #[test]
    fn empty_store_makes_a_cue_and_headers_open_options() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        harness.state_mut().show.select(&[]);
        tap(&mut harness, "Fader screen 1");
        save(&mut harness, "faders-empty");
        tap(&mut harness, "Command");
        tap(&mut harness, "Store");
        tap(&mut harness, "Fader 1.2 key 1");
        let Assignment::Sequence(id) = harness.state().executor(1, 2).assignment else { panic!("no sequence") };
        let sequence = &harness.state().show.sequences[&id];
        assert_eq!(sequence.cues.len(), 1);
        assert!(sequence.cues[0].values.is_empty(), "the cue is empty");
        tap(&mut harness, "Command");
        tap(&mut harness, "Exec 1.2 header");
        assert_eq!(harness.state().exec_editor.map(|e| e.tab), Some(super::executors::ExecTab::Actions));
        tap(&mut harness, "Close");
        let header = harness.get_by_label("Exec 1.2 header").rect().center();
        harness.hover_at(header);
        harness.run();
        harness.event(egui::Event::PointerButton { pos: header, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
        harness.event(egui::Event::PointerButton { pos: header, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
        harness.run();
        assert_eq!(harness.state().exec_editor.map(|e| e.tab), Some(super::executors::ExecTab::Cues), "right click opens the cue list");
        tap(&mut harness, "Close");
        save(&mut harness, "faders-one-cue");

        harness.state_mut().fader_screens.push(crate::screens::FaderScreen::buttons());
        harness.state_mut().main = super::Main::Bank(1);
        let first = crate::screens::first_index(&harness.state().fader_screens, 1);
        harness.state_mut().function = Some(Function::Assign);
        harness.state_mut().function_source = Some((crate::screens::PoolKind::Sequences, id as u16));
        harness.run();
        save(&mut harness, "buttons-empty");
        tap(&mut harness, &format!("Button 1.{first}"));
        assert_eq!(harness.state().executor(1, first).assignment, Assignment::Sequence(id));
        let button = harness.get_by_label(&format!("Button 1.{first}")).rect();
        click(&mut harness, pos2(button.center().x, button.top() + 6.0));
        assert_eq!(harness.state().exec_editor.map(|e| e.tab), Some(super::executors::ExecTab::Actions), "the top opens the options");
        tap(&mut harness, "Close");
        harness.run_steps(3);
        click(&mut harness, button.center());
        assert_eq!(harness.state().exec_editor.map(|e| e.tab), Some(super::executors::ExecTab::Cues), "the middle opens the cues");
        tap(&mut harness, "Close");
        tap(&mut harness, &format!("Button 1.{first} action"));
        assert!(harness.state().exec_state(1, first).shown(), "Go runs it");
        save(&mut harness, "buttons-sequence");
    }

    #[test]
    fn effects_and_universal_presets_from_pools() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        open(&mut harness, (0, 0), "Pools", "Effects");
        open(&mut harness, (0, 2), "Presets", "Dimmer");
        {
            let show = &mut harness.state_mut().show;
            show.select(&[1, 2]);
            show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
            show.effect_mut(DRAFT).unwrap().scope = Scope::Universal;
            show.store_effect(DRAFT, 1);
            show.select(&[]);
        }
        tap(&mut harness, "Effects");
        assert!(harness.state().effects_open);
        tap(&mut harness, "Effect 1");
        assert!(harness.state().effect_edit != Some(1), "a tap does not open the editor");
        assert!(!harness.state().show.effect(1).unwrap().running(), "without a selection a universal effect waits");
        harness.state_mut().show.select(&[3, 4]);
        tap(&mut harness, "Effect 1");
        assert_eq!(harness.state().show.effect(1).unwrap().run.as_ref().unwrap().fixtures, vec![3, 4]);
        assert!(harness.state().show.programmer[&3].contains_key(&Channel::Dimmer), "running effects go into the programmer");
        tap(&mut harness, "Effects");

        harness.state_mut().show.select(&[]);
        tap(&mut harness, "Dimmer 9");
        assert!(!harness.state().show.pool(Attribute::Dimmer).presets.contains_key(&9), "tapping an empty preset does nothing");
        right_click(&mut harness, "Dimmer 9");
        assert!(harness.state().editing.as_ref().is_some_and(|e| e.draft.is_some()), "a preset made without a selection is universal");
        assert_eq!(harness.state().controls_open, Some(super::controls::Feature::Dimmer));
        let fader = harness.get_by_label("Dimmer fader").rect();
        click(&mut harness, pos2(fader.center().x, fader.top() + fader.height() * 0.3));
        save(&mut harness, "universal-preset-edit");
        tap(&mut harness, "Update");
        tap(&mut harness, "Update");
        let preset = harness.state().show.pool(Attribute::Dimmer).presets[&9].clone();
        assert!(preset.universal());
        let level = preset.common.as_ref().unwrap().dimmer.unwrap();
        assert!(level > 0.5, "{level}");
        assert!(preset.common.unwrap().colour.is_none(), "a dimmer preset keeps only dimmer values");
        harness.state_mut().show.select(&[11, 12, 21]);
        tap(&mut harness, "Dimmer 9");
        assert_eq!(harness.state().show.fixture(21).unwrap().dimmer, level, "any selected fixture can use a universal preset");
        assert_eq!(harness.state().show.preset_count(Attribute::Dimmer, 9), 3);
        save(&mut harness, "universal-preset-count");
    }

    fn type_line(harness: &mut Harness<'_, Console>, line: &str) {
        harness.state_mut().line = line.into();
        harness.state_mut().run();
        settle(harness);
    }

    #[test]
    fn locks_park_and_selection() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Dimmer");
        type_line(&mut harness, "Lock Preset 1.1");
        assert!(harness.state().show.locks.contains_key("preset1/1"));
        type_line(&mut harness, "Delete Preset 1.1");
        assert!(harness.state().message.is_err() && harness.state().show.pool(crate::show::Attribute::Dimmer).presets.contains_key(&1), "a locked preset stays");
        harness.run();
        save(&mut harness, "lock-slot");
        type_line(&mut harness, "Unlock Preset 1.1");
        assert!(harness.state().show.locks.is_empty());

        tap(&mut harness, "Command");
        tap(&mut harness, "Lock");
        assert_eq!(harness.state().function, Some(super::programmer::Function::Lock));
        tap(&mut harness, "Lock");
        assert_eq!(harness.state().function, Some(super::programmer::Function::Unlock), "twice is Unlock");
        assert_eq!(harness.state().line.trim(), "Unlock");
        tap(&mut harness, "Lock");
        assert_eq!(harness.state().function, Some(super::programmer::Function::LockPass), "three times is LockPass");
        tap(&mut harness, "Lock");
        assert_eq!(harness.state().function, None);
        tap(&mut harness, "Lock");
        tap(&mut harness, "Screen 2");
        assert!(harness.state().show.locks.contains_key("screen/1.2"), "Lock then a tap locks what was tapped");
        type_line(&mut harness, "Delete Screen 2");
        assert!(harness.state().message.is_err());
        type_line(&mut harness, "Unlock Screen 2");

        type_line(&mut harness, "LockPass Fx Thru");
        assert!(harness.state().entry.as_ref().is_some_and(|e| e.secret));
        harness.state_mut().entry.as_mut().unwrap().text = "abc".into();
        tap(&mut harness, "OK");
        assert_eq!(harness.state().show.locks.get("effects"), Some(&Some("abc".to_string())));
        type_line(&mut harness, "Unlock Fx");
        harness.state_mut().entry.as_mut().unwrap().text = "nope".into();
        tap(&mut harness, "OK");
        assert!(harness.state().show.locks.contains_key("effects"), "a wrong password keeps the lock");
        harness.state_mut().entry.as_mut().unwrap().text = "unlockmybuddy".into();
        tap(&mut harness, "OK");
        assert!(!harness.state().show.locks.contains_key("effects"), "the show password opens any lock");

        type_line(&mut harness, "Lock Global");
        harness.run();
        save(&mut harness, "lock-global");
        type_line(&mut harness, "Fixture 1 At 50");
        assert!(harness.state().message.is_err(), "only Unlock Global works");
        type_line(&mut harness, "Unlock Global");
        assert!(harness.state().show.locks.is_empty());

        harness.state_mut().show.clear_programmer();
        type_line(&mut harness, "Fixture 1 At 50");
        type_line(&mut harness, "Park Selection");
        type_line(&mut harness, "Fixture 1 At 100");
        let dimmer = |harness: &Harness<'_, Console>| harness.state().live(0.0).into_iter().find(|l| l.id == 1).unwrap().dimmer;
        assert!((dimmer(&harness) - 0.5).abs() < 1e-4, "a parked fixture keeps its output");
        harness.state_mut().master = 0.0;
        assert!((dimmer(&harness) - 0.5).abs() < 1e-4, "the master does not move it");
        harness.state_mut().master = 1.0;
        type_line(&mut harness, "Unpark 1");
        assert!((dimmer(&harness) - 1.0).abs() < 1e-4);

        harness.state_mut().line.clear();
        tap(&mut harness, "Fixture");
        tap(&mut harness, "Fixture");
        assert_eq!(harness.state().line.trim(), "Selection", "Fixture twice is Selection");
        harness.state_mut().show.select(&[2, 3]);
        type_line(&mut harness, "Selection At 30");
        assert!((harness.state().show.fixture(3).unwrap().dimmer - 0.3).abs() < 1e-4);
        harness.state_mut().store_view(1);
        type_line(&mut harness, "Delete Selection");
        let view = &harness.state().show.views[&1];
        assert!(!view.fixtures.contains_key(&2) && !view.fixtures.contains_key(&3));
    }

    #[test]
    fn views_wheel_numbers_and_next_fit() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        harness.state_mut().store_view(5);
        assert!(harness.state().show.views[&5].fixtures.is_empty(), "a view stored with nothing selected is empty");
        harness.state_mut().show.select(&[1, 2]);
        harness.state_mut().store_view(6);
        harness.state_mut().show.select(&[3]);
        harness.state_mut().store_view(6);
        assert_eq!(harness.state().show.views[&6].fixtures.len(), 2, "storing again does not add fixtures");
        type_line(&mut harness, "Assign Fixture 3 Thru 4 View 6");
        assert_eq!(harness.state().show.views[&6].fixtures.len(), 4);

        type_line(&mut harness, "Fixture 1 At 50");
        type_line(&mut harness, "Park 1");
        let text = serde_json::to_string(&harness.state().show).unwrap();
        let loaded: crate::show::Show = serde_json::from_str(&text).unwrap();
        assert!(loaded.parked.contains_key(&1), "parked fixtures are saved with the show");

        harness.state_mut().show.select(&[1, 2]);
        tap(&mut harness, "Wheels");
        right_click(&mut harness, "Wheel 1 value");
        assert!(matches!(harness.state().entry.as_ref().map(|e| e.field), Some(super::setup::Field::ChannelValue(_))), "right click opens the keypad");
        harness.state_mut().entry = None;
        harness.state_mut().current_view = Some(1);
        harness.state_mut().stage_shapes = vec![0];
        harness.state_mut().flat_tool = super::stage::FlatTool::Options;
        assert!(harness.state_mut().set_wheel_number(super::wheels::WheelTarget::Flat(2), "30").is_err(), "line width stops at 20");
        harness.state_mut().set_wheel_number(super::wheels::WheelTarget::Flat(2), "12").unwrap();
        assert_eq!(harness.state().show.views[&1].shapes[0].width, 12.0);

        let old = harness.state().show.fixture(21).unwrap().patch.unwrap();
        harness.state_mut().show.set_fixture_patch(21, Some(crate::show::Patch::new(3, 100))).unwrap();
        harness.state_mut().entry = Some(super::setup::Entry::numbers(super::setup::Field::FixturePatch(21), "Address", ""));
        harness.run();
        tap(&mut harness, "Next Fit");
        assert_eq!(harness.state().entry.as_ref().unwrap().text, format!("{}.{}", old.universe, old.address));
        save(&mut harness, "next-fit");
    }

    #[test]
    fn dmx_columns_defaults_and_clear_screen() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Sheets", "DMX sheet");
        harness.state_mut().screens[0].panels[0].area = Area { x: 0, y: 0, w: 16, h: 8 };
        harness.run();
        save(&mut harness, "dmx-20-columns");
        tap(&mut harness, "DMX sheet options");
        tap(&mut harness, "Columns");
        type_in(&mut harness, "16");
        assert_eq!(harness.state().screens[0].panels[0].columns, 16);
        tap(&mut harness, "Save to Default");
        save(&mut harness, "window-options-defaults");
        tap(&mut harness, "Close");
        assert_eq!(harness.state().show.window_defaults.get("DMX sheet"), Some(&(0, 16)));
        harness.state_mut().screens[0].panels.clear();
        open(&mut harness, (0, 0), "Sheets", "DMX sheet");
        assert_eq!(harness.state().screens[0].panels[0].columns, 16, "new windows take the saved default");
        let empty = cell(&harness, 12, 6);
        click(&mut harness, empty);
        save(&mut harness, "picker-clear-screen");
        tap(&mut harness, "Clear Screen");
        assert!(harness.state().screens[0].panels.is_empty());
        layout(&mut harness);
        type_line(&mut harness, "Delete Screen 1.1");
        assert!(harness.state().screens[0].panels.is_empty());
    }

    #[test]
    fn typed_object_commands_and_console() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Colour");
        type_line(&mut harness, "Label Preset 4.1 Deep White");
        assert_eq!(harness.state().show.pool(Attribute::Colour).presets[&1].name, "Deep White");
        type_line(&mut harness, "Copy Preset 4.2 At Preset 4.20 Thru 4.22");
        assert!((20..=22).all(|n| harness.state().show.pool(Attribute::Colour).presets.contains_key(&n)));
        type_line(&mut harness, "Copy Preset 4.3 At Preset 4.20");
        assert!(harness.state().copy_plan.is_some(), "a taken place asks what to do");
        save(&mut harness, "copy-conflict");
        tap(&mut harness, "Overwrite");
        assert_eq!(harness.state().show.pool(Attribute::Colour).presets[&20].name, harness.state().show.pool(Attribute::Colour).presets[&3].name);
        type_line(&mut harness, "Delete Preset 4.20 Thru");
        assert!(!harness.state().show.pool(Attribute::Colour).presets.contains_key(&21));
        assert!(harness.state().show.pool(Attribute::Colour).presets.contains_key(&2));
        type_line(&mut harness, "Delete Preset 1 Thru");
        assert!(harness.state().show.pool(Attribute::Dimmer).presets.is_empty());
        type_line(&mut harness, "Fixture 1 Att 4.1 At 100/0/0");
        assert_eq!(harness.state().show.fixture(1).unwrap().colour.rgb, egui::Color32::from_rgb(255, 0, 0));
        type_line(&mut harness, "Fixture Thru Att 1.1 At 40");
        assert!(harness.state().show.fixtures.iter().all(|f| (f.dimmer - 0.4).abs() < 0.01));
        {
            let show = &mut harness.state_mut().show;
            show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
            show.store_effect(DRAFT, 2);
        }
        type_line(&mut harness, "Edit Fx 2.1 Form 2 /phase=0..360 /speed=30");
        let layer = harness.state().show.effect(2).unwrap().layers[0].clone();
        assert_eq!((layer.form, layer.phase.from, layer.phase.to, layer.speed.from), (crate::effects::Form::SawUp, 0.0, 360.0, 30.0));
        type_line(&mut harness, "Fixture 1 Thru 2 Fx 2");
        assert!(harness.state().show.effect(2).unwrap().running());

        let tab = |harness: &mut Harness<'_, Console>| {
            harness.key_press(egui::Key::Tab);
            harness.step();
        };
        tab(&mut harness);
        tab(&mut harness);
        assert!(harness.state().console_open, "Tab twice opens the console");
        harness.run_steps(2);
        assert!(harness.state().log.iter().any(|l| l.text == "> Label Preset 4.1 Deep White"));
        assert!(harness.state().log.iter().any(|l| l.text.starts_with("Copied")));
        save(&mut harness, "console");
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        assert!(!harness.state().console_open, "Esc closes it");
        tap(&mut harness, "Console");
        assert!(harness.state().console_open);
    }

    #[test]
    fn close_up_3d_fixture() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Others", "Stage view");
        harness.state_mut().screens[0].panels[0].area = Area { x: 0, y: 0, w: 16, h: 8 };
        harness.state_mut().show.select(&[1]);
        harness.state_mut().show.set_dimmer(1.0);
        let spot = harness.state().live(0.0).into_iter().find(|l| l.id == 1).unwrap();
        let position = super::stage3d::fixture_position(&spot);
        let view = &mut harness.state_mut().view3d;
        view.target = position;
        view.distance = 4.0;
        view.pitch = 0.35;
        harness.run_steps(3);
        save(&mut harness, "3d-close-up");
    }

    #[test]
    fn edited_selection_starts_fresh() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        type_line(&mut harness, "Fixture 1 Thru 4 At 50");
        harness.state_mut().show.toggle(11);
        assert_eq!(harness.state().show.selection, vec![11], "after changing values the next pick starts a new selection");
        harness.state_mut().show.toggle(12);
        assert_eq!(harness.state().show.selection, vec![11, 12], "until values change again picks add up");
        assert!(harness.state().show.programmer.contains_key(&1), "the values stay in the programmer");
    }

    #[test]
    fn world_edit_moves_rotates_and_aligns() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Others", "Stage view");
        harness.state_mut().show.select(&[1, 2, 3]);
        tap(&mut harness, "Stage edit");
        assert!(harness.state().world_edit && harness.state().wheels_open);
        save(&mut harness, "world-edit");
        let start_y = harness.state().show.fixture(2).unwrap().place.offset[1];
        harness.state_mut().turn_wheel(super::wheels::WheelTarget::World(1), 10.0);
        assert!((harness.state().show.fixture(2).unwrap().place.offset[1] - start_y - 0.5).abs() < 1e-4, "Y moves half a metre");
        let original: Vec<crate::show::Place> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place).collect();
        for fixture in harness.state_mut().show.fixtures.iter_mut().filter(|f| [1, 2, 3].contains(&f.id)) {
            fixture.place.rotation = [0.0, 35.0, 10.0];
        }
        harness.state_mut().turn_wheel(super::wheels::WheelTarget::World(0), 4.0);
        for axis in 0..3 {
            harness.state_mut().set_wheel_number(super::wheels::WheelTarget::World(axis), "0").unwrap();
        }
        for id in [1, 2, 3] {
            let place = harness.state().show.fixture(id).unwrap().place;
            assert_eq!(place.offset, [0.0; 3], "typing 0 on the local axes puts the fixture at 0, 0, 0");
            assert_eq!(place.rotation, [0.0, 35.0, 10.0], "typing a position keeps the rotation");
        }
        for (id, place) in [1, 2, 3].iter().zip(&original) {
            harness.state_mut().show.fixtures.iter_mut().find(|f| f.id == *id).unwrap().place = *place;
        }
        tap(&mut harness, "ROTATE");
        tap(&mut harness, "Axis");
        assert_eq!(harness.state().world_axis, super::stage3d::Axis::Group);
        harness.state_mut().turn_wheel(super::wheels::WheelTarget::World(1), 90.0);
        let first = harness.state().show.fixture(1).unwrap().place;
        assert_eq!(first.rotation[1], 90.0);
        assert!(first.offset[0].abs() > 0.1, "group rotation swings the fixtures around their centre");
        let before: Vec<crate::show::Place> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place).collect();
        tap(&mut harness, "Align");
        tap(&mut harness, "ALIGN >");
        assert_eq!(harness.state().show.fixture(1).unwrap().place, before[0], "align keeps the moved positions");
        harness.state_mut().turn_wheel(super::wheels::WheelTarget::World(2), 20.0);
        let z: Vec<f32> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place.offset[2]).collect();
        let dz: Vec<f32> = (0..3).map(|i| z[i] - before[0].offset[2]).collect();
        assert!((dz[0]).abs() < 1e-4 && (dz[1] - 0.5).abs() < 1e-4 && (dz[2] - 1.0).abs() < 1e-4, "the spread grows from the first fixture: {dz:?}");
        let x: Vec<f32> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place.offset[0]).collect();
        assert!((0..3).all(|i| (x[i] - before[i].offset[0]).abs() < 1e-4), "other axes stay where they were");
        harness.state_mut().turn_wheel(super::wheels::WheelTarget::World(2), -20.0);
        let z: Vec<f32> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place.offset[2]).collect();
        assert!(z.iter().all(|v| (v - before[0].offset[2]).abs() < 1e-4), "a spread of 0 stacks them on that axis: {z:?}");
        tap(&mut harness, "Align");
        tap(&mut harness, "ALIGN <");
        let z: Vec<f32> = [1, 2, 3].iter().map(|id| harness.state().show.fixture(*id).unwrap().place.offset[2]).collect();
        assert!((0..3).all(|i| (z[i] - before[i].offset[2]).abs() < 1e-4), "another align starts again from the same positions");
        harness.run();
        save(&mut harness, "world-align");
    }

    #[test]
    fn effect_editor_window_and_relative_effects() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        {
            let show = &mut harness.state_mut().show;
            show.select(&[1]);
            show.set_dimmer(0.2);
            show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
            show.store_effect(DRAFT, 4);
        }
        open(&mut harness, (0, 0), "Others", "Effect editor");
        open(&mut harness, (8, 0), "Pools", "Effects");
        right_click(&mut harness, "Effect 4");
        assert_eq!(harness.state().effect_edit, Some(4));
        save(&mut harness, "effect-editor-window");
        tap(&mut harness, "Relative");
        assert!(harness.state().show.effect(4).unwrap().relative);
        assert_eq!(harness.state().show.effect(4).unwrap().layers[0].relative, Some(true), "the selector belongs to the attribute");
        let show = &mut harness.state_mut().show;
        let layer = &mut show.effect_mut(4).unwrap().layers[0];
        layer.high = crate::effects::Range::single(0.0);
        layer.low = crate::effects::Range::single(0.0);
        show.start_effect_on(4, vec![1], 0.0).unwrap();
        let level = show.live(5.0).into_iter().find(|l| l.id == 1).unwrap().dimmer;
        assert!((level - 0.2).abs() < 0.01, "a relative effect in the middle leaves the programmer level: {level}");
        show.effect_mut(4).unwrap().set_layer_mode(0, None, Some(false), None);
        let level = show.live(5.0).into_iter().find(|l| l.id == 1).unwrap().dimmer;
        assert!((level - 0.5).abs() < 0.01, "an absolute effect goes to its own value: {level}");
        layer_phase_glides();
    }

    fn layer_phase_glides() {
        let mut effect = crate::effects::Effect::new(1, crate::effects::Target::Channel(Channel::Dimmer), vec![1]);
        effect.run = Some(crate::effects::Run { fixtures: vec![1], started: 0.0, released: None, trick: Default::default() });
        let layer = effect.layers[0].clone();
        let params = layer.params(0, 1);
        let before = effect.degrees(&layer, &params, 0, 1.0);
        let mut moved = params;
        moved.phase = 180.0;
        let after = effect.degrees(&layer, &moved, 0, 1.01);
        let jump = ((after - before + 540.0).rem_euclid(360.0) - 180.0).abs();
        assert!(jump < 20.0, "a new phase glides instead of jumping ({jump})");
        let settled = effect.degrees(&layer, &moved, 0, 3.0);
        let expected = (360.0 * 3.0 - 180.0f32).rem_euclid(360.0);
        assert!((settled - expected).abs() < 1.0, "{settled} vs {expected}");
    }

    #[test]
    fn copy_and_close_windows_and_new_layout() {
        let mut harness = harness();
        layout(&mut harness);
        tap(&mut harness, "Command");
        save(&mut harness, "command-layout");
        tap(&mut harness, "Copy");
        assert_eq!(harness.state().line, "Copy", "function keys write their word");
        tap(&mut harness, "Screen 1");
        tap(&mut harness, "Screen 3");
        assert_eq!(harness.state().screens[2], harness.state().screens[0], "copy pastes on the next tap");
        assert!(harness.state().line.is_empty() && harness.state().function.is_none());
        tap(&mut harness, "Screen 1");
        harness.state_mut().executor_mut_for_test(1, 1);
        tap(&mut harness, "Fader screen 1");
        tap(&mut harness, "Move");
        tap(&mut harness, "Fader 1.1 key 1");
        tap(&mut harness, "Fader 1.3 key 1");
        assert_ne!(harness.state().executor(1, 3).assignment, crate::playback::Assignment::Empty, "move takes the executor over");
        assert_eq!(harness.state().executor(1, 1).assignment, crate::playback::Assignment::Empty);
        tap(&mut harness, "Command");
        tap(&mut harness, "Screen 1");

        let count = harness.state().screens[0].panels.len();
        tap(&mut harness, "Fixture sheet options");
        tap(&mut harness, "Close window");
        assert_eq!(harness.state().screens[0].panels.len(), count - 1);
        harness.state_mut().screens[0].panels.clear();
        open(&mut harness, (0, 0), "System", "Command");
        harness.state_mut().screens[0].panels[0].area = Area { x: 0, y: 0, w: 6, h: 8 };
        open(&mut harness, (6, 0), "System", "Wheels");
        harness.state_mut().screens[0].panels[1].area = Area { x: 6, y: 0, w: 10, h: 4 };
        harness.run();
        save(&mut harness, "system-windows");
        let picker_at = cell(&harness, 6, 6);
        click(&mut harness, picker_at);
        tap(&mut harness, "Category System");
        save(&mut harness, "picker-system");
    }

    #[test]
    fn displays_keep_their_screens_in_the_pool() {
        let mut harness = harness();
        tap(&mut harness, "Display");
        assert!(harness.state().displays_open);
        assert!(harness.query_by_label("Main Display").is_some());
        harness.state_mut().add_display();
        harness.run();
        let display = harness.state().displays[0].clone();
        assert_eq!((display.name.as_str(), display.first), ("Display 2", 10), "Display 2 shows 1.10 to 1.19");
        assert_eq!(display.screens(), 9..19);
        assert!(harness.state().screens.len() >= 19);

        type_line(&mut harness, "Label Screen 1.1 Front");
        type_line(&mut harness, "Copy Screen 1.1 At Screen 1.12");
        assert_eq!(harness.state().screens[11].name.as_deref(), Some("Front"), "{:?}", harness.state().message);
        type_line(&mut harness, "Move Screen 1.12 At 1.15");
        assert_eq!(harness.state().screens[14].name.as_deref(), Some("Front"));
        assert_eq!(harness.state().screens[11].name, None);

        harness.state_mut().displays.clear();
        harness.run();
        assert_eq!(harness.state().screens[14].name.as_deref(), Some("Front"), "a closed display leaves its screens in the pool");
        harness.state_mut().add_display();
        assert_eq!(harness.state().displays[0].first, 10, "a new display takes the first free block");

        type_line(&mut harness, "Delete Screen 1.15");
        assert!(harness.state().screens[14].panels.is_empty());
        type_line(&mut harness, "Copy Screen 1.1 At 1.1000");
        assert!(harness.state().message.is_err(), "screens stop at 1.999");
    }

    #[test]
    fn screen_styles() {
        let mut harness = harness();
        type_line(&mut harness, "Style Screen 1.2");
        assert_eq!(harness.state().style_editor, Some(super::history::StyleTarget::Screen(1, 1)));
        harness.state_mut().style_editor = None;
        harness.state_mut().screens[1].style = Some(crate::show::Drawing { lines: vec![crate::show::Line { colour: [255, 64, 64], width: 7.0, points: vec![(0.1, 0.1), (0.9, 0.9)] }] });
        harness.run();
        save(&mut harness, "screen-style");
        type_line(&mut harness, "Delete Style Screen 1.2");
        assert!(harness.state().screens[1].style.is_none());
        type_line(&mut harness, "Delete Style Screen 1.2");
        assert!(harness.state().message.is_err(), "nothing left to delete");

        harness.state_mut().screens[2].style = Some(crate::show::Drawing { lines: vec![crate::show::Line { colour: [255, 255, 255], width: 3.0, points: vec![(0.5, 0.5)] }] });
        harness.state_mut().function = Some(Function::DeleteStyle);
        tap(&mut harness, "Screen 3");
        assert!(harness.state().screens[2].style.is_none(), "Delete Style and a tap on the screen");
        assert_eq!(harness.state().current, 0, "the tap does not switch screens");
    }

    #[test]
    fn attributes_without_selection_store_universal() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        harness.state_mut().show.selection.clear();
        harness.state_mut().set_control(Channel::Dimmer, 0.4);
        assert_eq!(harness.state().show.universal.dimmer, Some(0.4), "the value waits in the programmer");
        assert_eq!(harness.state().control_value(Channel::Dimmer), Some(0.4));
        assert!(harness.state().show.fixtures.iter().all(|f| f.dimmer != 0.4), "no fixture changes");

        type_line(&mut harness, "Store Preset 1.20");
        let preset = &harness.state().show.pool(crate::show::Attribute::Dimmer).presets[&20];
        assert!(preset.universal() && preset.common.as_ref().and_then(|c| c.dimmer) == Some(0.4), "{:?}", harness.state().message);

        type_line(&mut harness, "Store Exec 1.4");
        let crate::playback::Assignment::Sequence(id) = harness.state().executor(1, 4).assignment else { panic!("no sequence") };
        let cue = &harness.state().show.sequences[&id].cues[0];
        assert_eq!(cue.common.as_ref().and_then(|c| c.dimmer), Some(0.4), "the cue is universal");
        let expanded = harness.state().show.expand_common(&harness.state().show.sequences[&id]);
        assert_eq!(expanded.cues[0].values.len(), harness.state().show.fixtures.iter().filter(|f| f.has(Channel::Dimmer)).count(), "it reaches every fixture with a dimmer");

        harness.state_mut().show.clear_programmer();
        assert!(harness.state().show.universal.is_empty());
    }

    #[test]
    fn executor_defaults_and_on_off() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        tap(&mut harness, "Fader screen 1");
        right_click(&mut harness, "Exec 1.2 header");
        tap(&mut harness, "Tab Priority");
        tap(&mut harness, "OTP");
        tap(&mut harness, "Save to Default");
        save(&mut harness, "exec-defaults");
        tap(&mut harness, "Close");
        assert_eq!(harness.state().show.exec_defaults.fader.as_ref().map(|e| e.priority), Some(crate::playback::Priority::Otp));
        harness.state_mut().show.select(&[1]);
        harness.state_mut().show.set_dimmer(1.0);
        tap(&mut harness, "Command");
        tap(&mut harness, "Store");
        tap(&mut harness, "Fader 1.4 key 1");
        assert_eq!(harness.state().executor(1, 4).priority, crate::playback::Priority::Otp, "new executors take the saved default");
        tap(&mut harness, "On");
        tap(&mut harness, "Fader 1.4 key 2");
        assert!(harness.state().exec_state(1, 4).active);
        type_line(&mut harness, "Off Exec 1.4");
        assert!(!harness.state().exec_state(1, 4).active);
    }

    #[test]
    fn pools_move_together_and_screens_have_names() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Presets", "Dimmer");
        open(&mut harness, (0, 2), "Presets", "Colour");
        let before: Vec<Area> = harness.state().screens[0].panels.iter().map(|p| p.area).collect();
        let from = cell(&harness, 9, 5);
        let to = cell(&harness, 0, 0);
        drag_between(&mut harness, from, to);
        assert!(harness.state().group_edit.is_some(), "dragging on empty space selects the pools it touches");
        let inside = harness.get_by_label("Selection").rect().center();
        let step = cell(&harness, 1, 1) - cell(&harness, 0, 0);
        drag_between(&mut harness, inside, inside + egui::vec2(step.x * 2.0, step.y * 2.0));
        save(&mut harness, "group-edit");
        assert_eq!(harness.state().screens[0].panels[0].area, Area { x: before[0].x + 2, y: before[0].y + 2, ..before[0] }, "the pools move while dragging");
        tap(&mut harness, "OK");
        let after: Vec<Area> = harness.state().screens[0].panels.iter().map(|p| p.area).collect();
        assert_eq!(after[0], Area { x: before[0].x + 2, y: before[0].y + 2, ..before[0] });
        assert!(harness.state().group_edit.is_none());
        let (from, to) = (cell(&harness, 9, 7), cell(&harness, 2, 2));
        drag_between(&mut harness, from, to);
        let corner = harness.get_by_label("Selection size").rect().center();
        drag_between(&mut harness, corner, corner + egui::vec2(step.x * 2.0, 0.0));
        assert!(harness.state().screens[0].panels[0].area.w > after[0].w, "the pools grow while resizing");
        tap(&mut harness, "Cancel");
        let cancelled: Vec<Area> = harness.state().screens[0].panels.iter().map(|p| p.area).collect();
        assert_eq!(cancelled, after, "cancel puts them back");

        assert!(harness.query_by_label("Screen 1").is_some());
        tap(&mut harness, "Command");
        tap(&mut harness, "Label");
        tap(&mut harness, "Screen 2");
        type_in(&mut harness, "warm");
        assert_eq!(harness.state().screens[1].name.as_deref(), Some("Warm"));
        assert_eq!(harness.state().bank_name(0), "Fader 1");
        save(&mut harness, "screen-names");
    }

    #[test]
    fn actions_run_their_commands() {
        let mut harness = harness();
        harness.state_mut().show.clear_programmer();
        open(&mut harness, (0, 0), "Pools", "Actions");
        tap(&mut harness, "Action 1");
        assert!(harness.state().show.actions.is_empty(), "a tap on an empty place does nothing");
        right_click(&mut harness, "Action 1");
        assert_eq!(harness.state().action_editor, Some(1));
        for line in ["Fixture 1 Thru 2", "At 60"] {
            harness.state_mut().action_line = line.into();
            tap(&mut harness, "Add");
        }
        save(&mut harness, "action-editor");
        tap(&mut harness, "Close");
        assert_eq!(harness.state().show.actions[&1].lines, vec!["Fixture 1 Thru 2".to_string(), "At 60".into()]);
        tap(&mut harness, "Action 1");
        assert!((harness.state().show.fixture(2).unwrap().dimmer - 0.6).abs() < 0.01, "the lines run one after the other");

        tap(&mut harness, "Command");
        tap(&mut harness, "Label");
        tap(&mut harness, "Action 1");
        assert!(harness.state().entry.as_ref().is_some_and(|e| e.keyboard), "the keyboard always shows");
        save(&mut harness, "entry-keyboard");
    }
}

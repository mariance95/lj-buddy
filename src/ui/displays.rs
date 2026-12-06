//! Extra displays: more windows of the console, each with its own block of screens.
//! Screens are a pool per page (1.1 to 1.999), so a display that closes takes none with it.

use std::ops::Range;

use egui::{Align2, Color32, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{Console, Drag, Main, Menu, SCREEN_COUNT, Target};
use crate::command::Number;
use crate::screens::{self, Display, SCREEN_MAX, Screen};
use crate::theme::{ACCENT, BG, DIM, ERROR, LINE, PANEL, PANEL2, PANEL3, TEXT, INK};

const TILE: f32 = 96.0;
const VISIBLE_TILES: f32 = 5.0;

/// What a display window keeps of its own while another one is drawn.
pub(super) struct DisplayState {
    current: usize,
    main: Main,
    grid_rect: Rect,
    drag: Option<Drag>,
    pool_drag: Option<(usize, u16, f32)>,
    band_start: Option<Pos2>,
}

impl DisplayState {
    fn new(current: usize) -> Self {
        Self { current, main: Main::Grid, grid_rect: Rect::NOTHING, drag: None, pool_drag: None, band_start: None }
    }
}

impl Console {
    fn swap_display(&mut self, state: &mut DisplayState) {
        std::mem::swap(&mut self.current, &mut state.current);
        std::mem::swap(&mut self.main, &mut state.main);
        std::mem::swap(&mut self.grid_rect, &mut state.grid_rect);
        std::mem::swap(&mut self.drag, &mut state.drag);
        std::mem::swap(&mut self.pool_drag, &mut state.pool_drag);
        std::mem::swap(&mut self.band_start, &mut state.band_start);
    }

    /// The screens the display being drawn shows, as indexes.
    pub(super) fn screen_range(&self) -> Range<usize> {
        match self.displays.iter().find(|d| d.id == self.display) {
            Some(display) => display.screens(),
            None => 0..SCREEN_COUNT,
        }
    }

    pub(super) fn display_name(&self, id: u32) -> String {
        self.displays.iter().find(|d| d.id == id).map_or_else(|| "Main Display".into(), |d| d.name.clone())
    }

    /// Every display needs its screens to exist on the page that is shown.
    pub(super) fn fit_screens(&mut self) {
        if self.device != screens::Device::Console {
            return;
        }
        let needed = self.displays.iter().map(|d| d.screens().end).max().unwrap_or(0);
        super::grow(&mut self.screens, needed);
        if let Main::Bank(bank) = self.main
            && bank >= self.fader_screens.len()
        {
            self.main = Main::Grid;
        }
    }

    /// The window that was pressed takes the menus and dialogs, unless one is already open.
    pub(super) fn take_focus(&mut self, ui: &Ui) {
        if self.focus_display != self.display && ui.input(|i| i.pointer.any_pressed()) && !self.modal_open() && self.menu.is_none() {
            self.focus_display = self.display;
        }
    }

    pub(super) fn screen_count(&self, page: u16) -> usize {
        if page == self.page { self.screens.len() } else { self.pages.get(&page).map_or(0, |p| p.screens_for(self.device).len()) }
    }

    pub(super) fn stored_screen(&self, page: u16, index: usize) -> Option<&Screen> {
        if page == self.page { self.screens.get(index) } else { self.pages.get(&page).and_then(|p| p.screens_for(self.device).get(index)) }
    }

    pub(super) fn stored_screen_mut(&mut self, page: u16, index: usize) -> &mut Screen {
        let device = self.device;
        let screens = if page == self.page { &mut self.screens } else { self.pages.entry(page).or_insert_with(|| screens::Page::new(page)).screens_for_mut(device) };
        super::grow(screens, index + 1);
        &mut screens[index]
    }

    pub(super) fn screen_locked_at(&self, page: u16, index: usize) -> bool {
        self.locked("screens") || self.locked(&format!("screen/{page}.{}", index + 1))
    }

    /// Screen x.y is page x, screen y; a single number is a screen of this page.
    fn screen_at(&self, number: Number) -> Result<(u16, usize), String> {
        let (page, n) = match number {
            (page, Some(n)) => (page as u16, n as usize),
            (n, None) => (self.page, n as usize),
        };
        if page == 0 || !(1..=SCREEN_MAX).contains(&n) {
            return Err(format!("Screens go from {page}.1 to {page}.{SCREEN_MAX}"));
        }
        Ok((page, n - 1))
    }

    pub(super) fn copy_screen(&mut self, from: Number, to: Number, moving: bool) -> Result<String, String> {
        let (from_page, from) = self.screen_at(from)?;
        let (to_page, to) = self.screen_at(to)?;
        let (source, target) = (format!("{from_page}.{}", from + 1), format!("{to_page}.{}", to + 1));
        if (from_page, from) == (to_page, to) {
            return Err(format!("Screen {source} is already there"));
        }
        if self.screen_locked_at(to_page, to) || (moving && self.screen_locked_at(from_page, from)) {
            return Err("A locked screen is in the way".into());
        }
        let copy = self.stored_screen(from_page, from).cloned().unwrap_or_default();
        self.checkpoint();
        *self.stored_screen_mut(to_page, to) = copy;
        if moving {
            *self.stored_screen_mut(from_page, from) = Screen::default();
        }
        self.drag = None;
        Ok(format!("Screen {source} {} to {target}", if moving { "moved" } else { "copied" }))
    }

    pub(super) fn label_screen(&mut self, number: Number, name: Option<String>) -> Result<String, String> {
        let (page, index) = self.screen_at(number)?;
        if self.screen_locked_at(page, index) {
            return Err(format!("Screen {page}.{} is locked", index + 1));
        }
        match name {
            Some(name) => {
                self.checkpoint();
                self.stored_screen_mut(page, index).name = Some(name.clone());
                Ok(format!("Screen {page}.{} is now \"{name}\"", index + 1))
            }
            None if page == self.page => {
                let current = self.screen_name(index);
                self.entry = Some(super::setup::Entry::letters(super::setup::Field::ScreenName(index), format!("Name for Screen {page}.{}", index + 1), current));
                Ok(format!("Name for Screen {page}.{}", index + 1))
            }
            None => Err(format!("Type the name too: Label Screen {page}.{} Name", index + 1)),
        }
    }

    pub(super) fn screen_style(&mut self, number: Number, open: bool) -> Result<String, String> {
        let (page, index) = self.screen_at(number)?;
        let name = format!("Screen {page}.{}", index + 1);
        if self.screen_locked_at(page, index) {
            return Err(format!("{name} is locked"));
        }
        if open {
            self.checkpoint();
            self.style_editor = Some(super::history::StyleTarget::Screen(page, index));
            return Ok(format!("Drawing the style of {name}"));
        }
        if self.stored_screen(page, index).is_none_or(|s| s.style.is_none()) {
            return Err(format!("{name} has no style"));
        }
        self.checkpoint();
        self.stored_screen_mut(page, index).style = None;
        Ok(format!("Style of {name} deleted"))
    }

    /// Style and Delete Style on a screen button. Returns false when it was not one of them.
    pub(super) fn screen_style_tap(&mut self, index: usize) -> bool {
        let number = (self.page as u32, Some(index as u32 + 1));
        let open = match self.function {
            Some(super::programmer::Function::Style) => true,
            Some(super::programmer::Function::DeleteStyle) => false,
            _ => return false,
        };
        self.function = None;
        self.message = self.screen_style(number, open);
        true
    }

    pub(super) fn display_button(&mut self, ui: &mut Ui, width: f32) {
        if cfg!(target_arch = "wasm32") || self.device != screens::Device::Console {
            self.displays_open = false;
            return;
        }
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        let on = self.displays_open;
        let (fill, ink) = if on { (ACCENT, BG()) } else { (PANEL2(), TEXT()) };
        let response = ui.add(egui::Button::new(RichText::new("Display").strong().size(14.0).color(ink)).fill(fill).min_size(vec2(width, width)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Display"));
        self.displays_button = response.rect;
        if response.clicked() {
            self.displays_open = !on;
            if self.displays_open {
                self.masters_open = false;
                self.groups_open = false;
            }
        }
    }

    fn display_tile(ui: &mut Ui, text: &str, enabled: bool, border: Color32, open: bool) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(vec2(TILE, TILE), if enabled { Sense::click() } else { Sense::hover() });
        let pressed = enabled && (response.hovered() || response.is_pointer_button_down_on());
        let painter = ui.painter();
        let fill = match (open, pressed) {
            (true, false) => ACCENT,
            (true, true) => ACCENT.gamma_multiply(0.8),
            (false, true) => PANEL3(),
            (false, false) => PANEL2(),
        };
        painter.rect(rect, crate::theme::round(8.0), fill, Stroke::new(if enabled { 1.0 } else { 2.0 }, border), StrokeKind::Inside);
        let ink = if open { INK } else if enabled { TEXT() } else { DIM() };
        let galley = painter.layout(text.to_string(), FontId::proportional(15.0), ink, TILE - 12.0);
        let at = rect.center() - galley.size() / 2.0;
        painter.galley(at, galley, TEXT());
        response
    }

    /// The list beside the Display button: Main Display, every display and +.
    pub(super) fn display_list(&mut self, ctx: &egui::Context) {
        if !self.displays_open {
            return;
        }
        let anchor = self.displays_button;
        let frame = egui::Frame::new().fill(PANEL()).stroke(Stroke::new(1.0, ACCENT)).corner_radius(crate::theme::round_u8(8)).inner_margin(egui::Margin::same(8));
        let gap = 6.0;
        egui::Area::new(Id::unique("display-list")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(pos2(anchor.left() - 6.0, anchor.top())).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.label(RichText::new("DISPLAYS").monospace().color(DIM()));
                let count = self.displays.len() as f32 + 2.0;
                let width = count.min(VISIBLE_TILES) * (TILE + gap) - gap;
                ui.set_min_width(width);
                egui::ScrollArea::horizontal().id_salt("display-tiles").max_width(width).min_scrolled_width(width).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        let main = Self::display_tile(ui, "Main Display", false, ACCENT, false);
                        main.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, "Main Display"));
                        for display in self.displays.clone() {
                            let response = Self::display_tile(ui, &display.name, true, if display.open { ACCENT } else { LINE() }, display.open);
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, display.name.clone()));
                            if self.long_press(ui, &response, Target::Display(display.id)) || response.secondary_clicked() {
                                self.menu = Some(Menu { target: Target::Display(display.id), anchor: response.rect });
                            }
                            if response.clicked() {
                                if self.long_pressed {
                                    self.long_pressed = false;
                                } else if let Some(shown) = self.displays.iter_mut().find(|d| d.id == display.id) {
                                    // Tapping a display opens or closes its window; it stays in the list.
                                    shown.open = !shown.open;
                                    self.message = Ok(format!("{} {}", display.name, if shown.open { "opened" } else { "closed" }));
                                }
                            }
                        }
                        let add = Self::display_tile(ui, "+", true, ACCENT, false);
                        add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add display"));
                        if add.clicked() {
                            self.add_display();
                        }
                    });
                });
            });
        });
    }

    pub(super) fn add_display(&mut self) {
        let Some(display) = Display::next(&self.displays) else {
            self.message = Err(format!("Every screen up to 1.{SCREEN_MAX} already has a display"));
            return;
        };
        let range = display.screens();
        self.message = Ok(format!("{} opened with Screens {}.{} to {}.{}", display.name, self.page, range.start + 1, self.page, range.end));
        self.displays.push(display);
        self.displays.sort_by_key(|d| d.first);
        self.fit_screens();
    }

    pub(super) fn display_menu_action(&mut self, id: u32, action: &str) {
        match action {
            "Rename" => {
                let name = self.display_name(id);
                self.entry = Some(super::setup::Entry::letters(super::setup::Field::DisplayName(id), format!("Name for {name}"), name));
            }
            "Delete" => self.display_delete = Some(id),
            _ => {}
        }
    }

    pub(super) fn rename_display(&mut self, id: u32, name: String) {
        if let Some(display) = self.displays.iter_mut().find(|d| d.id == id) {
            display.name = name;
        }
    }

    pub(super) fn display_delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.display_delete else { return };
        let Some(display) = self.displays.iter().find(|d| d.id == id).cloned() else {
            self.display_delete = None;
            return;
        };
        let range = display.screens();
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("display-delete")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(format!("Delete {}?", display.name)).size(18.0).strong());
            ui.add_space(6.0);
            ui.label(RichText::new("Its window closes.").size(15.0).color(ERROR));
            ui.label(
                RichText::new(format!("Screens {p}.{} to {p}.{} stay in the screens pool and come back with a new display.", range.start + 1, range.end, p = self.page)).color(DIM()),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let delete = ui.add(egui::Button::new(RichText::new("Delete").size(15.0).strong().color(TEXT())).fill(crate::theme::RED).min_size(vec2(140.0, 48.0)));
                delete.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Delete display"));
                if delete.clicked() {
                    choice = Some(true);
                }
                if ui.add(egui::Button::new(RichText::new("Cancel").size(15.0)).min_size(vec2(140.0, 48.0))).clicked() {
                    choice = Some(false);
                }
            });
        });
        let choice = choice.or(modal.should_close().then_some(false));
        match choice {
            Some(true) => {
                self.displays.retain(|d| d.id != id);
                self.display_states.remove(&id);
                if self.focus_display == id {
                    self.focus_display = 0;
                }
                self.display_delete = None;
                self.message = Ok(format!("{} deleted: its screens stay in the pool", display.name));
            }
            Some(false) => self.display_delete = None,
            None => {}
        }
    }

    /// Draws every extra display in its own window.
    pub(super) fn display_viewports(&mut self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") || self.device != screens::Device::Console {
            return;
        }
        for display in self.displays.clone().into_iter().filter(|d| d.open) {
            let builder = egui::ViewportBuilder::default().with_title(format!("LJ Buddy · {}", display.name)).with_inner_size([1280.0, 800.0]).with_min_inner_size([640.0, 400.0]);
            ctx.show_viewport_immediate(display_viewport(display.id), builder, |ui, _| self.display_frame(ui, &display));
        }
    }

    fn display_frame(&mut self, ui: &mut Ui, display: &Display) {
        if ui.input(|i| i.viewport().close_requested()) {
            // Closing the window only closes it: the display stays, to open again from Display.
            if let Some(shown) = self.displays.iter_mut().find(|d| d.id == display.id) {
                shown.open = false;
            }
            if self.focus_display == display.id {
                self.focus_display = 0;
            }
            self.message = Ok(format!("{} closed: open it again from Display", display.name));
            return;
        }
        let range = display.screens();
        let mut state = self.display_states.remove(&display.id).unwrap_or_else(|| DisplayState::new(range.start));
        if !range.contains(&state.current) {
            state.current = range.start;
        }
        self.swap_display(&mut state);
        self.display = display.id;
        self.fit_screens();
        self.take_focus(ui);
        if self.focus_display == display.id && ui.input(|i| !i.pointer.any_down() && !i.pointer.any_released()) {
            self.long_pressed = false;
        }
        self.console_frame(ui, false);
        self.display = 0;
        self.swap_display(&mut state);
        self.display_states.insert(display.id, state);
    }
}

pub(super) fn display_viewport(id: u32) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("lj-buddy-display", id))
}

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2,
    vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::command;
use crate::screens::{self, COLUMNS, ROWS, Screen, View};
use crate::show::{Attribute, Kind, POOL_SIZE, Show, TRUSSES, Value};
use crate::theme::{ACCENT, BG, DIM, ERROR, LINE, PANEL, PANEL2, PANEL3, TEXT};

const SCREEN_COUNT: usize = 9;
const HEADER: f32 = 22.0;
const SCREEN_BUTTON: f32 = 52.0;
const LONG_PRESS: f64 = 0.5;
const STORAGE_KEY: &str = "screens";

const KEYS: [[&str; 5]; 4] = [
    ["7", "8", "9", "Thru", "+"],
    ["4", "5", "6", "At", "-"],
    ["1", "2", "3", "Full", "Clear"],
    ["0", ".", "Fixture", "Out", "Enter"],
];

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
    Remove(usize),
    Apply(Attribute, u16),
    Store(Attribute, u16),
    Scroll(usize, i16),
}

struct ScreenMenu {
    screen: usize,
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
    grid: Rect,
    press: Option<(usize, f64)>,
    long_pressed: bool,
    menu: Option<ScreenMenu>,
    clipboard: Option<Screen>,
    moving: Option<usize>,
    sheet_anchor: Option<usize>,
    programmer_open: bool,
}

impl Console {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut screens: Vec<Screen> = storage.and_then(|s| eframe::get_value(s, STORAGE_KEY)).unwrap_or_default();
        screens.resize_with(SCREEN_COUNT, Screen::default);
        Self {
            show: Show::demo(),
            line: String::new(),
            message: Ok("Click an empty part of the screen to open a window".into()),
            focus_line: true,
            screens,
            current: 0,
            picker: None,
            drag: None,
            grid: Rect::NOTHING,
            press: None,
            long_pressed: false,
            menu: None,
            clipboard: None,
            moving: None,
            sheet_anchor: None,
            programmer_open: false,
        }
    }

    fn run(&mut self) {
        let input = std::mem::take(&mut self.line);
        self.message = match command::parse(&input) {
            Ok(parsed) => {
                let mut parts = Vec::new();
                if let Some(ids) = &parsed.selection {
                    parts.push(format!("{} selected", self.show.select(ids)));
                }
                if let Some(level) = parsed.level {
                    let changed = self.show.set_dimmer(level);
                    parts.push(format!("{changed} at {:.0}%", level * 100.0));
                }
                Ok(format!("{input}  →  {}", parts.join(", ")))
            }
            Err(error) => {
                self.line = input;
                Err(error.to_string())
            }
        };
    }

    fn press(&mut self, key: &str) {
        match key {
            "Enter" => self.run(),
            "Clear" if self.line.is_empty() => {
                self.show.selection.clear();
                self.message = Ok("Selection cleared".into());
            }
            "Clear" => self.line.clear(),
            "Full" | "Out" => {
                command::append(&mut self.line, key);
                self.run();
            }
            _ => command::append(&mut self.line, key),
        }
        self.focus_line = true;
    }

    fn select_screen(&mut self, index: usize) {
        if let Some(source) = self.moving.take() {
            if source != index {
                self.screens.swap(source, index);
                self.message = Ok(format!("Screen {} moved to Screen {}", source + 1, index + 1));
            }
        }
        self.current = index;
        self.drag = None;
    }

    fn screen_menu_action(&mut self, screen: usize, action: &str) {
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
            _ => {}
        }
        self.drag = None;
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("LJ").strong().size(18.0).color(ACCENT));
            ui.add_space(-6.0);
            ui.label(RichText::new("Buddy").strong().size(18.0));
            ui.add_space(20.0);
            for index in 0..SCREEN_COUNT {
                self.screen_button(ui, index);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("Show: {}", self.show.name)).monospace().color(DIM));
            });
        });
    }

    fn screen_button(&mut self, ui: &mut Ui, index: usize) {
        let (rect, response) = ui.allocate_exact_size(vec2(SCREEN_BUTTON, SCREEN_BUTTON), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Screen {}", index + 1)));

        let now = ui.input(|i| i.time);
        if response.is_pointer_button_down_on() {
            let started = match self.press {
                Some((pressed, at)) if pressed == index => at,
                _ => {
                    self.press = Some((index, now));
                    self.long_pressed = false;
                    now
                }
            };
            if now - started >= LONG_PRESS && !self.long_pressed {
                self.long_pressed = true;
                self.menu = Some(ScreenMenu { screen: index, anchor: rect });
            }
            ui.ctx().request_repaint();
        } else if self.press.is_some_and(|(pressed, _)| pressed == index) {
            self.press = None;
        }
        if response.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else {
                self.select_screen(index);
            }
        }

        let active = index == self.current;
        let painter = ui.painter();
        let border = if self.moving == Some(index) {
            Stroke::new(2.0, ERROR)
        } else if active {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::new(1.0, if response.hovered() { DIM } else { LINE })
        };
        painter.rect(rect, 6.0, if active { PANEL3 } else { PANEL2 }, border, StrokeKind::Inside);
        painter.text(rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, (index + 1).to_string(), FontId::monospace(11.0), if active { ACCENT } else { DIM });

        let preview = Rect::from_center_size(rect.center() + vec2(0.0, 7.0), vec2(SCREEN_BUTTON - 10.0, (SCREEN_BUTTON - 10.0) / 2.0));
        painter.rect_filled(preview, 2.0, BG);
        let cell = vec2(preview.width() / COLUMNS as f32, preview.height() / ROWS as f32);
        for panel in &self.screens[index].panels {
            let a = panel.area;
            let block = Rect::from_min_size(preview.min + vec2(a.x as f32 * cell.x, a.y as f32 * cell.y), vec2(a.w as f32 * cell.x, a.h as f32 * cell.y));
            painter.rect_filled(block.shrink(0.5), 1.0, view_colour(panel.view));
        }
    }

    fn screen_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = &self.menu else { return };
        let (screen, anchor) = (menu.screen, menu.anchor);
        let mut chosen = None;
        let area = egui::Area::new(Id::unique("screen-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor.left_bottom() + vec2(0.0, 6.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(120.0);
                    ui.label(RichText::new(format!("Screen {}", screen + 1)).monospace().color(DIM));
                    for action in ["Copy", "Paste", "Move", "Clear"] {
                        let enabled = action != "Paste" || self.clipboard.is_some();
                        let text = RichText::new(action).color(if action == "Clear" { ERROR } else { TEXT });
                        if ui.add_enabled(enabled, egui::Button::new(text).min_size(vec2(120.0, 28.0))).clicked() {
                            chosen = Some(action);
                        }
                    }
                });
            });
        if let Some(action) = chosen {
            self.screen_menu_action(screen, action);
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
        if ui.add(egui::Button::new(RichText::new("Setup").strong()).min_size(vec2(width, 52.0))).clicked() {
            self.message = Ok("Setup is empty for now".into());
        }
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let fill = if self.programmer_open { ACCENT } else { PANEL2 };
            let ink = if self.programmer_open { BG } else { TEXT };
            if ui.add(egui::Button::new(RichText::new("Command").strong().color(ink)).fill(fill).min_size(vec2(width, 52.0))).clicked() {
                self.programmer_open = true;
            }
        });
    }

    fn floating_programmer(&mut self, ctx: &egui::Context) {
        let mut open = self.programmer_open;
        egui::Window::new("Programmer")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .default_pos(ctx.content_rect().right_bottom() - vec2(470.0, 420.0))
            .show(ctx, |ui| {
                ui.set_width(340.0);
                self.programmer(ui);
            });
        self.programmer_open = open;
    }

    fn screen(&mut self, ui: &mut Ui) {
        let (area, background) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        self.grid = area;
        let cell = vec2(area.width() / COLUMNS as f32, area.height() / ROWS as f32);
        let cell_rect = |x: u8, y: u8, w: u8, h: u8| {
            Rect::from_min_size(area.min + vec2(x as f32 * cell.x, y as f32 * cell.y), vec2(w as f32 * cell.x, h as f32 * cell.y))
        };
        let cell_at = |pos: Pos2| -> (i16, i16) { (((pos.x - area.left()) / cell.x).floor() as i16, ((pos.y - area.top()) / cell.y).floor() as i16) };

        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, BG);
        for y in 0..ROWS {
            for x in 0..COLUMNS {
                painter.rect_stroke(cell_rect(x, y, 1, 1).shrink(2.0), 3.0, Stroke::new(1.0, Color32::from_gray(26)), StrokeKind::Inside);
            }
        }

        let mut actions = Vec::new();
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let hovered_pointer = ui.input(|i| i.pointer.hover_pos());

        if background.clicked()
            && self.picker.is_none()
            && let Some(pos) = pointer
        {
            let (x, y) = cell_at(pos);
            let screen = &self.screens[self.current];
            if (0..COLUMNS as i16).contains(&x) && (0..ROWS as i16).contains(&y) && screen.panel_at(x as u8, y as u8).is_none() {
                actions.push(Action::Open(x as u8, y as u8));
            }
        }

        let panels = self.screens[self.current].panels.clone();
        for (index, panel) in panels.iter().enumerate() {
            let a = panel.area;
            let rect = cell_rect(a.x, a.y, a.w, a.h).shrink(2.0);
            let id = Id::unique(("panel", self.current, index));
            let handle = match panel.view {
                View::Pool(attribute) => {
                    self.pool(ui, id, rect, cell, panel, attribute, &mut actions);
                    cell_rect(a.x, a.y, 1, 1).shrink(2.0)
                }
                view => {
                    self.window(ui, id, rect, view);
                    Rect::from_min_size(rect.min, vec2(rect.width(), HEADER))
                }
            };

            let grab = ui.interact(handle, id.with("grab"), Sense::click_and_drag());
            if grab.drag_started()
                && let Some(pos) = pointer
            {
                let (cx, cy) = cell_at(pos);
                self.drag = Some(Drag::Move { panel: index, grab: (cx - a.x as i16, cy - a.y as i16) });
            }
            grab.context_menu(|ui| {
                if ui.button("Remove window").clicked() {
                    actions.push(Action::Remove(index));
                    ui.close();
                }
            });
            if grab.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }

            let corner = Rect::from_min_size(rect.right_bottom() - vec2(12.0, 12.0), vec2(12.0, 12.0));
            let resize = ui.interact(corner, id.with("resize"), Sense::drag());
            let corner_colour = if resize.hovered() || resize.dragged() { ACCENT } else { DIM };
            for step in [4.0, 8.0] {
                ui.painter().line_segment(
                    [pos2(corner.right() - step, corner.bottom() - 2.0), pos2(corner.right() - 2.0, corner.bottom() - step)],
                    Stroke::new(1.5, corner_colour),
                );
            }
            if resize.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            }
            if resize.drag_started() {
                self.drag = Some(Drag::Resize { panel: index });
            }

            if let Some(pos) = hovered_pointer
                && rect.contains(pos)
                && matches!(panel.view, View::Pool(_))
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
                            screen.try_move(panel, x as u8, y as u8);
                        }
                    }
                    Drag::Resize { panel } => {
                        let a = screen.panels[panel].area;
                        let (w, h) = (cx - a.x as i16 + 1, cy - a.y as i16 + 1);
                        if w > 0 && h > 0 {
                            screen.try_resize(panel, w.min(COLUMNS as i16) as u8, h.min(ROWS as i16) as u8);
                        }
                    }
                }
            } else {
                self.drag = None;
            }
        }

        for action in actions {
            match action {
                Action::Open(x, y) => self.picker = Some(Picker { cell: (x, y), category: 0 }),
                Action::Remove(index) => {
                    self.screens[self.current].panels.remove(index);
                    self.drag = None;
                }
                Action::Apply(attribute, number) => {
                    let name = self.show.pool(attribute).presets[&number].name.clone();
                    let changed = self.show.apply(attribute, number).unwrap_or(0);
                    self.message = if changed > 0 {
                        Ok(format!("{} {number} \"{name}\" → {changed} fixtures", attribute.name()))
                    } else {
                        Err(format!("Select fixtures before using {} {number}", attribute.name()))
                    };
                }
                Action::Store(attribute, number) => {
                    self.message = if self.show.store(attribute, number) {
                        Ok(format!("Stored {} {number}", attribute.name()))
                    } else {
                        Err("Select fixtures, then click an empty preset to store it".into())
                    };
                }
                Action::Scroll(index, rows) => {
                    let panel = &mut self.screens[self.current].panels[index];
                    let max = max_scroll(panel.area.w, panel.area.h);
                    panel.scroll = (panel.scroll as i16 + rows).clamp(0, max as i16) as u16;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pool(&self, ui: &mut Ui, id: Id, rect: Rect, cell: Vec2, panel: &screens::Panel, attribute: Attribute, actions: &mut Vec<Action>) {
        let a = panel.area;
        let pool = self.show.pool(attribute);
        let painter = ui.painter();
        painter.rect(rect, 6.0, PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let first = panel.scroll as u32 * a.w as u32;
        let visible = a.w as u32 * a.h as u32;
        for k in 0..visible {
            let slot = Rect::from_min_size(rect.min + vec2((k % a.w as u32) as f32 * cell.x, (k / a.w as u32) as f32 * cell.y), cell).shrink(3.0);
            if k == 0 {
                painter.rect_filled(slot, 4.0, attribute.tint());
                painter.text(slot.left_top() + vec2(6.0, 5.0), Align2::LEFT_TOP, attribute.name(), FontId::proportional(13.0), Color32::BLACK);
                let last = (first + visible - 1).min(POOL_SIZE as u32);
                let range = format!("{}–{last}", first + 1);
                painter.text(slot.left_bottom() + vec2(6.0, -5.0), Align2::LEFT_BOTTOM, range, FontId::monospace(10.0), Color32::from_black_alpha(170));
                painter.text(slot.right_top() + vec2(-6.0, 5.0), Align2::RIGHT_TOP, pool.presets.len().to_string(), FontId::monospace(10.0), Color32::from_black_alpha(170));
                continue;
            }
            let number = first + k;
            if number > POOL_SIZE as u32 {
                continue;
            }
            let number = number as u16;
            let response = ui.interact(slot, id.with(("preset", number)), Sense::click());
            let hovered = response.hovered();
            match pool.presets.get(&number) {
                Some(preset) => {
                    painter.rect(slot, 4.0, if hovered { PANEL3 } else { PANEL2 }, Stroke::new(1.0, if hovered { ACCENT } else { LINE }), StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 4.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM);
                    match &preset.value {
                        Value::Colour(colour) => {
                            let swatch = Rect::from_min_max(slot.left_top() + vec2(6.0, 17.0), slot.right_bottom() - vec2(6.0, 22.0));
                            if swatch.height() > 4.0 {
                                painter.rect(swatch, 3.0, colour.rgb, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                            }
                        }
                        _ => {
                            painter.rect_filled(Rect::from_min_size(slot.min, vec2(slot.width(), 3.0)), CornerRadius::same(2), attribute.tint());
                        }
                    }
                    painter.text(slot.left_bottom() + vec2(5.0, -5.0), Align2::LEFT_BOTTOM, &preset.name, FontId::proportional(12.0), TEXT);
                    if response.clicked() {
                        actions.push(Action::Apply(attribute, number));
                    }
                }
                None => {
                    let stroke = Stroke::new(1.0, if hovered { ACCENT } else { Color32::from_gray(40) });
                    painter.rect(slot, 4.0, if hovered { PANEL2 } else { BG }, stroke, StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 4.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM.gamma_multiply(0.6));
                    if response.clicked() {
                        actions.push(Action::Store(attribute, number));
                    }
                }
            }
        }
    }

    fn window(&mut self, ui: &mut Ui, id: Id, rect: Rect, view: View) {
        let painter = ui.painter();
        painter.rect(rect, 6.0, PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER));
        painter.rect_filled(header, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, PANEL2);
        painter.text(header.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, view.name().to_uppercase(), FontId::monospace(10.0), DIM);
        let info = match view {
            View::Fixtures | View::Programmer => format!("{} selected", self.show.selection.len()),
            View::Stage => "top".into(),
            View::Pool(_) => String::new(),
        };
        painter.text(header.right_center() - vec2(18.0, 0.0), Align2::RIGHT_CENTER, info, FontId::monospace(10.0), ACCENT);
        let content = Rect::from_min_max(pos2(rect.left() + 8.0, header.bottom() + 6.0), rect.max - vec2(8.0, 14.0));
        ui.scope_builder(UiBuilder::new().id_salt(id).max_rect(content), |ui| {
            ui.set_clip_rect(content);
            match view {
                View::Fixtures => self.fixtures(ui),
                View::Stage => self.stage(ui),
                View::Programmer => self.programmer(ui),
                View::Pool(_) => {}
            }
        });
    }

    fn fixtures(&mut self, ui: &mut Ui) {
        let mut clicked = None;
        let mut started = None;
        let mut rows: Vec<(usize, Rect)> = Vec::new();
        ui.style_mut().interaction.selectable_labels = false;
        TableBuilder::new(ui)
            .striped(true)
            .sense(Sense::click_and_drag())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(36.0))
            .column(Column::initial(100.0).at_least(70.0))
            .column(Column::initial(100.0).at_least(70.0))
            .column(Column::initial(120.0).at_least(100.0))
            .column(Column::exact(46.0))
            .column(Column::exact(46.0))
            .column(Column::remainder().at_least(70.0))
            .header(20.0, |mut header| {
                for title in ["ID", "NAME", "TYPE", "DIM", "PAN", "TILT", "COLOUR"] {
                    header.col(|ui| {
                        ui.label(RichText::new(title).monospace().size(10.0).color(DIM));
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, self.show.fixtures.len(), |mut row| {
                    let index = row.index();
                    let fixture = &self.show.fixtures[index];
                    row.set_selected(self.show.is_selected(fixture.id));
                    row.col(|ui| {
                        ui.label(RichText::new(fixture.id.to_string()).monospace());
                    });
                    row.col(|ui| {
                        ui.label(&fixture.name);
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(fixture.kind.label()).color(DIM));
                    });
                    row.col(|ui| {
                        level_bar(ui, fixture.dimmer);
                        ui.label(RichText::new(format!("{:.0}%", fixture.dimmer * 100.0)).monospace());
                    });
                    for value in [fixture.pan, fixture.tilt] {
                        row.col(|ui| {
                            let text = if fixture.kind == Kind::Spot { format!("{:.0}%", value * 100.0) } else { "—".into() };
                            ui.label(RichText::new(text).monospace().color(DIM));
                        });
                    }
                    row.col(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, fixture.colour.rgb);
                        ui.label(&fixture.colour.name);
                    });
                    let response = row.response();
                    rows.push((index, response.rect));
                    if response.clicked() {
                        clicked = Some(fixture.id);
                    }
                    if response.drag_started() {
                        started = Some(index);
                    }
                });
            });

        if let Some(id) = clicked {
            self.show.toggle(id);
        }
        if started.is_some() {
            self.sheet_anchor = started;
        }
        let Some(anchor) = self.sheet_anchor else { return };
        if !ui.input(|i| i.pointer.any_down()) {
            self.sheet_anchor = None;
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let hovered = rows.iter().find(|(_, rect)| pos.y >= rect.top() && pos.y < rect.bottom()).map(|&(index, _)| index).or_else(|| {
            let (first, last) = (rows.first()?, rows.last()?);
            if pos.y < first.1.top() { Some(first.0) } else if pos.y >= last.1.bottom() { Some(last.0) } else { None }
        });
        if let Some(current) = hovered {
            let (from, to) = (anchor.min(current), anchor.max(current));
            let ids: Vec<u32> = self.show.fixtures[from..=to].iter().map(|f| f.id).collect();
            self.show.select(&ids);
        }
    }

    fn stage(&mut self, ui: &mut Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = response.rect;
        painter.rect(area, 4.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let at = |p: Pos2| pos2(area.left() + p.x * area.width(), area.top() + p.y * area.height());

        for (label, y) in TRUSSES {
            let left = at(pos2(0.08, y));
            let right = at(pos2(0.92, y));
            let mut x = left.x;
            while x < right.x {
                painter.rect_filled(Rect::from_min_max(pos2(x, left.y - 3.0), pos2((x + 8.0).min(right.x), left.y + 3.0)), 1.0, Color32::from_gray(58));
                x += 12.0;
            }
            painter.text(pos2(area.left() + 8.0, left.y - 14.0), Align2::LEFT_CENTER, label, FontId::monospace(9.0), DIM);
        }

        let mut nearest: Option<(u32, f32)> = None;
        let pointer = response.interact_pointer_pos();
        for fixture in &self.show.fixtures {
            let center = at(fixture.stage);
            let lit = fixture.colour.rgb.gamma_multiply(0.15 + fixture.dimmer * 0.85);
            if fixture.dimmer > 0.0 {
                painter.circle_filled(center, 10.0 + fixture.dimmer * 14.0, fixture.colour.rgb.gamma_multiply(0.12 * fixture.dimmer));
            }
            let (shape, radius) = if fixture.kind == Kind::Blinder {
                (Rect::from_center_size(center, vec2(34.0, 16.0)), CornerRadius::same(3))
            } else {
                (Rect::from_center_size(center, vec2(18.0, 18.0)), CornerRadius::same(9))
            };
            painter.rect(shape, radius, lit, Stroke::new(2.0, Color32::BLACK), StrokeKind::Outside);
            if self.show.is_selected(fixture.id) {
                painter.rect_stroke(shape.expand(4.0), radius, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
            }
            if let Some(pointer) = pointer {
                let distance = shape.distance_to_pos(pointer);
                if distance < 8.0 && nearest.is_none_or(|(_, best)| distance < best) {
                    nearest = Some((fixture.id, distance));
                }
            }
        }
        if response.clicked()
            && let Some((id, _)) = nearest
        {
            self.show.toggle(id);
        }
    }

    fn programmer(&mut self, ui: &mut Ui) {
        let width = ((ui.available_width() - 4.0 * 5.0) / 5.0).max(20.0);
        let mut pressed = None;
        egui::Grid::new("keys").spacing(vec2(5.0, 5.0)).show(ui, |ui| {
            for row in KEYS {
                for key in row {
                    let mut button = egui::Button::new(RichText::new(key).monospace().size(12.0));
                    if key == "Enter" {
                        button = button.fill(ACCENT.gamma_multiply(0.85));
                    } else if key == "Clear" {
                        button = button.fill(ERROR.gamma_multiply(0.6));
                    }
                    if ui.add_sized([width, 30.0], button).clicked() {
                        pressed = Some(key);
                    }
                }
                ui.end_row();
            }
        });
        if let Some(key) = pressed {
            self.press(key);
        }
        ui.add_space(10.0);
        match self.show.selected_dimmer() {
            Some(level) => {
                let mut percent = level * 100.0;
                ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(40.0);
                if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix("%").fixed_decimals(0).text("Dimmer")).changed() {
                    self.show.set_dimmer(percent / 100.0);
                }
            }
            None => {
                ui.label(RichText::new("Select fixtures to change their level").color(DIM));
            }
        }
    }

    fn picker(&mut self, ctx: &egui::Context) {
        let Some(picker) = &mut self.picker else { return };
        let categories = screens::categories();
        let mut chosen = None;
        let mut cancel = false;
        let modal = egui::Modal::new(Id::unique("picker")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Open window").strong().size(16.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    let (x, y) = picker.cell;
                    ui.label(RichText::new(format!("cell {},{}", x + 1, y + 1)).monospace().color(DIM));
                });
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    for (index, category) in categories.iter().enumerate() {
                        let text = RichText::new(category.name).size(14.0);
                        let button = egui::Button::selectable(index == picker.category, text).min_size(vec2(150.0, 34.0));
                        if ui.add(button).clicked() {
                            picker.category = index;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::Grid::new("views").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                        for (i, &view) in categories[picker.category].views.iter().enumerate() {
                            let ink = if matches!(view, View::Pool(_)) { Color32::BLACK } else { TEXT };
                            let button = egui::Button::new(RichText::new(view.name()).color(ink).strong()).fill(view_colour(view)).min_size(vec2(108.0, 56.0));
                            if ui.add(button).clicked() {
                                chosen = Some(view);
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        });
        if let Some(view) = chosen {
            let (x, y) = picker.cell;
            let placed = self.screens[self.current].place(view, x, y);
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
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("[Fixture]>").monospace().color(DIM));
            let edit = egui::TextEdit::singleline(&mut self.line)
                .font(egui::TextStyle::Monospace)
                .frame(egui::Frame::NONE)
                .desired_width(ui.available_width() * 0.45)
                .hint_text("Fixture 1 Thru 8 At 80");
            let response = ui.add(edit);
            if self.focus_line && self.picker.is_none() {
                response.request_focus();
                self.focus_line = false;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.run();
                self.focus_line = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let total = self.show.fixtures.len();
                ui.label(RichText::new(format!("{total} fixtures · {} selected · DMX out: off", self.show.selection.len())).monospace().color(DIM));
                ui.add_space(16.0);
                let (text, colour) = match &self.message {
                    Ok(text) => (text.as_str(), TEXT),
                    Err(text) => (text.as_str(), ERROR),
                };
                ui.add(egui::Label::new(RichText::new(text).monospace().color(colour)).truncate());
            });
        });
    }
}

fn view_colour(view: View) -> Color32 {
    match view {
        View::Pool(attribute) => attribute.tint(),
        View::Fixtures => Color32::from_gray(150),
        View::Stage => Color32::from_rgb(70, 90, 120),
        View::Programmer => Color32::from_rgb(150, 110, 30),
    }
}

fn max_scroll(w: u8, h: u8) -> u16 {
    let visible = w as u32 * h as u32;
    let missing = (POOL_SIZE as u32 + 1).saturating_sub(visible);
    missing.div_ceil(w as u32) as u16
}

fn level_bar(ui: &mut Ui, level: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 6.0), Sense::hover());
    ui.painter().rect(rect, 3.0, Color32::BLACK, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let filled = Rect::from_min_size(rect.min, vec2(rect.width() * level, rect.height()));
    ui.painter().rect_filled(filled, 3.0, ACCENT);
}

impl eframe::App for Console {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let gap = egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(6));
        egui::Panel::top("bar").exact_size(SCREEN_BUTTON + 14.0).frame(gap.inner_margin(egui::Margin::symmetric(12, 7))).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("command")
            .exact_size(38.0)
            .frame(egui::Frame::new().fill(PANEL2).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.command_line(ui));
        egui::Panel::right("sidebar").exact_size(96.0).frame(gap).show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(gap).show(ui, |ui| self.screen(ui));
        let ctx = ui.ctx().clone();
        self.screen_menu(&ctx);
        self.floating_programmer(&ctx);
        self.picker(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_KEY, &self.screens);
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

    use super::{Console, SCREEN_COUNT};
    use crate::screens::{Area, COLUMNS, ROWS, View};
    use crate::show::Attribute;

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

    fn harness() -> Harness<'static, Console> {
        let mut harness = Harness::builder().with_size([1600.0, 900.0]).with_pixels_per_point(1.0).build_eframe(|cc| {
            crate::theme::apply(&cc.egui_ctx);
            Console::new(None)
        });
        harness.run();
        harness
    }

    fn cell(harness: &Harness<'_, Console>, x: u8, y: u8) -> Pos2 {
        let grid = harness.state().grid;
        let (w, h) = (grid.width() / COLUMNS as f32, grid.height() / ROWS as f32);
        pos2(grid.left() + (x as f32 + 0.5) * w, grid.top() + (y as f32 + 0.5) * h)
    }

    fn click(harness: &mut Harness<'_, Console>, pos: Pos2) {
        harness.hover_at(pos);
        harness.run();
        harness.drag_at(pos);
        harness.run();
        harness.drop_at(pos);
        harness.run();
    }

    fn open(harness: &mut Harness<'_, Console>, at: (u8, u8), category: &str, view: &str) {
        let pos = cell(harness, at.0, at.1);
        click(harness, pos);
        assert!(harness.state().picker.is_some(), "picker should open at {at:?}");
        harness.get_by_label(category).click();
        harness.run();
        harness.get_by_label(view).click();
        harness.run();
        assert!(harness.state().picker.is_none());
    }

    fn hold(harness: &mut Harness<'_, Console>, label: &str) {
        let pos = harness.get_by_label(label).rect().center();
        harness.hover_at(pos);
        harness.run();
        harness.drag_at(pos);
        for _ in 0..8 {
            harness.step();
        }
        harness.drop_at(pos);
        harness.run();
    }

    fn save(harness: &mut Harness<'_, Console>, name: &str) {
        if let Ok(dir) = std::env::var("LJ_SHOTS") {
            harness.render().expect("render").save(format!("{dir}/{name}.png")).expect("save");
        }
    }

    fn layout(harness: &mut Harness<'_, Console>) {
        open(harness, (0, 0), "Pools", "Dimmer");
        open(harness, (0, 2), "Pools", "Colour");
        open(harness, (8, 0), "Fixtures", "Fixture sheet");
        open(harness, (0, 4), "Fixtures", "Stage view");
        open(harness, (8, 4), "Programming", "Programmer");
        open(harness, (12, 4), "Pools", "Position");
    }

    #[test]
    fn screens_open_pools_and_windows() {
        let mut harness = harness();
        save(&mut harness, "01-empty");

        let pos = cell(&harness, 3, 3);
        click(&mut harness, pos);
        save(&mut harness, "02-picker");
        harness.get_by_label("Cancel").click();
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
                (View::Programmer, Area { x: 8, y: 4, w: 4, h: 4 }),
                (View::Pool(Attribute::Position), Area { x: 12, y: 4, w: 4, h: 2 }),
            ]
        );

        harness.state_mut().show.select(&[1, 2, 3, 4]);
        let pos = cell(&harness, 2, 2);
        click(&mut harness, pos);
        assert!(harness.state().show.fixtures[..4].iter().all(|f| f.colour.name == "Red"));
        assert_eq!(harness.state().show.fixtures[4].colour.name, "Amber");

        let pos = cell(&harness, 7, 3);
        click(&mut harness, pos);
        assert!(harness.state().show.pool(Attribute::Colour).presets.contains_key(&15));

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
    fn fixture_sheet_drag_selects_a_range() {
        let mut harness = harness();
        open(&mut harness, (0, 0), "Fixtures", "Fixture sheet");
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

        let single = harness.get_by_label("Wash L1").rect().center();
        click(&mut harness, single);
        assert_eq!(harness.state().show.selection, vec![2, 3, 4, 5, 6, 11]);
    }

    #[test]
    fn screen_menu_copy_paste_move_clear() {
        let mut harness = harness();
        layout(&mut harness);
        assert_eq!(SCREEN_COUNT, 9);
        assert!(harness.query_by_label("Screen 9").is_some());

        hold(&mut harness, "Screen 1");
        assert_eq!(harness.state().menu.as_ref().map(|m| m.screen), Some(0));
        assert_eq!(harness.state().current, 0);
        save(&mut harness, "06-screen-menu");
        harness.get_by_label("Copy").click();
        harness.run();
        assert!(harness.state().menu.is_none());

        hold(&mut harness, "Screen 3");
        harness.get_by_label("Paste").click();
        harness.run();
        assert_eq!(harness.state().screens[2], harness.state().screens[0]);

        hold(&mut harness, "Screen 3");
        harness.get_by_label("Move").click();
        harness.run();
        harness.get_by_label("Screen 5").click();
        harness.run();
        assert!(harness.state().screens[2].panels.is_empty());
        assert_eq!(harness.state().screens[4], harness.state().screens[0]);
        assert_eq!(harness.state().current, 4);

        hold(&mut harness, "Screen 5");
        harness.get_all_by_label("Clear").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        harness.run();
        assert!(harness.state().screens[4].panels.is_empty());
        assert_eq!(harness.state().screens[0].panels.len(), 6);
        save(&mut harness, "07-after-clear");
    }

    #[test]
    fn command_opens_floating_programmer() {
        let mut harness = harness();
        assert!(!harness.state().programmer_open);
        harness.get_by_label("Command").click();
        harness.run();
        assert!(harness.state().programmer_open);
        harness.get_by_label("Enter").click();
        harness.run();
        assert!(harness.state().programmer_open);
        save(&mut harness, "08-programmer");
        harness.get_by_label("Setup").click();
        harness.run();
        assert!(harness.state().programmer_open);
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
}

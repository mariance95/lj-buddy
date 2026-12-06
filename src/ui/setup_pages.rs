//! Setup pages laid out in framed boxes: Date & Time, Remote Inputs Setup and Themes, and the boxes they share.

use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use super::Console;
use super::setup::{Entry, Field, value_button};
use crate::extras::{REMOTE_BUTTONS, RemoteInput, RemoteSource, RemoteType};
use crate::theme::{ACCENT, BG, DIM, LINE, PANEL2, PANEL3, RED, TEXT, Theme, INK};

/// The console clock: the computer's, moved by an offset, a time zone and daylight saving.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ClockSettings {
    /// Seconds added to the computer clock (Hour, Minute… set by hand).
    pub offset: i64,
    /// Hours from UTC, daylight saving left out.
    pub timezone: f32,
    pub longitude: f32,
    pub latitude: f32,
    pub daylight: bool,
    pub start_day: u8,
    pub start_month: u8,
    pub end_day: u8,
    pub end_month: u8,
    /// Hours of the day the clock moves forward and back.
    pub forward_at: u8,
    pub backward_at: u8,
}

fn system_zone() -> f32 {
    chrono::Local::now().offset().local_minus_utc() as f32 / 3600.0
}

impl Default for ClockSettings {
    fn default() -> Self {
        Self { offset: 0, timezone: system_zone(), longitude: 0.0, latitude: 0.0, daylight: false, start_day: 26, start_month: 3, end_day: 29, end_month: 10, forward_at: 2, backward_at: 3 }
    }
}

impl ClockSettings {
    /// Whether daylight saving moves the clock today.
    pub fn summer(&self, date: chrono::NaiveDate) -> bool {
        use chrono::Datelike;
        if !self.daylight {
            return false;
        }
        let today = (date.month() as u8, date.day() as u8);
        let (start, end) = ((self.start_month, self.start_day), (self.end_month, self.end_day));
        // A southern summer runs over the new year.
        if start <= end { today >= start && today < end } else { today >= start || today < end }
    }

    pub fn now(&self) -> chrono::NaiveDateTime {
        let utc = chrono::Utc::now().naive_utc() + chrono::Duration::seconds(self.offset) + chrono::Duration::seconds((self.timezone * 3600.0) as i64);
        if self.summer(utc.date()) { utc + chrono::Duration::hours(1) } else { utc }
    }

    const NAMES: [&'static str; 15] = ["Hour", "Minute", "Second", "Day", "Month", "Year", "Timezone", "Longitude", "Latitude", "Start Day", "Start Month", "End Day", "End Month", "Shift Forward At", "Shift Backward At"];

    fn shown(&self, index: usize, now: chrono::NaiveDateTime) -> String {
        use chrono::{Datelike, Timelike};
        match index {
            0 => now.hour().to_string(),
            1 => now.minute().to_string(),
            2 => now.second().to_string(),
            3 => now.day().to_string(),
            4 => now.month().to_string(),
            5 => now.year().to_string(),
            6 => format!("{:.2}", self.timezone),
            7 => format!("{:.2}", self.longitude),
            8 => format!("{:.2}", self.latitude),
            9 => self.start_day.to_string(),
            10 => self.start_month.to_string(),
            11 => self.end_day.to_string(),
            12 => self.end_month.to_string(),
            13 => format!("{}h", self.forward_at),
            _ => format!("{}h", self.backward_at),
        }
    }

    /// Sets field `index` from what was typed.
    pub fn set(&mut self, index: u8, text: &str) -> Result<(), String> {
        use chrono::{Datelike, Timelike};
        let number: f64 = text.trim().trim_end_matches('h').trim().parse().map_err(|_| format!("{text} is not a number"))?;
        let whole = |low: f64, high: f64| if number.fract() == 0.0 && (low..=high).contains(&number) { Ok(number as i64) } else { Err(format!("From {low} to {high}")) };
        let now = self.now();
        let moved = match index {
            0 => now.with_hour(whole(0.0, 23.0)? as u32),
            1 => now.with_minute(whole(0.0, 59.0)? as u32),
            2 => now.with_second(whole(0.0, 59.0)? as u32),
            3 => now.with_day(whole(1.0, 31.0)? as u32),
            4 => now.with_month(whole(1.0, 12.0)? as u32),
            5 => now.with_year(whole(1970.0, 2200.0)? as i32),
            _ => None,
        };
        match index {
            0..=5 => {
                let target = moved.ok_or("That date does not exist")?;
                self.offset += (target - now).num_seconds();
            }
            6 if (-12.0..=14.0).contains(&number) => self.timezone = number as f32,
            6 => return Err("From -12 to 14".into()),
            7 if (-180.0..=180.0).contains(&number) => self.longitude = number as f32,
            7 => return Err("From -180 to 180".into()),
            8 if (-90.0..=90.0).contains(&number) => self.latitude = number as f32,
            8 => return Err("From -90 to 90".into()),
            9 => self.start_day = whole(1.0, 31.0)? as u8,
            10 => self.start_month = whole(1.0, 12.0)? as u8,
            11 => self.end_day = whole(1.0, 31.0)? as u8,
            12 => self.end_month = whole(1.0, 12.0)? as u8,
            13 => self.forward_at = whole(0.0, 23.0)? as u8,
            _ => self.backward_at = whole(0.0, 23.0)? as u8,
        }
        Ok(())
    }
}

/// A title bar over a framed box.
pub(super) fn section_bar(ui: &mut Ui, title: &str, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let painter = ui.painter();
    painter.rect(rect, crate::theme::round(3.0), PANEL3(), Stroke::new(crate::theme::line(1.5), ACCENT), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, title, FontId::proportional(14.0), ACCENT);
    response
}

/// A framed box with a title bar: lists, fields and buttons that belong together.
pub(super) fn section<R>(ui: &mut Ui, title: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        section_bar(ui, title, width);
        egui::Frame::new()
            .fill(PANEL2())
            .stroke(Stroke::new(crate::theme::line(1.0), LINE()))
            .corner_radius(crate::theme::round_u8(3))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                add(ui)
            })
            .inner
    })
    .inner
}

/// A framed field: its name on the left, its value in an entry box on the right.
pub(super) fn labeled_value(ui: &mut Ui, name: &str, value: String, width: f32) -> egui::Response {
    egui::Frame::new()
        .stroke(Stroke::new(crate::theme::line(1.5), ACCENT.gamma_multiply(0.55)))
        .corner_radius(crate::theme::round_u8(3))
        .inner_margin(egui::Margin::same(4))
        .show(ui, |ui| {
            ui.set_width(width - 8.0);
            ui.horizontal_top(|ui| {
                ui.add_sized(vec2(width * 0.42, 20.0), egui::Label::new(RichText::new(name).size(14.0).color(TEXT())).truncate());
                ui.add_space((width * 0.58 - 8.0 - 110.0 - 14.0).max(0.0));
                value_button(ui, value, name.to_string(), vec2(110.0, 44.0))
            })
            .inner
        })
        .inner
}

fn draw_clock(ui: &mut Ui, now: chrono::NaiveDateTime, side: f32) {
    use chrono::Timelike;
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = side * 0.44;
    let second = now.second() as usize;
    for tick in 0..60 {
        let angle = tick as f32 / 60.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let at = center + vec2(angle.cos(), angle.sin()) * radius;
        if tick % 5 == 0 {
            painter.circle_filled(at, 3.0, if tick <= second { Color32::from_gray(170) } else { RED });
        } else {
            painter.circle_filled(at, 1.2, if tick <= second { Color32::from_gray(120) } else { ACCENT.gamma_multiply(0.6) });
        }
    }
    let hand = |fraction: f32, length: f32, width: f32| {
        let angle = fraction * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        painter.line_segment([center, center + vec2(angle.cos(), angle.sin()) * length], Stroke::new(width, ACCENT));
    };
    let minutes = now.minute() as f32 + now.second() as f32 / 60.0;
    hand(((now.hour() % 12) as f32 + minutes / 60.0) / 12.0, radius * 0.5, 4.0);
    hand(minutes / 60.0, radius * 0.8, 3.0);
    hand(now.second() as f32 / 60.0, radius * 0.86, 1.0);
    painter.circle_filled(center, 4.0, ACCENT);
    let half = if now.hour() < 12 { "AM" } else { "PM" };
    painter.text(center - vec2(0.0, radius * 0.4), Align2::CENTER_CENTER, half, FontId::proportional(14.0), ACCENT);
}

/// The columns of the remote inputs table.
#[derive(Clone, Copy, PartialEq)]
enum Column {
    Name,
    Input,
    Channel,
    Type,
    Page,
    Executor,
    Button,
    Keycode,
    Cmd,
    Info,
}

impl Column {
    fn of(source: RemoteSource) -> Vec<Column> {
        use Column::*;
        match source {
            RemoteSource::Midi => vec![Name, Input, Channel, Type, Page, Executor, Button, Keycode, Cmd, Info],
            _ => vec![Name, Input, Type, Page, Executor, Button, Cmd, Info],
        }
    }

    fn title(self, source: RemoteSource) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Input => source.input(),
            Column::Channel => "Channel",
            Column::Type => "Type",
            Column::Page => "Page",
            Column::Executor => "Executor",
            Column::Button => "Button",
            Column::Keycode => "Keycode",
            Column::Cmd => "CMD",
            Column::Info => "Info",
        }
    }

    fn width(self) -> f32 {
        match self {
            Column::Name | Column::Cmd => 150.0,
            Column::Button | Column::Keycode | Column::Input => 110.0,
            Column::Info => 160.0,
            _ => 90.0,
        }
    }

    fn text(self, input: &RemoteInput) -> String {
        match self {
            Column::Name => input.name.clone(),
            Column::Input => input.input.to_string(),
            Column::Channel if input.channel == 0 => "All".into(),
            Column::Channel => input.channel.to_string(),
            Column::Type => input.kind.name().into(),
            Column::Page if input.page == 0 => "Current".into(),
            Column::Page => input.page.to_string(),
            Column::Executor => input.executor.to_string(),
            Column::Button => REMOTE_BUTTONS.get(input.button as usize).copied().unwrap_or("Fader").into(),
            Column::Keycode if input.keycode.is_empty() => "None".into(),
            Column::Keycode => input.keycode.clone(),
            Column::Cmd => input.command.clone(),
            Column::Info => input.info.clone(),
        }
    }

    /// Cells that do nothing for the type of the line are shown dimmed.
    fn used(self, kind: RemoteType) -> bool {
        match self {
            Column::Page | Column::Executor | Column::Button => kind == RemoteType::Exec,
            Column::Keycode => kind == RemoteType::Hardkey,
            Column::Cmd => kind == RemoteType::Cmd,
            _ => true,
        }
    }
}

/// The choices of a selector cell, and which one the line has.
fn choices(column: Column, input: &RemoteInput) -> Option<(Vec<String>, usize)> {
    match column {
        Column::Type => Some((RemoteType::ALL.iter().map(|t| t.name().to_string()).collect(), RemoteType::ALL.iter().position(|t| *t == input.kind).unwrap_or(0))),
        Column::Channel => Some((std::iter::once("All".to_string()).chain((1..=16).map(|c| c.to_string())).collect(), input.channel as usize)),
        Column::Button => Some((REMOTE_BUTTONS.iter().map(|b| b.to_string()).collect(), input.button as usize)),
        Column::Keycode => {
            let keys: Vec<String> = std::iter::once("None".to_string()).chain(super::setup_home::BINDABLE.iter().map(|k| k.to_string())).collect();
            let at = keys.iter().position(|k| *k == input.keycode).unwrap_or(0);
            Some((keys, at))
        }
        _ => None,
    }
}

fn pick(column: Column, input: &mut RemoteInput, index: usize) {
    match column {
        Column::Type => input.kind = RemoteType::ALL[index.min(3)],
        Column::Channel => input.channel = index.min(16) as u8,
        Column::Button => input.button = index.min(3) as u8,
        Column::Keycode => input.keycode = if index == 0 { String::new() } else { super::setup_home::BINDABLE[index - 1].to_string() },
        _ => {}
    }
}

/// One cell of a table: a box with a border all round.
fn cell(ui: &mut Ui, width: f32, text: &str, fill: Color32, ink: Color32, label: String) -> (Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    let painter = ui.painter();
    let fill = if response.hovered() { fill.gamma_multiply(1.4) } else { fill };
    painter.rect(rect, 0.0, fill, Stroke::new(1.0, Color32::from_gray(80)), StrokeKind::Inside);
    painter.with_clip_rect(rect.shrink(3.0)).text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), ink);
    (rect, response)
}

impl Console {
    /// The time the console goes by (Agenda, Date & Time).
    pub(super) fn console_time(&self) -> chrono::NaiveDateTime {
        self.settings.clock.now()
    }

    pub(super) fn setup_date_time(&mut self, ui: &mut Ui) {
        let clock = self.settings.clock.clone();
        let now = clock.now();
        let width = 300.0;
        let mut open = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (title, fields) in [("Time", 0..3), ("Date", 3..6), ("Location", 6..9)] {
                section(ui, title, width, |ui| {
                    for index in fields {
                        if labeled_value(ui, ClockSettings::NAMES[index], clock.shown(index, now), width - 16.0).clicked() {
                            open = Some(index);
                        }
                    }
                });
            }
        });
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.vertical(|ui| {
                draw_clock(ui, now, width - 40.0);
                ui.label(RichText::new(now.format("%A %d %B %Y").to_string()).size(15.0).color(TEXT()));
            });
            let summer = clock.summer(now.date());
            let title = format!("Daylight Saving ({})", if summer { "Active" } else { "Not Active" });
            section(ui, &title, width * 2.0 + 12.0, |ui| {
                if super::option_button(ui, clock.daylight, if clock.daylight { "Daylight Saving Enabled" } else { "Daylight Saving Disabled" }, vec2(260.0, 40.0)).clicked() {
                    self.settings.clock.daylight = !clock.daylight;
                }
                egui::Grid::new("daylight").num_columns(2).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
                    for pair in [[9, 11], [10, 12], [13, 14]] {
                        for index in pair {
                            if labeled_value(ui, ClockSettings::NAMES[index], clock.shown(index, now), width - 16.0).clicked() {
                                open = Some(index);
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if super::setup::big_button(ui, "Back to the computer clock", vec2(260.0, 44.0)).clicked() {
                self.settings.clock.offset = 0;
                self.settings.clock.timezone = system_zone();
                self.settings.clock.daylight = false;
            }
            #[cfg(windows)]
            if super::setup::big_button(ui, "Windows date and time", vec2(240.0, 44.0)).clicked() {
                let _ = std::process::Command::new("cmd").args(["/C", "start", "ms-settings:dateandtime"]).spawn();
            }
        });
        ui.label(
            RichText::new("Changing Hour, Minute… moves the console clock only, not the computer's. The Agenda and the System time window go by the console clock: the computer clock in UTC, plus the time zone, plus an hour while daylight saving is active.")
                .size(13.0)
                .color(DIM()),
        );
        if let Some(index) = open {
            let name = ClockSettings::NAMES[index];
            self.entry = Some(Entry::numbers(Field::Clock(index as u8), name, clock.shown(index, now).trim_end_matches('h').to_string()));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }

    pub(super) fn setup_remote_inputs(&mut self, ui: &mut Ui) {
        let source = RemoteSource::ALL[self.remote_tab.min(2)];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (index, candidate) in RemoteSource::ALL.into_iter().enumerate() {
                if super::option_button(ui, self.remote_tab == index, candidate.name(), vec2(240.0, 44.0)).clicked() {
                    self.remote_tab = index;
                    self.remote_row = None;
                }
            }
        });
        ui.add_space(4.0);
        let columns = Column::of(source);
        let total: f32 = 40.0 + columns.iter().map(|c| c.width()).sum::<f32>();
        section_bar(ui, &format!("Showing '{}'", source.name()), total);
        let rows: Vec<usize> = self.show.remote_inputs.iter().enumerate().filter(|(_, r)| r.source == source).map(|(i, _)| i).collect();
        let mut add = false;
        egui::Frame::new().stroke(Stroke::new(crate::theme::line(1.5), ACCENT.gamma_multiply(0.6))).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            ui.set_min_height(260.0);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            egui::ScrollArea::both().id_salt(("remote-table", self.remote_tab)).max_height(420.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    cell(ui, 40.0, "#", PANEL3(), ACCENT, "Row".into());
                    for column in &columns {
                        let title = column.title(source);
                        cell(ui, column.width(), title, PANEL3(), ACCENT, format!("Column {title}"));
                    }
                });
                for (line, &index) in rows.iter().enumerate() {
                    let input = self.show.remote_inputs[index].clone();
                    let picked = self.remote_row == Some(index);
                    ui.horizontal(|ui| {
                        let fill = if picked { ACCENT.gamma_multiply(0.35) } else { PANEL2() };
                        if cell(ui, 40.0, &(line + 1).to_string(), fill, TEXT(), format!("Remote row {}", line + 1)).1.clicked() {
                            self.remote_row = Some(index);
                        }
                        for &column in &columns {
                            let used = column.used(input.kind);
                            let ink = if used { TEXT() } else { DIM().gamma_multiply(0.7) };
                            let fill = if picked { ACCENT.gamma_multiply(0.18) } else if line % 2 == 0 { BG() } else { PANEL2() };
                            let label = format!("Remote {} {}", line + 1, column.title(source));
                            let options = choices(column, &input);
                            let text = column.text(&input);
                            let (rect, response) = cell(ui, column.width(), &text, fill, ink, label);
                            if options.is_some() {
                                // A selector: the list opens from the cell.
                                super::caret(ui.painter(), pos2(rect.right() - 10.0, rect.center().y), ink);
                            }
                            if let Some((list, current)) = options {
                                let chosen = super::hold_menu(ui, &response, &list, Some(current), column.width().max(140.0));
                                if let Some(choice) = chosen {
                                    self.checkpoint();
                                    pick(column, &mut self.show.remote_inputs[index], choice);
                                }
                            } else if response.clicked() {
                                self.remote_row = Some(index);
                                let title = format!("{} of remote {}", column.title(source), line + 1);
                                let field = Field::Remote(index as u16, column as u8);
                                let current = match column {
                                    Column::Page => input.page.to_string(),
                                    _ => column.text(&input),
                                };
                                self.entry = Some(if matches!(column, Column::Name | Column::Cmd | Column::Info) { Entry::letters(field, title, current) } else { Entry::numbers(field, title, current) });
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if cell(ui, 40.0 + columns[0].width(), "New", PANEL3(), TEXT(), "New remote".into()).1.clicked() {
                        add = true;
                    }
                });
            });
        });
        ui.add_space(6.0);
        let enabled = !self.show.remotes_off.contains(&source);
        ui.horizontal(|ui| {
            if super::setup::big_button(ui, "Add", vec2(120.0, 44.0)).clicked() {
                add = true;
            }
            let delete = ui.add_enabled(self.remote_row.is_some(), egui::Button::new(RichText::new("Delete").size(15.0)).min_size(vec2(120.0, 44.0)));
            if delete.clicked()
                && let Some(index) = self.remote_row.take()
                && index < self.show.remote_inputs.len()
            {
                self.checkpoint();
                self.show.remote_inputs.remove(index);
                self.midi_reset();
                self.midi_learn = None;
            }
            if super::setup::big_button(ui, "Add Multiple", vec2(150.0, 44.0)).clicked() {
                self.checkpoint();
                let (input, executor) = self.next_remote(source);
                for k in 0..8 {
                    self.show.remote_inputs.push(RemoteInput::new(source, input + k, executor + k as u32));
                }
                self.message = Ok("8 remote inputs added, one after another".into());
            }
            if source == RemoteSource::Midi {
                let learning = self.midi_learn.is_some();
                let learn = ui.add_enabled(self.remote_row.is_some() || learning, egui::Button::new(RichText::new(if learning { "Learning…" } else { "Learn" }).size(15.0).color(if learning { INK } else { TEXT() })).fill(if learning { ACCENT } else { PANEL2() }).min_size(vec2(130.0, 44.0)));
                learn.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, learning, "Learn"));
                if learn.clicked() {
                    self.midi_learn = if learning { None } else { self.remote_row };
                    if self.midi_learn.is_some() {
                        self.message = Ok("Learn: press a key or move a control on the MIDI device".into());
                    }
                }
            }
            ui.add_space(20.0);
            if super::option_button(ui, enabled, if enabled { "Enabled" } else { "Disabled" }, vec2(130.0, 44.0)).clicked() {
                if enabled {
                    self.show.remotes_off.push(source);
                } else {
                    self.show.remotes_off.retain(|s| *s != source);
                }
            }
        });
        if add {
            self.checkpoint();
            let (input, executor) = self.next_remote(source);
            self.show.remote_inputs.push(RemoteInput::new(source, input, executor));
            self.remote_row = Some(self.show.remote_inputs.len() - 1);
        }
        if source == RemoteSource::Midi {
            ui.add_space(6.0);
            egui::Frame::new().stroke(Stroke::new(crate::theme::line(1.0), LINE())).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(total - 16.0);
                let ports = if self.midi.ports.is_empty() { "No MIDI device found: plug one in, it is picked up within 2 seconds".to_string() } else { format!("Listening to: {}", self.midi.ports.join(", ")) };
                ui.label(RichText::new(ports).size(14.0).color(if self.midi.ports.is_empty() { DIM() } else { crate::theme::GREEN }));
                if !self.midi.failed.is_empty() {
                    ui.label(RichText::new(format!("Busy, another program has them: {}", self.midi.failed.join(", "))).size(13.0).color(crate::theme::ERROR));
                }
                let last = self.midi.last.as_ref().map_or("Nothing received yet".to_string(), |m| m.text());
                ui.label(RichText::new(format!("Last in: {last}")).monospace().size(14.0).color(TEXT()));
            });
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new("Each line ties an input to what it plays. Type Exec plays the Page, Executor and Button; CMD runs its command line; Hardkey presses the console key in Keycode. The other cells of a line are dimmed. Tap a cell to change it; Type, Channel, Button and Keycode open a list. Tap the row number to pick a line for Delete or Learn: Learn takes the note (or controller) and channel of the next MIDI message. A note plays while held; a controller presses over half. Button Fader follows the velocity or the controller. DMX and analog inputs come next.")
                .size(13.0)
                .color(DIM()),
        );
    }

    /// The input and executor after the last line of a source.
    fn next_remote(&self, source: RemoteSource) -> (u16, u32) {
        self.show.remote_inputs.iter().filter(|r| r.source == source).last().map_or((if source == RemoteSource::Dmx { 1 } else { 0 }, 1), |r| (r.input.saturating_add(1), r.executor + 1))
    }

    /// Sets a typed cell of the remote inputs table.
    pub(super) fn set_remote(&mut self, index: u16, column: u8, text: &str) -> Result<(), String> {
        let Some(input) = self.show.remote_inputs.get_mut(index as usize) else { return Ok(()) };
        let number = || text.trim().parse::<u32>().map_err(|_| format!("{text} is not a number"));
        match column {
            c if c == Column::Name as u8 => input.name = text.trim().to_string(),
            c if c == Column::Cmd as u8 => input.command = text.trim().to_string(),
            c if c == Column::Info as u8 => input.info = text.trim().to_string(),
            c if c == Column::Input as u8 => {
                let limit = match input.source {
                    RemoteSource::Midi => 127,
                    RemoteSource::Dmx => 512,
                    RemoteSource::Analog => 64,
                };
                let value = number()?;
                if value > limit {
                    return Err(format!("From 0 to {limit}"));
                }
                input.input = value as u16;
            }
            c if c == Column::Page as u8 => input.page = if text.trim().eq_ignore_ascii_case("current") || text.trim().is_empty() { 0 } else { number()?.min(9999) as u16 },
            c if c == Column::Executor as u8 => input.executor = number()?.max(1),
            _ => {}
        }
        Ok(())
    }

    pub(super) fn setup_themes(&mut self, ui: &mut Ui) {
        section(ui, "Mode", 664.0, |ui| {
            let mut night = self.settings.night;
            ui.spacing_mut().icon_width = 26.0;
            ui.spacing_mut().icon_width_inner = 14.0;
            let check = ui.checkbox(&mut night, RichText::new("Night mode").size(17.0));
            check.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, night, "Night mode"));
            if night != self.settings.night {
                self.settings.night = night;
                self.message = Ok(if night { "Night mode: dark panels".into() } else { "Day mode: light panels".into() });
            }
            ui.label(RichText::new("On: dark panels for a dark room. Off: light panels to read in daylight. Yellow stays in both.").size(13.0).color(DIM()));
        });
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for theme in Theme::ALL {
                let on = self.settings.theme == theme;
                section(ui, theme.name(), 320.0, |ui| {
                    // A small sample of the look: a frame, a button and a field.
                    let (rect, _) = ui.allocate_exact_size(vec2(300.0, 110.0), Sense::hover());
                    let painter = ui.painter();
                    let brutal = theme == Theme::Brutal;
                    let (radius, width) = if brutal { (0.0, 2.0) } else { (4.0, 1.0) };
                    painter.rect(rect, radius, BG(), Stroke::new(width, if brutal { Color32::from_gray(110) } else { LINE() }), StrokeKind::Inside);
                    let bar = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(rect.width() - 12.0, 24.0));
                    painter.rect_filled(bar, radius, ACCENT);
                    let font = FontId::proportional(13.0);
                    painter.text(bar.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "Setup", font.clone(), INK);
                    let button = Rect::from_min_size(pos2(rect.left() + 10.0, bar.bottom() + 12.0), vec2(120.0, 44.0));
                    painter.rect(button, radius, PANEL2(), Stroke::new(width, if brutal { Color32::from_gray(110) } else { LINE() }), StrokeKind::Inside);
                    painter.text(button.center(), Align2::CENTER_CENTER, "Button", font.clone(), TEXT());
                    let field = Rect::from_min_size(pos2(button.right() + 14.0, button.top()), vec2(140.0, 44.0));
                    painter.rect(field, radius, super::setup::ENTRY_FILL, Stroke::new(width, super::setup::ENTRY_LINE), StrokeKind::Inside);
                    painter.text(field.center(), Align2::CENTER_CENTER, "100", font, TEXT());
                    ui.label(RichText::new(theme.about()).size(13.0).color(DIM()));
                    if super::option_button(ui, on, if on { "In use" } else { "Use this theme" }, vec2(300.0, 44.0)).clicked() && !on {
                        self.settings.theme = theme;
                        self.message = Ok(format!("Theme {}", theme.name()));
                    }
                });
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("The theme belongs to this console, not to the show: every show opens with it.").size(13.0).color(DIM()));
    }
}

#[cfg(test)]
mod tests {
    use super::ClockSettings;

    #[test]
    fn daylight_saving_runs_between_its_dates() {
        let clock = ClockSettings { daylight: true, start_day: 1, start_month: 10, end_day: 1, end_month: 3, ..Default::default() };
        let date = |m, d| chrono::NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        assert!(clock.summer(date(12, 25)), "a southern summer goes over the new year");
        assert!(!clock.summer(date(6, 1)));
        let mut clock = ClockSettings { timezone: 0.0, ..Default::default() };
        let before = clock.now();
        clock.set(5, "2030").unwrap();
        assert_eq!(chrono::Datelike::year(&clock.now()), 2030);
        assert!(clock.offset > 0 && (clock.now() - before).num_days() > 1000);
        assert!(clock.set(0, "25").is_err());
    }
}

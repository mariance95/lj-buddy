//! Timers, Agenda, DMX Profiles, Images, Gels and Timecode: their taps, editors and what runs each frame.

use egui::{Color32, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use crate::extras::{AgendaItem, Curve, GEL_LIBRARY, Gel, ImageItem, Profile, TcAction, Timer, TimecodeShow, clock_text};
use crate::screens::PoolKind;
use crate::effects::Channel;
use crate::show::IconImage;
use crate::theme::{ACCENT, DIM, GREEN, LINE, PANEL2, TEXT};

/// The timecode show being played or recorded.
#[derive(Default)]
pub(super) struct TcState {
    pub show: Option<u16>,
    pub playing: bool,
    pub recording: bool,
    /// Position when it last started or stopped.
    pub base: f64,
    /// Console time when it started playing.
    pub started: f64,
    /// Events up to here have run.
    pub last: f64,
    /// Running its own events: they are not recorded again.
    pub dispatching: bool,
}

impl TcState {
    pub fn position(&self, now: f64) -> f64 {
        if self.playing { self.base + (now - self.started).max(0.0) } else { self.base }
    }

    pub fn active(&self, number: u16) -> bool {
        self.show == Some(number) && (self.playing || self.recording)
    }
}

/// Gives a slider or number field the name a screen reader (and the tests) find it by.
fn named(response: egui::Response, role: egui::Role, name: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, name));
}

fn big_button(ui: &mut Ui, text: &str, on: bool) -> bool {
    super::option_button(ui, on, text, vec2(110.0, 44.0)).clicked()
}

fn text_row(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(90.0, 28.0), egui::Label::new(RichText::new(label).color(DIM())));
        ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(360.0).font(egui::TextStyle::Monospace));
    });
}

impl Console {
    /// What a tap on one of these pools does.
    pub(super) fn extra_call(&mut self, kind: PoolKind, number: u16, now: f64) {
        let name = format!("{} {number}", super::pools::pool_name(kind));
        match kind {
            PoolKind::Timers => {
                let Some(timer) = self.show.timers.get_mut(&number) else { return };
                if timer.started.is_some() {
                    timer.stop(now);
                    self.message = Ok(format!("{name} stopped at {}", clock_text(timer.shown(now))));
                } else {
                    timer.start(now);
                    self.message = Ok(format!("{name} running"));
                }
            }
            PoolKind::Agenda => {
                let Some(item) = self.show.agenda.get_mut(&number) else { return };
                item.enabled = !item.enabled;
                self.message = Ok(format!("{name} {}", if item.enabled { "on: it runs at its time" } else { "off" }));
            }
            PoolKind::Profiles => {
                let selection = self.show.selection.clone();
                if selection.is_empty() {
                    let linked: Vec<u32> = self.show.profile_links.iter().filter(|(_, p)| **p == number).map(|(id, _)| *id).collect();
                    let count = self.show.select(&linked);
                    self.message = if count == 0 { Err(format!("{name} has no fixtures: select some and tap it to link them")) } else { Ok(format!("{name}: its {count} fixtures selected")) };
                    return;
                }
                self.checkpoint();
                let all = selection.iter().all(|id| self.show.profile_links.get(id) == Some(&number));
                for id in &selection {
                    if all {
                        self.show.profile_links.remove(id);
                    } else {
                        self.show.profile_links.insert(*id, number);
                    }
                }
                self.message = Ok(format!("{name} {} {} fixtures", if all { "taken off" } else { "linked to" }, selection.len()));
            }
            PoolKind::Images => {
                let Some(view) = self.current_view() else {
                    self.message = Err("There is no 2D view to put the image in".into());
                    return;
                };
                self.checkpoint();
                let options = &mut self.show.views.get_mut(&view).expect("current view").options;
                let on = options.background_image != number;
                options.background_image = if on { number } else { 0 };
                self.message = Ok(if on { format!("{name} is the background of the 2D view") } else { format!("{name} taken off the 2D view") });
            }
            PoolKind::Gels => {
                let Some(gel) = self.show.gels.get(&number).cloned() else { return };
                if self.show.selection.is_empty() && self.editing.is_none() {
                    self.message = Err(format!("Select fixtures to give them {} {}", gel.maker, gel.name));
                    return;
                }
                self.set_colour(Color32::from_rgb(gel.rgb[0], gel.rgb[1], gel.rgb[2]));
                self.message = Ok(format!("{} {} on the selection", gel.maker, gel.name));
            }
            PoolKind::Timecode => {
                if self.tc.show == Some(number) && (self.tc.playing || self.tc.recording) {
                    self.tc_pause(now);
                    self.message = Ok(format!("{name} paused at {}", clock_text(self.tc.base)));
                } else {
                    self.tc_play(number, now);
                    self.message = Ok(format!("{name} playing"));
                }
            }
            _ => {}
        }
    }

    /// Makes an empty place of these pools and opens its editor (Edit, or a tap on an empty place).
    pub(super) fn extra_create(&mut self, kind: PoolKind, number: u16) {
        let exists = self.slot(kind, number).is_some();
        match kind {
            PoolKind::Gels if !exists && self.show.gels.is_empty() => {
                self.load_gels(number);
                return;
            }
            PoolKind::Images if !exists => {
                self.import_image(number);
                return;
            }
            _ => {}
        }
        if !exists {
            self.checkpoint();
            match kind {
                PoolKind::Timers => {
                    self.show.timers.insert(number, Timer::new(format!("Timer {number}")));
                }
                PoolKind::Agenda => {
                    self.show.agenda.insert(number, AgendaItem { name: format!("Agenda {number}"), ..Default::default() });
                }
                PoolKind::Profiles => {
                    self.show.profiles.insert(number, Profile { name: format!("Profile {number}"), ..Default::default() });
                }
                PoolKind::Gels => {
                    let rgb = self.selected_rgb().unwrap_or([255, 255, 255]);
                    self.show.gels.insert(number, Gel { name: format!("Gel {number}"), maker: "Custom".into(), rgb });
                }
                PoolKind::Timecode => {
                    self.show.timecodes.insert(number, TimecodeShow { name: format!("Timecode {number}"), events: Vec::new() });
                }
                _ => return,
            }
        }
        self.item_editor = Some((kind, number));
    }

    /// Store on these pools.
    pub(super) fn extra_store(&mut self, kind: PoolKind, number: u16) -> bool {
        let name = format!("{} {number}", super::pools::pool_name(kind));
        match kind {
            PoolKind::Gels => {
                let Some(rgb) = self.selected_rgb() else {
                    self.message = Err("Select a fixture with a color to store it as a gel".into());
                    return false;
                };
                self.checkpoint();
                let gel = self.show.gels.entry(number).or_insert_with(|| Gel { name: format!("Gel {number}"), maker: "Custom".into(), rgb });
                gel.rgb = rgb;
                self.message = Ok(format!("Stored {name} with the color of the selection"));
                true
            }
            PoolKind::Profiles if !self.show.selection.is_empty() => {
                self.checkpoint();
                self.show.profiles.entry(number).or_insert_with(|| Profile { name: format!("Profile {number}"), ..Default::default() });
                let ids = self.show.selection.clone();
                for id in &ids {
                    self.show.profile_links.insert(*id, number);
                }
                self.message = Ok(format!("{} fixtures linked to {name}", ids.len()));
                true
            }
            PoolKind::Timecode => {
                self.checkpoint();
                self.show.timecodes.entry(number).or_insert_with(|| TimecodeShow { name: format!("Timecode {number}"), events: Vec::new() });
                self.tc_record(number, self.now);
                self.message = Ok(format!("{name} recording: commands and Go of executors go in at their time. Tap it to stop"));
                true
            }
            _ => {
                self.extra_create(kind, number);
                true
            }
        }
    }

    fn selected_rgb(&self) -> Option<[u8; 3]> {
        let get = |c| self.control_value(c).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Some([get(Channel::Red)?, get(Channel::Green)?, get(Channel::Blue)?])
    }

    /// Fills the Gels pool from `first` with the built-in filters.
    pub(super) fn load_gels(&mut self, first: u16) {
        self.checkpoint();
        let mut number = first;
        for (code, name, rgb) in GEL_LIBRARY {
            while self.show.gels.contains_key(&number) && number < crate::show::POOL_SIZE {
                number += 1;
            }
            if self.show.gels.contains_key(&number) {
                break;
            }
            self.show.gels.insert(number, Gel { name: format!("{code} {name}"), maker: "Lee".into(), rgb });
        }
        self.message = Ok(format!("{} gels loaded. Tap one to give its color to the selection", GEL_LIBRARY.len()));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn import_image(&mut self, number: u16) {
        let Some(path) = rfd::FileDialog::new().set_title("Import image").add_filter("Image", &["png", "svg"]).pick_file() else { return };
        match std::fs::read(&path) {
            Ok(data) => {
                self.checkpoint();
                let name = path.file_stem().map_or("Image".into(), |s| s.to_string_lossy().to_string());
                let image = IconImage::new(path.to_string_lossy().to_string(), data);
                self.show.images.insert(number, ImageItem { name: name.clone(), image });
                self.message = Ok(format!("Image {number}: {name} kept in the show. Tap it to put it behind the 2D view"));
            }
            Err(error) => self.message = Err(format!("Could not read {}: {error}", path.display())),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn import_image(&mut self, _number: u16) {
        self.message = Err("Importing images works in the desktop console".into());
    }

    fn tc_play(&mut self, number: u16, now: f64) {
        if self.tc.show != Some(number) {
            self.tc = TcState { show: Some(number), ..Default::default() };
        }
        self.tc.recording = false;
        self.tc.playing = true;
        self.tc.started = now;
        // From the start, an event at 0 runs too.
        self.tc.last = if self.tc.base <= 0.0 { -1.0 } else { self.tc.base };
    }

    fn tc_record(&mut self, number: u16, now: f64) {
        self.tc_play(number, now);
        self.tc.recording = true;
    }

    fn tc_pause(&mut self, now: f64) {
        self.tc.base = self.tc.position(now);
        self.tc.playing = false;
        self.tc.recording = false;
    }

    fn tc_stop(&mut self) {
        self.tc.playing = false;
        self.tc.recording = false;
        self.tc.base = 0.0;
        self.tc.last = 0.0;
    }

    fn tc_add(&mut self, action: TcAction) {
        if !self.tc.recording || self.tc.dispatching {
            return;
        }
        let Some(number) = self.tc.show else { return };
        let time = self.tc.position(self.now);
        if let Some(show) = self.show.timecodes.get_mut(&number) {
            show.add(time, action);
            self.tc.last = time;
        }
    }

    /// A command typed while a timecode show records.
    pub(super) fn tc_note_command(&mut self, line: &str) {
        let line = line.trim();
        if !line.is_empty() && !line.to_ascii_lowercase().starts_with("timecode") {
            self.tc_add(TcAction::Command(line.to_string()));
        }
    }

    /// A Go of an executor while a timecode show records.
    pub(super) fn tc_note_go(&mut self, page: u16, index: u32, step: i32) {
        self.tc_add(TcAction::Go { page, index, step });
    }

    /// Runs a command line as if typed, keeping what was on the command line.
    pub(super) fn run_line(&mut self, line: &str) {
        let kept = std::mem::replace(&mut self.line, line.to_string());
        self.run();
        self.line = kept;
    }

    /// Timers, Agenda and Timecode move on each frame.
    pub(super) fn pool_ticks(&mut self, ctx: &egui::Context) {
        let now = self.now;
        let mut repaint = false;
        for timer in self.show.timers.values_mut() {
            if timer.started.is_some() {
                if timer.finished(now) {
                    timer.stop(now);
                    self.message = Ok(format!("{} finished", timer.name));
                } else {
                    repaint = true;
                }
            }
        }
        // The Agenda looks at the computer clock once a minute.
        let local = self.console_time();
        let minute = local.format("%Y-%m-%d %H:%M").to_string();
        if self.agenda_ran != minute {
            let first = self.agenda_ran.is_empty();
            self.agenda_ran = minute;
            if !first {
                use chrono::Datelike;
                let (date, time) = (local.format("%Y-%m-%d").to_string(), local.format("%H:%M").to_string());
                let weekday = local.weekday().num_days_from_monday() as usize;
                let due: Vec<AgendaItem> = self.show.agenda.values().filter(|a| a.due(&date, &time, weekday)).cloned().collect();
                for item in due {
                    self.run_line(&item.command);
                    let result = match &self.message {
                        Ok(text) => text.clone(),
                        Err(text) => format!("failed: {text}"),
                    };
                    self.message = Ok(format!("Agenda {} at {time}: {result}", item.name));
                }
            }
        }
        if self.tc.playing
            && let Some(number) = self.tc.show
        {
            repaint = true;
            let position = self.tc.position(now);
            let events: Vec<TcAction> = self.show.timecodes.get(&number).map_or(Vec::new(), |s| s.events.iter().filter(|e| e.time > self.tc.last && e.time <= position).map(|e| e.action.clone()).collect());
            self.tc.last = position;
            if !self.tc.recording || !events.is_empty() {
                self.tc.dispatching = true;
                for action in events {
                    match action {
                        TcAction::Command(line) => self.run_line(&line),
                        TcAction::Go { page, index, step } => self.go(page, index, step, now),
                    }
                }
                self.tc.dispatching = false;
            }
            let length = self.show.timecodes.get(&number).map_or(0.0, |s| s.length());
            if !self.tc.recording && position > length + 1.0 {
                self.tc_stop();
                self.message = Ok(format!("Timecode {number} ended"));
            }
        }
        if repaint {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// The editor of a place of these pools.
    pub(super) fn item_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, number)) = self.item_editor else { return };
        if self.slot(kind, number).is_none() {
            self.item_editor = None;
            return;
        }
        let mut close = false;
        let title = format!("{} {number}  {}", super::pools::pool_name(kind), self.slot(kind, number).map(|s| s.name).unwrap_or_default());
        let modal = egui::Modal::new(Id::unique(("item-editor", super::pools::pool_name(kind), number))).show(ctx, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&title).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = super::close_x(ui));
            });
            ui.add_space(6.0);
            match kind {
                PoolKind::Timers => self.timer_editor(ui, number),
                PoolKind::Agenda => self.agenda_editor(ui, number),
                PoolKind::Profiles => self.profile_editor(ui, number),
                PoolKind::Images => self.image_editor(ui, number),
                PoolKind::Gels => self.gel_editor(ui, number),
                PoolKind::Timecode => self.timecode_editor(ui, number),
                _ => {}
            }
        });
        if close || modal.should_close() {
            self.item_editor = None;
        }
    }

    fn timer_editor(&mut self, ui: &mut Ui, number: u16) {
        let now = self.now;
        let Some(mut timer) = self.show.timers.get(&number).cloned() else { return };
        ui.label(RichText::new(clock_text(timer.shown(now))).size(48.0).monospace().color(if timer.started.is_some() { GREEN } else { TEXT() }));
        if timer.started.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if big_button(ui, "Stopwatch", !timer.countdown) {
                timer.countdown = false;
            }
            if big_button(ui, "Countdown", timer.countdown) {
                timer.countdown = true;
            }
        });
        if timer.countdown {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Seconds").color(DIM()));
                named(ui.add(egui::DragValue::new(&mut timer.duration).range(1.0..=86_400.0).speed(1.0)), egui::Role::SpinButton, "Countdown seconds");
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let running = timer.started.is_some();
            if big_button(ui, if running { "Stop" } else { "Start" }, running) {
                if running { timer.stop(now) } else { timer.start(now) }
            }
            if big_button(ui, "Reset", false) {
                timer.reset(now);
            }
        });
        ui.label(RichText::new("A tap on the timer starts and stops it.").size(12.0).color(DIM()));
        if self.show.timers.get(&number) != Some(&timer) {
            self.show.timers.insert(number, timer);
        }
    }

    fn agenda_editor(&mut self, ui: &mut Ui, number: u16) {
        let Some(mut item) = self.show.agenda.get(&number).cloned() else { return };
        text_row(ui, "Time", &mut item.time, "20:00");
        ui.horizontal(|ui| {
            ui.add_sized(vec2(90.0, 28.0), egui::Label::new(RichText::new("Days").color(DIM())));
            for (day, name) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].iter().enumerate() {
                if super::option_button(ui, item.days[day], *name, vec2(56.0, 36.0)).clicked() {
                    item.days[day] = !item.days[day];
                }
            }
        });
        text_row(ui, "Date", &mut item.date, "YYYY-MM-DD: only that day (empty: the days above)");
        text_row(ui, "Command", &mut item.command, "Go Exec 1.1, Page 2, Action 3…");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if big_button(ui, if item.enabled { "On" } else { "Off" }, item.enabled) {
                item.enabled = !item.enabled;
            }
            if big_button(ui, "Run now", false) && !item.command.trim().is_empty() {
                let command = item.command.clone();
                self.run_line(&command);
            }
        });
        ui.label(RichText::new("At its time, on the days marked (or on its date), the command runs as if typed in the command line. The computer clock decides when.").size(12.0).color(DIM()));
        if self.show.agenda.get(&number) != Some(&item) {
            self.show.agenda.insert(number, item);
        }
    }

    fn profile_editor(&mut self, ui: &mut Ui, number: u16) {
        let Some(mut profile) = self.show.profiles.get(&number).cloned() else { return };
        ui.horizontal(|ui| {
            for curve in Curve::ALL {
                if big_button(ui, curve.name(), profile.curve == curve) {
                    profile.curve = curve;
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(220.0, 220.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect(rect, crate::theme::round(4.0), PANEL2(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            for k in 1..4 {
                let f = k as f32 / 4.0;
                painter.line_segment([pos2(rect.left() + f * rect.width(), rect.top()), pos2(rect.left() + f * rect.width(), rect.bottom())], Stroke::new(1.0, Color32::from_gray(40)));
                painter.line_segment([pos2(rect.left(), rect.top() + f * rect.height()), pos2(rect.right(), rect.top() + f * rect.height())], Stroke::new(1.0, Color32::from_gray(40)));
            }
            let points: Vec<egui::Pos2> = (0..=64).map(|i| i as f32 / 64.0).map(|x| pos2(rect.left() + x * rect.width(), rect.bottom() - profile.apply(x) * rect.height())).collect();
            painter.add(egui::Shape::line(points, Stroke::new(2.0, ACCENT)));
            ui.vertical(|ui| {
                ui.label(RichText::new("Output at 0").color(DIM()));
                named(ui.add(egui::Slider::new(&mut profile.low, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))), egui::Role::Slider, "Output at 0");
                ui.label(RichText::new("Output at full").color(DIM()));
                named(ui.add(egui::Slider::new(&mut profile.high, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))), egui::Role::Slider, "Output at full");
                ui.add_space(4.0);
                if big_button(ui, "Invert", profile.invert) {
                    profile.invert = !profile.invert;
                }
                let linked = self.show.profile_links.values().filter(|p| **p == number).count();
                ui.add_space(8.0);
                ui.label(RichText::new(format!("{linked} fixtures linked")).color(TEXT()));
                ui.horizontal(|ui| {
                    let selected = self.show.selection.clone();
                    if big_button(ui, "Link selection", false) && !selected.is_empty() {
                        for id in &selected {
                            self.show.profile_links.insert(*id, number);
                        }
                    }
                    if big_button(ui, "Unlink", false) {
                        if selected.is_empty() {
                            self.show.profile_links.retain(|_, p| *p != number);
                        } else {
                            self.show.profile_links.retain(|id, p| *p != number || !selected.contains(id));
                        }
                    }
                });
            });
        });
        ui.label(RichText::new("The dimmer of the linked fixtures goes out through this curve; the programmer and the sheets keep showing the level before it. Unlink with nothing selected takes every fixture off.").size(12.0).color(DIM()));
        if self.show.profiles.get(&number) != Some(&profile) {
            self.show.profiles.insert(number, profile);
        }
    }

    fn image_editor(&mut self, ui: &mut Ui, number: u16) {
        let Some(item) = self.show.images.get(&number).cloned() else { return };
        let (rect, _) = ui.allocate_exact_size(vec2(600.0, 300.0), Sense::hover());
        ui.painter().rect_filled(rect, crate::theme::round(4.0), PANEL2());
        egui::Image::from_bytes(item.image.uri(), item.image.data.clone()).maintain_aspect_ratio(true).paint_at(ui, rect.shrink(4.0));
        ui.label(RichText::new(&item.image.path).size(12.0).color(DIM()));
        ui.horizontal(|ui| {
            if big_button(ui, "Replace…", false) {
                self.import_image(number);
            }
            let on = self.current_view().is_some_and(|v| self.show.views[&v].options.background_image == number);
            if big_button(ui, "2D background", on) {
                self.extra_call(PoolKind::Images, number, self.now);
            }
        });
    }

    fn gel_editor(&mut self, ui: &mut Ui, number: u16) {
        let Some(mut gel) = self.show.gels.get(&number).cloned() else { return };
        text_row(ui, "Maker", &mut gel.maker, "Lee, Rosco…");
        ui.horizontal_top(|ui| {
            let colour = super::pools::colour_field_sized(ui, Color32::from_rgb(gel.rgb[0], gel.rgb[1], gel.rgb[2]), 220.0);
            gel.rgb = [colour.r(), colour.g(), colour.b()];
            ui.vertical(|ui| {
                let (swatch, _) = ui.allocate_exact_size(vec2(140.0, 80.0), Sense::hover());
                ui.painter().rect(swatch, crate::theme::round(4.0), colour, Stroke::new(1.0, LINE()), StrokeKind::Inside);
                ui.label(RichText::new(format!("{} {} {}", gel.rgb[0], gel.rgb[1], gel.rgb[2])).monospace().color(DIM()));
                if big_button(ui, "Apply", false) {
                    self.set_colour(colour);
                }
                if big_button(ui, "From selection", false)
                    && let Some(rgb) = self.selected_rgb()
                {
                    gel.rgb = rgb;
                }
            });
        });
        if self.show.gels.get(&number) != Some(&gel) {
            self.show.gels.insert(number, gel);
        }
    }

    fn timecode_editor(&mut self, ui: &mut Ui, number: u16) {
        let now = self.now;
        let ours = self.tc.show == Some(number);
        let position = if ours { self.tc.position(now) } else { 0.0 };
        ui.label(RichText::new(clock_text(position)).size(40.0).monospace().color(if ours && self.tc.recording {
            crate::theme::RED
        } else if ours && self.tc.playing {
            GREEN
        } else {
            TEXT()
        }));
        if ours && self.tc.playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        ui.horizontal(|ui| {
            let playing = ours && self.tc.playing && !self.tc.recording;
            if big_button(ui, if playing { "Pause" } else { "Play" }, playing) {
                if playing { self.tc_pause(now) } else { self.tc_play(number, now) }
            }
            if big_button(ui, "Stop", false) && ours {
                self.tc_stop();
            }
            let recording = ours && self.tc.recording;
            if big_button(ui, "Record", recording) {
                if recording { self.tc_pause(now) } else { self.tc_record(number, now) }
            }
        });
        ui.add_space(6.0);
        let mut new_line = std::mem::take(&mut self.tc_line);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut new_line).hint_text("A command to add at this time").desired_width(420.0).font(egui::TextStyle::Monospace));
            if ui.add(egui::Button::new("Add").min_size(vec2(80.0, 28.0))).clicked() && !new_line.trim().is_empty() {
                if let Some(show) = self.show.timecodes.get_mut(&number) {
                    show.add(position, TcAction::Command(new_line.trim().to_string()));
                }
                new_line.clear();
            }
        });
        self.tc_line = new_line;
        ui.add_space(6.0);
        let Some(mut show) = self.show.timecodes.get(&number).cloned() else { return };
        let mut remove = None;
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            if show.events.is_empty() {
                ui.label(RichText::new("No events yet: Record and type commands or press Go on executors, or add commands here.").color(DIM()));
            }
            for (index, event) in show.events.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let past = ours && event.time <= position;
                    named(ui.add(egui::DragValue::new(&mut event.time).range(0.0..=86_400.0).speed(0.05).fixed_decimals(2).suffix(" s")), egui::Role::SpinButton, &format!("Event {} time", index + 1));
                    ui.label(RichText::new(event.action.text()).monospace().color(if past { DIM() } else { TEXT() }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✖").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
        });
        if let Some(index) = remove {
            show.events.remove(index);
        }
        show.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        ui.label(RichText::new("A tap on the timecode show plays and pauses it. Store on it records from where it is.").size(12.0).color(DIM()));
        if self.show.timecodes.get(&number) != Some(&show) {
            self.show.timecodes.insert(number, show);
        }
    }
}

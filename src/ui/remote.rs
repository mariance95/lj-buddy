use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Console, Main};
use crate::effects::{Channel, Run};
use crate::playback::Hold;
use crate::screens::{FaderScreen, Page};
use crate::show::{Attribute, Show, Touched};

const INTERVAL: f64 = 0.1;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct WebSettings {
    pub enabled: bool,
    pub ip: String,
    pub port: u16,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self { enabled: false, ip: String::new(), port: 8080 }
    }
}

#[derive(Default)]
pub(super) struct Remote {
    #[cfg(not(target_arch = "wasm32"))]
    server: Option<crate::web::Server>,
    #[cfg(not(target_arch = "wasm32"))]
    failed: Option<String>,
    #[cfg(target_arch = "wasm32")]
    client: Option<(ewebsock::WsSender, ewebsock::WsReceiver)>,
    #[cfg(target_arch = "wasm32")]
    pub connected: bool,
    #[cfg(target_arch = "wasm32")]
    synced: bool,
    #[cfg(target_arch = "wasm32")]
    retry: f64,
    last: String,
    checked: f64,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct ExecSync {
    page: u16,
    index: u32,
    active: bool,
    cue: usize,
    hold: Option<Hold>,
    rate: f32,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct EffectSync {
    id: u32,
    run: Option<(Vec<u32>, bool)>,
    master: f32,
    rate: f32,
}

#[derive(Serialize)]
struct Outgoing<'a> {
    show: &'a Show,
    selection: &'a Vec<u32>,
    programmer: &'a BTreeMap<u32, Touched>,
    applied: &'a BTreeMap<u32, BTreeMap<Channel, (Attribute, u16)>>,
    highlight: bool,
    pages: BTreeMap<u16, Page>,
    fader_screens: &'a Vec<FaderScreen>,
    master: f32,
    blackout: bool,
    execs: Vec<ExecSync>,
    effects: Vec<EffectSync>,
}

#[derive(Deserialize)]
struct Incoming {
    show: Show,
    selection: Vec<u32>,
    programmer: BTreeMap<u32, Touched>,
    applied: BTreeMap<u32, BTreeMap<Channel, (Attribute, u16)>>,
    highlight: bool,
    pages: BTreeMap<u16, Page>,
    fader_screens: Vec<FaderScreen>,
    master: f32,
    blackout: bool,
    execs: Vec<ExecSync>,
    effects: Vec<EffectSync>,
}

impl Console {
    fn capture(&mut self) -> String {
        self.sync_page();
        if !cfg!(target_arch = "wasm32") {
            self.fill_device_layouts();
        }
        let pages = self.pages.iter().map(|(number, page)| (*number, Page { screens: Vec::new(), ..page.clone() })).collect();
        let execs = self
            .playback
            .iter()
            .filter(|(_, s)| s.active || s.hold.is_some() || s.cue != 0 || s.rate != 1.0)
            .map(|((page, index), s)| ExecSync { page: *page, index: *index, active: s.active, cue: s.cue, hold: s.hold, rate: s.rate })
            .collect();
        let effects = self
            .show
            .effects
            .iter()
            .filter(|e| e.run.is_some() || e.master != 1.0 || e.rate != 1.0)
            .map(|e| EffectSync { id: e.id, run: e.run.as_ref().map(|r| (r.fixtures.clone(), r.released.is_some())), master: e.master, rate: e.rate })
            .collect();
        let outgoing = Outgoing {
            show: &self.show,
            selection: &self.show.selection,
            programmer: &self.show.programmer,
            applied: &self.show.applied,
            highlight: self.show.highlight,
            pages,
            fader_screens: &self.fader_screens,
            master: self.master,
            blackout: self.blackout,
            execs,
            effects,
        };
        serde_json::to_string(&outgoing).unwrap_or_default()
    }

    fn apply_remote(&mut self, text: &str, now: f64) -> bool {
        let Ok(state) = serde_json::from_str::<Incoming>(text) else { return false };
        let mut show = state.show;
        show.selection = state.selection;
        show.programmer = state.programmer;
        show.applied = state.applied;
        show.highlight = state.highlight;
        show.blind = self.show.blind.take();
        for effect in &mut show.effects {
            effect.run = self.show.effect(effect.id).and_then(|old| old.run.clone());
        }
        self.show = show;
        let synced: BTreeMap<u32, EffectSync> = state.effects.into_iter().map(|e| (e.id, e)).collect();
        for effect in &mut self.show.effects {
            let sync = synced.get(&effect.id);
            effect.master = sync.map_or(1.0, |s| s.master);
            effect.rate = sync.map_or(1.0, |s| s.rate);
            match (sync.and_then(|s| s.run.as_ref()), &mut effect.run) {
                (None, run) => *run = None,
                (Some((fixtures, released)), run @ None) => {
                    *run = Some(Run { fixtures: fixtures.clone(), started: now, released: released.then_some(now), trick: Default::default() });
                }
                (Some((fixtures, released)), Some(run)) => {
                    run.fixtures = fixtures.clone();
                    if *released && run.released.is_none() {
                        run.released = Some(now);
                    } else if !released {
                        run.released = None;
                    }
                }
            }
        }
        let mut pages = BTreeMap::new();
        for (number, mut page) in state.pages {
            page.screens = self.pages.get(&number).map(|p| p.screens.clone()).unwrap_or_else(|| Page::new(number).screens);
            pages.insert(number, page);
        }
        let current = self.pages.get(&self.page).cloned();
        self.pages = pages;
        if let Some(current) = current {
            self.pages.entry(self.page).or_insert(current);
        }
        self.fader_screens = state.fader_screens;
        if let Main::Bank(index) = self.main
            && index >= self.fader_screens.len()
        {
            self.main = Main::Grid;
        }
        if self.device != crate::screens::Device::Console && self.drag.is_none() && self.pool_drag.is_none() {
            let screens = self.device_screens();
            if screens != self.screens {
                self.screens = screens;
            }
        }
        self.master = state.master;
        self.blackout = state.blackout;
        let wanted: BTreeMap<(u16, u32), ExecSync> = state.execs.into_iter().map(|e| ((e.page, e.index), e)).collect();
        let keys: Vec<(u16, u32)> = self.playback.keys().chain(wanted.keys()).copied().collect();
        for (page, index) in keys {
            let target = wanted.get(&(page, index));
            let (active, cue) = target.map_or((false, 0), |t| (t.active, t.cue));
            let state = self.exec_state(page, index);
            if state.active != active || state.cue != cue {
                let shown = self.exec_values(&self.executor(page, index), &state, now);
                let entry = self.playback.entry((page, index)).or_default();
                if active {
                    entry.go_to(cue, now, shown);
                } else {
                    entry.active = false;
                    entry.cue = cue;
                }
            }
            let hold = target.and_then(|t| t.hold);
            let entry = self.playback.entry((page, index)).or_default();
            if entry.hold.is_none() && hold.is_some() && !entry.active {
                entry.from.clear();
                entry.started = now;
            }
            entry.hold = hold;
            entry.rate = target.map_or(1.0, |t| t.rate);
        }
        if self.effect_edit.is_some_and(|id| self.show.effect(id).is_none()) {
            self.effect_edit = None;
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn web_address(&self) -> String {
        let ip = if self.settings.web.ip.is_empty() {
            self.adapters.iter().find(|a| !a.ip.is_loopback()).map_or("127.0.0.1".to_string(), |a| a.ip.to_string())
        } else {
            self.settings.web.ip.clone()
        };
        format!("{ip}:{}", self.settings.web.port)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn web_status(&self) -> Result<String, String> {
        if let Some(error) = &self.remote.failed {
            return Err(error.clone());
        }
        match &self.remote.server {
            Some(server) if crate::web::site_folder().is_none() => Err(format!("Listening on {}, but the web version is not built", server.address)),
            Some(server) => Ok(format!("Running · {} connected", server.clients())),
            None => Ok("Off".into()),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn sync_remote(&mut self, ctx: &egui::Context, now: f64) {
        let address = self.web_address();
        if !self.settings.web.enabled {
            self.remote.server = None;
            self.remote.failed = None;
            return;
        }
        if self.remote.server.as_ref().is_some_and(|s| s.address != address) {
            self.remote.server = None;
            self.remote.failed = None;
        }
        if self.remote.server.is_none() && self.remote.failed.is_none() {
            let (ip, port) = (address.rsplit_once(':').map_or("", |p| p.0).to_string(), self.settings.web.port);
            let wake = {
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            };
            match crate::web::Server::start(&ip, port, wake) {
                Ok(server) => {
                    self.remote.server = Some(server);
                    self.remote.last.clear();
                }
                Err(error) => self.remote.failed = Some(error),
            }
        }
        let Some(server) = &self.remote.server else { return };
        if let Some((origin, text)) = server.receive()
            && self.apply_remote(&text, now)
        {
            let state = self.capture();
            if let Some(server) = &self.remote.server {
                server.publish(state.clone(), Some(origin));
            }
            self.remote.last = state;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        if now - self.remote.checked < INTERVAL {
            return;
        }
        self.remote.checked = now;
        let state = self.capture();
        if state != self.remote.last {
            if let Some(server) = &self.remote.server {
                server.publish(state.clone(), None);
            }
            self.remote.last = state;
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn sync_remote(&mut self, ctx: &egui::Context, now: f64) {
        if self.remote.client.is_none() && now >= self.remote.retry {
            let host = web_sys::window().and_then(|w| w.location().host().ok()).unwrap_or_default();
            let wake = {
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            };
            match ewebsock::connect_with_wakeup(format!("ws://{host}/ws"), ewebsock::Options::default(), wake) {
                Ok(client) => self.remote.client = Some(client),
                Err(_) => self.remote.retry = now + 2.0,
            }
        }
        let mut latest = None;
        let mut dropped = false;
        if let Some((_, receiver)) = &self.remote.client {
            while let Some(event) = receiver.try_recv() {
                match event {
                    ewebsock::WsEvent::Opened => self.remote.connected = true,
                    ewebsock::WsEvent::Message(ewebsock::WsMessage::Text(text)) => latest = Some(text),
                    ewebsock::WsEvent::Message(_) => {}
                    ewebsock::WsEvent::Error(_) | ewebsock::WsEvent::Closed => dropped = true,
                }
            }
        }
        if dropped {
            self.remote = Remote { retry: now + 2.0, ..Remote::default() };
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
            return;
        }
        if let Some(text) = latest
            && self.apply_remote(&text, now)
        {
            self.remote.synced = true;
            self.remote.last = self.capture();
            return;
        }
        if !self.remote.synced || now - self.remote.checked < INTERVAL {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
            return;
        }
        self.remote.checked = now;
        let state = self.capture();
        if state != self.remote.last {
            if let Some((sender, _)) = &mut self.remote.client {
                sender.send(ewebsock::WsMessage::Text(state.clone()));
            }
            self.remote.last = state;
        }
    }
}

impl Console {
    pub(super) fn link_status(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_arch = "wasm32")]
        let online = self.remote.connected && self.remote.synced;
        #[cfg(not(target_arch = "wasm32"))]
        let online = true;
        let (text, colour) = if online { ("Online", crate::theme::GREEN) } else { ("Offline", crate::theme::ERROR) };
        ui.label(egui::RichText::new(text).strong().size(15.0).color(colour));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn setup_webserver(&mut self, ui: &mut egui::Ui) {
        use super::setup::{Entry, Field, choice_button};
        use egui::{RichText, vec2};
        use crate::theme::{ACCENT, DIM, ERROR, GREEN};
        ui.label(RichText::new("Webserver").size(20.0).strong());
        ui.label(RichText::new("Tablets and phones on the same network open the console in their browser. Everything is shared with this console except Setup and Save.").color(DIM()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Websocket").size(15.0));
            ui.add_space(20.0);
            let enabled = self.settings.web.enabled;
            if super::toggle_button(ui, if enabled { "Enabled" } else { "Disabled" }, enabled, 140.0, GREEN).clicked() {
                self.settings.web.enabled = !enabled;
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("IP").size(15.0));
            ui.add_space(64.0);
            let default = self.adapters.iter().find(|a| !a.ip.is_loopback()).map_or("127.0.0.1".to_string(), |a| a.ip.to_string());
            if ui.add(egui::Button::selectable(self.settings.web.ip.is_empty(), RichText::new(format!("This PC ({default})")).size(15.0)).min_size(vec2(200.0, 44.0))).clicked() {
                self.settings.web.ip.clear();
            }
            let mut choices: Vec<(String, String)> = self.adapters.iter().map(|a| (a.ip.to_string(), format!("{} ({})", a.name, a.ip))).collect();
            choices.push(("0.0.0.0".into(), "All adapters (0.0.0.0)".into()));
            for (ip, label) in choices {
                if ui.add(egui::Button::selectable(self.settings.web.ip == ip, RichText::new(label).size(15.0)).min_size(vec2(160.0, 44.0))).clicked() {
                    self.settings.web.ip = ip;
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Port").size(15.0));
            ui.add_space(52.0);
            let port = self.settings.web.port;
            let field = choice_button(ui, port.to_string(), "Web port".into(), vec2(120.0, 44.0));
            let steps = super::setup::value_steps(ui, &field);
            if steps != 0.0 {
                self.settings.web.port = (port as f32 + steps).clamp(1024.0, 65535.0) as u16;
            }
            if field.clicked() {
                self.entry = Some(Entry::numbers(Field::WebPort, "Webserver port (1024 to 65535)", port.to_string()));
            }
        });
        ui.add_space(12.0);
        match self.web_status() {
            Ok(status) => ui.label(RichText::new(status).size(15.0).color(if self.settings.web.enabled { GREEN } else { DIM() })),
            Err(error) => ui.label(RichText::new(error).size(15.0).color(ERROR)),
        };
        let address = self.web_address();
        let shown = if address.starts_with("0.0.0.0") { address.replacen("0.0.0.0", "<this PC's IP>", 1) } else { address };
        ui.label(RichText::new(format!("http://{shown}")).size(26.0).strong().color(if self.settings.web.enabled { ACCENT } else { DIM() }));
        ui.label(RichText::new("Windows may ask to let LJ Buddy through the firewall the first time: allow it on private networks.").color(DIM()));
        ui.add_space(16.0);
        ui.label(RichText::new("Layouts").size(18.0).strong());
        ui.label(RichText::new(format!("Tablets and phones have their own screens and grid on every page. Showing page {}, screen 1.", self.page)).color(DIM()));
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            for device in [crate::screens::Device::Tablet, crate::screens::Device::Phone] {
                ui.vertical(|ui| self.device_card(ui, device));
                ui.add_space(28.0);
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn device_card(&mut self, ui: &mut egui::Ui, device: crate::screens::Device) {
        use crate::screens::Device;
        use crate::theme::{ACCENT, BG, DIM, LINE, PANEL3, TEXT};
        use egui::{Align2, FontId, RichText, Sense, Stroke, StrokeKind, vec2};
        self.fill_device_layouts();
        ui.label(RichText::new(device.name()).size(16.0).strong());
        let size = if device == Device::Tablet { vec2(300.0, 300.0 / device.aspect()) } else { vec2(197.0 * device.aspect(), 197.0) };
        let (frame, response) = ui.allocate_exact_size(size + vec2(16.0, 16.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} preview", device.name())));
        let painter = ui.painter();
        painter.rect(frame, crate::theme::round(12.0), egui::Color32::from_gray(20), Stroke::new(2.0, if response.hovered() { ACCENT } else { LINE() }), StrokeKind::Inside);
        let area = frame.shrink(8.0);
        painter.rect_filled(area, crate::theme::round(2.0), BG());
        let grid = if device == Device::Tablet { self.show.devices.tablet } else { self.show.devices.phone };
        let cell = vec2(area.width() / grid.columns as f32, area.height() / grid.rows as f32);
        for y in 0..grid.rows {
            for x in 0..grid.columns {
                let rect = egui::Rect::from_min_size(area.min + vec2(x as f32 * cell.x, y as f32 * cell.y), cell).shrink(0.5);
                painter.rect_stroke(rect, crate::theme::round(1.0), Stroke::new(1.0, egui::Color32::from_gray(30)), StrokeKind::Inside);
            }
        }
        let screen = self.pages.get(&self.page).and_then(|p| p.screens_for(device).first().cloned()).unwrap_or_default();
        for panel in &screen.panels {
            let a = panel.area;
            let rect = egui::Rect::from_min_size(area.min + vec2(a.x as f32 * cell.x, a.y as f32 * cell.y), vec2(a.w as f32 * cell.x, a.h as f32 * cell.y)).shrink(1.5);
            painter.rect(rect, crate::theme::round(2.0), PANEL3(), Stroke::new(1.0, ACCENT.gamma_multiply(0.6)), StrokeKind::Inside);
            painter.with_clip_rect(rect).text(rect.center(), Align2::CENTER_CENTER, panel.view.name(), FontId::proportional(10.0), TEXT());
        }
        if screen.panels.is_empty() {
            painter.text(area.center(), Align2::CENTER_CENTER, "Empty", FontId::proportional(13.0), DIM());
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(size.x.max(200.0) + 16.0);
            for option in device.grid_options() {
                if ui.add(egui::Button::selectable(grid == option, RichText::new(option.label()).size(14.0)).min_size(vec2(64.0, 40.0))).clicked() && grid != option {
                    self.sync_page();
                    let keep = self.device;
                    self.device = device;
                    self.screens = self.device_screens();
                    self.set_grid(option);
                    self.sync_page();
                    self.device = keep;
                    self.screens = self.device_screens();
                }
            }
        });
        let edit = super::setup::big_button(ui, format!("Edit {} layout", device.name().to_lowercase()), vec2(size.x.max(200.0) + 16.0, 44.0));
        if edit.clicked() || response.clicked() {
            self.edit_device(device);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn setup_webserver(&mut self, _ui: &mut egui::Ui) {}
}

impl Console {
    fn fill_device_layouts(&mut self) {
        self.sync_page();
        let (keep, page) = (self.device, self.page);
        let numbers: Vec<u16> = self.pages.keys().copied().collect();
        for number in numbers {
            self.page = number;
            for device in [crate::screens::Device::Tablet, crate::screens::Device::Phone] {
                if device != keep && self.pages[&number].screens_for(device).is_empty() {
                    self.device = device;
                    self.device_screens();
                }
            }
            self.device = keep;
        }
        self.page = page;
    }

    pub(super) fn device_area(&self, ui: &egui::Ui, available: egui::Rect) -> egui::Rect {
        let aspect = self.device.aspect();
        if cfg!(target_arch = "wasm32") || aspect <= 0.0 {
            return available;
        }
        let size = if available.width() / available.height() > aspect {
            egui::vec2(available.height() * aspect, available.height())
        } else {
            egui::vec2(available.width(), available.width() / aspect)
        };
        let area = egui::Rect::from_center_size(available.center(), size);
        ui.painter().rect_stroke(area.expand(4.0), crate::theme::round(10.0), egui::Stroke::new(2.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
        area
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn edit_device(&mut self, device: crate::screens::Device) {
        self.sync_page();
        self.device = device;
        self.screens = self.device_screens();
        self.current = 0;
        self.setup_open = false;
        self.main = Main::Grid;
        self.drag = None;
        self.menu = None;
        self.message = Ok(format!("Editing the {} layout: what you change here is what the {} shows", device.name(), device.name().to_lowercase()));
    }

    pub(super) fn device_done(&mut self, ui: &mut egui::Ui) {
        use egui::{RichText, vec2};
        let done = ui.add(egui::Button::new(RichText::new("Done").strong().size(16.0).color(crate::theme::INK)).fill(crate::theme::ACCENT).min_size(vec2(96.0, 48.0)));
        ui.label(RichText::new(format!("Editing {} layout", self.device.name())).strong().size(15.0).color(crate::theme::ACCENT));
        if done.clicked() {
            self.sync_page();
            self.device = crate::screens::Device::Console;
            self.screens = self.device_screens();
            self.current = 0;
            self.setup_open = true;
            self.message = Ok("Layout saved".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::Channel;

    #[test]
    fn two_consoles_end_up_equal() {
        let mut desk = Console::new(None);
        let mut phone = Console::new(None);
        desk.show.select(&[1, 2]);
        desk.show.set_channel(Channel::Dimmer, 0.7);
        desk.master = 0.4;
        desk.playback.entry((1, 3)).or_default().go_to(0, 1.0, BTreeMap::new());
        desk.show.pool_colours.insert("Groups".into(), [10, 20, 30]);
        let first = desk.effects_running_id();
        desk.show.start_effect(first, 1.0).unwrap();
        let state = desk.capture();
        assert!(phone.apply_remote(&state, 5.0));
        assert_eq!(phone.capture(), state);
        assert_eq!(phone.show.selection, vec![1, 2]);
        assert!(phone.playback[&(1, 3)].active);
        assert!(phone.show.effect(first).unwrap().running());

        phone.master = 1.0;
        phone.playback.get_mut(&(1, 3)).unwrap().active = false;
        assert!(desk.apply_remote(&phone.capture(), 6.0));
        assert_eq!(desk.master, 1.0);
        assert!(!desk.playback[&(1, 3)].active);
        assert_eq!(desk.capture(), phone.capture());
    }

    #[test]
    fn screens_stay_on_each_device() {
        let mut desk = Console::new(None);
        let mut phone = Console::new(None);
        desk.screens[0].panels.clear();
        let before = phone.screens.clone();
        assert!(phone.apply_remote(&desk.capture(), 1.0));
        assert_eq!(phone.screens, before);
        assert!(!phone.apply_remote("not json", 1.0));
    }

    impl Console {
        fn effects_running_id(&mut self) -> u32 {
            let id = self.show.effects.iter().map(|e| e.id).find(|id| *id != crate::show::DRAFT);
            id.unwrap_or_else(|| {
                self.show.new_draft(crate::effects::Target::Channel(Channel::Dimmer));
                self.show.store_effect(crate::show::DRAFT, 1);
                1
            })
        }
    }
}

//! The Setup home and its newer pages: Remote Inputs, Date & Time, Software Update and Keyboard Shortcuts.

use std::collections::BTreeMap;

use egui::{RichText, Stroke, Ui, vec2};

use super::Console;
use super::setup::SetupTab;
use super::update::{UpdateState, VERSION};
use crate::theme::{ACCENT, BG, DIM, ERROR, LINE, PANEL2, TEXT, INK};

/// Console keys a keyboard shortcut can press.
pub(super) const BINDABLE: [&str; 33] = [
    "Store", "Update", "Edit", "Delete", "Move", "Copy", "Assign", "Label", "Style", "Back!", "Highlight", "Park", "Lock", "Blind", "BlackOut", "Page", "Exec", "Cue", "Group", "Fixture", "Attribute", "Preset", "Effect",
    "On", "Off", "Thru", "+", "-", "At", "Full", "Out", "Clear", "Enter",
];

pub(super) fn default_shortcuts() -> BTreeMap<String, String> {
    [("F1", "Store"), ("F2", "Update"), ("F3", "Edit"), ("F4", "Delete"), ("F5", "Move"), ("F6", "Copy"), ("F7", "Assign"), ("F8", "Label"), ("F9", "Blind"), ("F10", "Highlight"), ("F12", "Back!")]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn function_key(key: egui::Key) -> bool {
    let name = key.name();
    name.len() > 1 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit())
}

/// How a key with its modifiers is written: Ctrl+Shift+S, F5…
fn combo(key: egui::Key, modifiers: egui::Modifiers) -> String {
    let mut text = String::new();
    if modifiers.ctrl || modifiers.command {
        text.push_str("Ctrl+");
    }
    if modifiers.alt {
        text.push_str("Alt+");
    }
    if modifiers.shift {
        text.push_str("Shift+");
    }
    text.push_str(key.name());
    text
}

fn presses(input: &egui::InputState) -> Vec<(egui::Key, egui::Modifiers)> {
    input.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }).collect()
}

/// The bar at the top of the Setup pages; with `close` an X goes back to the Setup home.
fn setup_bar(ui: &mut Ui, title: &str, close: bool) -> bool {
    let mut closed = false;
    egui::Frame::new().fill(ACCENT).corner_radius(crate::theme::round_u8(4)).inner_margin(egui::Margin::symmetric(14, 6)).show(ui, |ui| {
        // A fixed height: a centred layout would stretch over the whole page below.
        let width = ui.available_width();
        ui.allocate_ui_with_layout(vec2(width, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(vec2(width, 36.0));
            ui.label(RichText::new(title).size(17.0).strong().color(INK));
            if close {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| closed = super::close_x(ui));
            }
        });
    });
    closed
}

impl Console {
    /// Setup opens on its home: what belongs to the show on the left, to this console on the right.
    pub(super) fn setup_home(&mut self, ui: &mut Ui) {
        setup_bar(ui, "Setup", false);
        ui.add_space(14.0);
        let show = self.show.name.clone();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            self.setup_column(ui, "Show", &show, &[
                (SetupTab::Fixtures, "Patch & Fixture Schedule"),
                (SetupTab::Output, "Output Configuration"),
                (SetupTab::RemoteInputs, "Remote Inputs Setup"),
                (SetupTab::AutoCreate, "Auto Create"),
                (SetupTab::General, "Show Settings"),
            ]);
            self.setup_column(ui, "Console", &format!("v{VERSION}"), &[
                (SetupTab::DateTime, "Date & Time"),
                (SetupTab::SoftwareUpdate, "Software Update"),
                (SetupTab::Backups, "Backups"),
                (SetupTab::Webserver, "Webserver"),
                (SetupTab::Shortcuts, "Edit Keyboard Shortcuts"),
                (SetupTab::Themes, "Themes"),
            ]);
        });
    }

    fn setup_column(&mut self, ui: &mut Ui, title: &str, detail: &str, items: &[(SetupTab, &str)]) {
        ui.vertical(|ui| {
            ui.set_width(260.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            egui::Frame::new().fill(PANEL2()).stroke(Stroke::new(1.5, ACCENT)).corner_radius(crate::theme::round_u8(4)).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_width(244.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(title).size(17.0).strong().color(ACCENT));
                    ui.label(RichText::new(detail).size(14.0).color(TEXT()));
                });
            });
            for (tab, name) in items {
                let button = egui::Button::new(RichText::new(*name).size(15.0).color(TEXT())).fill(BG()).stroke(Stroke::new(1.0, ACCENT.gamma_multiply(0.7))).min_size(vec2(260.0, 48.0));
                let response = ui.add(button);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
                if response.clicked() {
                    self.setup_tab = *tab;
                    self.confirm = None;
                }
            }
        });
    }

    /// A Setup page under its bar; the X goes back to the home.
    pub(super) fn setup_page(&mut self, ui: &mut Ui) {
        let tab = self.setup_tab;
        if setup_bar(ui, &tab.path(), true) {
            self.setup_tab = SetupTab::Home;
            self.confirm = None;
            self.shortcut_capture = None;
            return;
        }
        ui.add_space(10.0);
        match tab {
            SetupTab::Home => {}
            // Pages without a list of their own scroll as a whole, so nothing is cut off on a short screen.
            SetupTab::General => self.setup_scrolled(ui, Self::setup_general),
            SetupTab::Fixtures => self.setup_fixtures(ui),
            SetupTab::Output => self.setup_output(ui),
            SetupTab::Backups => self.setup_scrolled(ui, Self::setup_backups),
            SetupTab::Webserver => self.setup_scrolled(ui, Self::setup_webserver),
            SetupTab::RemoteInputs => self.setup_scrolled(ui, Self::setup_remote_inputs),
            SetupTab::AutoCreate => self.setup_auto_create(ui),
            SetupTab::DateTime => self.setup_scrolled(ui, Self::setup_date_time),
            SetupTab::SoftwareUpdate => self.setup_update(ui),
            SetupTab::Shortcuts => self.setup_shortcuts(ui),
            SetupTab::Themes => self.setup_scrolled(ui, Self::setup_themes),
        }
    }

    fn setup_scrolled(&mut self, ui: &mut Ui, page: fn(&mut Self, &mut Ui)) {
        egui::ScrollArea::vertical().id_salt(("setup-page", self.setup_tab.path())).auto_shrink([false, false]).show(ui, |ui| page(self, ui));
    }

    fn setup_update(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(format!("Installed: v{VERSION}")).size(20.0).strong());
        ui.add_space(6.0);
        ui.label(RichText::new("Versions vX.Y.Z are hotfixes: they replace this installation and break nothing. Versions vX.Y install in a folder of their own next to this one, so the shows of older versions keep opening where they were made.").color(DIM()));
        ui.add_space(10.0);
        let state = self.updater.state();
        let busy = matches!(state, UpdateState::Checking | UpdateState::Downloading(_));
        if ui.add_enabled(!busy, egui::Button::new(RichText::new("Check for updates").size(15.0)).min_size(vec2(220.0, 48.0))).clicked() {
            self.updater.check(ui.ctx());
        }
        ui.add_space(10.0);
        match state {
            UpdateState::Idle => {}
            UpdateState::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking…");
                });
            }
            UpdateState::UpToDate(tag) => {
                ui.label(RichText::new(format!("This is the latest version ({tag})")).size(16.0).color(crate::theme::GREEN));
            }
            UpdateState::Available(release) => {
                let how = if release.hotfix { "hotfix: it replaces this installation" } else { "new version: it installs apart, this one and its shows stay" };
                ui.label(RichText::new(format!("{} available · {how}", release.tag)).size(17.0).color(ACCENT));
                if !release.notes.trim().is_empty() {
                    egui::ScrollArea::vertical().id_salt("release-notes").max_height(200.0).show(ui, |ui| {
                        ui.label(RichText::new(&release.notes).color(TEXT()));
                    });
                }
                match &release.asset {
                    Some((name, _)) => {
                        if ui.add(egui::Button::new(RichText::new(format!("Download and install  ·  {name}")).size(15.0).color(INK)).fill(ACCENT).min_size(vec2(320.0, 48.0))).clicked() {
                            self.updater.install(release.clone(), ui.ctx());
                        }
                    }
                    None => {
                        ui.label(RichText::new("This release has no file for this computer yet").color(ERROR));
                    }
                }
            }
            UpdateState::Downloading(release) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Downloading and installing {}…", release.tag));
                });
            }
            UpdateState::Done(text) => {
                ui.label(RichText::new(text).size(16.0).color(crate::theme::GREEN));
            }
            UpdateState::Failed(error) => {
                ui.label(RichText::new(error).color(ERROR));
            }
        }
    }

    fn setup_shortcuts(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Keys of the computer keyboard that press console keys. F keys and Ctrl / Alt shortcuts work even while typing in the command line.").color(DIM()));
        });
        ui.add_space(6.0);
        if ui.add(egui::Button::new(RichText::new("Defaults").size(15.0)).min_size(vec2(140.0, 44.0))).clicked() {
            self.settings.shortcuts = default_shortcuts();
            self.shortcut_capture = None;
        }
        // Waiting for a key: the next one pressed is bound (Escape cancels).
        if let Some(target) = self.shortcut_capture.clone() {
            for (key, modifiers) in ui.input(presses) {
                if key == egui::Key::Escape {
                    self.shortcut_capture = None;
                    break;
                }
                let text = combo(key, modifiers);
                self.settings.shortcuts.insert(text, target.clone());
                self.shortcut_capture = None;
                break;
            }
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("shortcuts").show(ui, |ui| {
            egui::Grid::new("shortcut-table").striped(true).spacing(vec2(10.0, 4.0)).show(ui, |ui| {
                for key in BINDABLE {
                    ui.label(RichText::new(key).size(15.0).strong());
                    let bound: Vec<String> = self.settings.shortcuts.iter().filter(|(_, k)| k.as_str() == key).map(|(combo, _)| combo.clone()).collect();
                    let waiting = self.shortcut_capture.as_deref() == Some(key);
                    let text = if waiting { "Press a key…".to_string() } else if bound.is_empty() { "—".to_string() } else { bound.join("   ") };
                    ui.label(RichText::new(text).monospace().size(15.0).color(if waiting { ACCENT } else { TEXT() }));
                    let set = ui.add(egui::Button::new(RichText::new("Set").size(14.0)).stroke(Stroke::new(1.0, if waiting { ACCENT } else { LINE() })).min_size(vec2(70.0, 34.0)));
                    set.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Set {key}")));
                    if set.clicked() {
                        self.shortcut_capture = if waiting { None } else { Some(key.to_string()) };
                    }
                    let clear = ui.add_enabled(!bound.is_empty(), egui::Button::new(RichText::new("Clear").size(14.0)).min_size(vec2(70.0, 34.0)));
                    clear.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Clear {key}")));
                    if clear.clicked() {
                        self.settings.shortcuts.retain(|_, k| k.as_str() != key);
                    }
                    ui.end_row();
                }
            });
        });
    }

    /// The keyboard shortcuts press their console keys.
    pub(super) fn shortcut_keys(&mut self, ctx: &egui::Context) {
        if self.shortcut_capture.is_some() || self.modal_open() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let pressed: Vec<String> = ctx.input(presses).into_iter().filter(|(key, m)| !typing || m.ctrl || m.alt || m.command || function_key(*key)).map(|(key, m)| combo(key, m)).collect();
        for text in pressed {
            if let Some(key) = self.settings.shortcuts.get(&text).cloned() {
                self.console_key(&key);
            }
        }
    }
}

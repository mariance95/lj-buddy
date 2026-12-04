use std::path::{Path, PathBuf};

use egui::{Align2, FontId, Id, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

use super::setup::{Entry, Field, big_button, choice_button};
use super::{Console, Main};
use crate::file::{self, BackupSettings, Common, Document, EffectList, FixtureList};
use crate::screens::{FaderScreen, Page};
use crate::show::{DRAFT, HistoryEntry, Show};
use crate::theme::{ACCENT, DIM, ERROR, LINE, PANEL2, PANEL3, RED, TEXT};

pub(super) const SAVE_WIDTH: f32 = 100.0;
pub(super) const SETUP_WIDTH: f32 = 96.0;
const DOUBLE_TAP: f64 = 0.35;
const HISTORY_LIMIT: usize = 1000;

pub(super) fn timestamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H-%M-%S").to_string()
}

fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(file::EXTENSION) || e.eq_ignore_ascii_case("zip")) { path } else { path.with_extension(file::EXTENSION) }
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 { format!("{:.1} MB", bytes as f64 / 1048576.0) } else { format!("{:.0} KB", bytes as f64 / 1024.0) }
}

impl Console {
    pub(super) fn sync_page(&mut self) {
        let device = self.device;
        let page = self.pages.entry(self.page).or_insert_with(|| Page::new(self.page));
        *page.screens_for_mut(device) = self.screens.clone();
    }

    pub(super) fn document(&mut self) -> Document {
        self.sync_page();
        Document {
            common: Common {
                name: self.show.name.clone(),
                grid: self.settings.grid,
                page: self.page,
                pages: self.pages.clone(),
                fader_screens: self.fader_screens.clone(),
                views: self.show.views.clone(),
                backups: self.backups,
                styles: self.show.styles.clone(),
                pool_colours: self.show.pool_colours.clone(),
                devices: self.show.devices,
                actions: self.show.actions.clone(),
            },
            connection: self.settings.output.clone(),
            fixtures: FixtureList { groups: self.show.groups.clone(), fixtures: self.show.fixtures.clone(), pool_groups: self.show.pool_groups.clone(), types: self.show.types.clone() },
            sequences: file::Document::split_sequences(&self.show.sequences).0,
            cues: file::Document::split_sequences(&self.show.sequences).1,
            presets: self.show.pools.clone(),
            effects: EffectList { effects: self.show.effects.iter().filter(|e| e.id != DRAFT).cloned().collect(), forms: self.show.forms.clone() },
            history: self.show.history.clone(),
        }
    }

    pub(super) fn apply_document(&mut self, document: Document) {
        let sequences = document.join_sequences();
        let Document { common, connection, fixtures, presets, effects, history, .. } = document;
        let mut show = Show::empty(&common.name);
        show.groups = fixtures.groups;
        show.fixtures = fixtures.fixtures;
        show.pool_groups = fixtures.pool_groups;
        show.types = fixtures.types;
        show.pools = presets;
        show.effects = effects.effects;
        show.forms = effects.forms;
        show.views = common.views;
        show.history = history;
        show.sequences = sequences;
        show.styles = common.styles;
        show.pool_colours = common.pool_colours;
        show.devices = common.devices;
        show.actions = common.actions;
        show.normalize();
        self.show = show;
        self.settings.grid = common.grid;
        self.settings.output = connection;
        self.pages = common.pages;
        self.page = common.page.max(1);
        self.pages.entry(self.page).or_insert_with(|| Page::new(self.page));
        self.device = crate::screens::Device::Console;
        self.screens = self.pages[&self.page].screens.clone();
        self.fader_screens = common.fader_screens;
        self.backups = common.backups;
        self.main = Main::Grid;
        self.playback.clear();
        self.current = 0;
        self.effect_edit = None;
        self.effect_slot = None;
        self.menu = None;
        self.drag = None;
    }

    pub(super) fn record(&mut self, command: &str) {
        let result = match &self.message {
            Ok(text) | Err(text) => text.clone(),
        };
        self.show.history.push(HistoryEntry { time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), command: command.into(), result });
        if self.show.history.len() > HISTORY_LIMIT {
            self.show.history.remove(0);
        }
    }

    pub(super) fn save_to(&mut self, path: &Path) -> Result<(), String> {
        let path = with_extension(path.to_path_buf());
        if let Some(stem) = path.file_stem() {
            self.show.name = stem.to_string_lossy().into_owned();
        }
        let document = self.document();
        file::save(&path, &document).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
        self.message = Ok(format!("Saved {} ({})", path.display(), size_label(file::file_size(&path))));
        self.path = Some(path);
        Ok(())
    }

    pub(super) fn open_from(&mut self, path: &Path, folder: &str) -> Result<(), String> {
        let document = file::load(path, folder)?;
        self.apply_document(document);
        self.path = Some(path.to_path_buf());
        self.message = Ok(format!("Opened {}", path.display()));
        Ok(())
    }

    pub(super) fn backup_path(&self) -> PathBuf {
        self.path.clone().unwrap_or_else(|| file::shows_folder().join(format!("Autosave.{}", file::EXTENSION)))
    }

    pub(super) fn backup_now(&mut self) -> Result<PathBuf, String> {
        let path = self.backup_path();
        let document = self.document();
        file::add_backup(&path, &document, &timestamp(), self.backups.limit).map_err(|e| format!("Backup failed: {e}"))?;
        Ok(path)
    }

    fn save_show(&mut self) {
        let result = match self.path.clone() {
            Some(path) => self.save_to(&path),
            None => {
                self.save_as();
                return;
            }
        };
        if let Err(error) = result {
            self.message = Err(error);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_as(&mut self) {
        let folder = file::shows_folder();
        let _ = std::fs::create_dir_all(&folder);
        let picked = rfd::FileDialog::new()
            .set_title("Save show as")
            .set_directory(&folder)
            .set_file_name(format!("{}.{}", self.show.name, file::EXTENSION))
            .add_filter("LJ Buddy show", &[file::EXTENSION])
            .save_file();
        if let Some(path) = picked
            && let Err(error) = self.save_to(&path)
        {
            self.message = Err(error);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_show(&mut self) {
        let folder = file::shows_folder();
        let _ = std::fs::create_dir_all(&folder);
        let picked = rfd::FileDialog::new().set_title("Open show").set_directory(&folder).add_filter("LJ Buddy show", &[file::EXTENSION, "zip"]).pick_file();
        if let Some(path) = picked
            && let Err(error) = self.open_from(&path, file::SHOW)
        {
            self.message = Err(error);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn save_as(&mut self) {
        self.message = Err("Shows are saved on the console".into());
    }

    #[cfg(target_arch = "wasm32")]
    fn open_show(&mut self) {
        self.message = Err("Shows are opened on the console".into());
    }

    pub(super) fn new_show(&mut self) {
        let mut pages = std::collections::BTreeMap::new();
        pages.insert(1, Page::new(1));
        let document = Document {
            common: Common { name: "New show".into(), grid: self.settings.grid, page: 1, pages, fader_screens: vec![FaderScreen::faders()], backups: self.backups, ..Default::default() },
            presets: Show::empty("").pools,
            ..Default::default()
        };
        self.apply_document(document);
        self.show.views = Show::empty("").views;
        self.path = None;
        self.message = Ok("New show".into());
    }

    pub(super) fn setup_button(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(vec2(SETUP_WIDTH, 56.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Setup"));
        let open = self.setup_open;
        let (fill, ink) = if open { (ACCENT, crate::theme::BG) } else { (PANEL2, TEXT) };
        ui.painter().rect(rect, 6.0, fill, Stroke::new(1.0, if open { ACCENT } else { LINE }), StrokeKind::Inside);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Setup", FontId::proportional(16.0), ink);
        if response.clicked() {
            self.setup_open = !self.setup_open;
            self.menu = None;
        }
    }

    pub(super) fn save_button(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        let (rect, response) = ui.allocate_exact_size(vec2(SAVE_WIDTH, 56.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Save"));
        self.save_button_rect = rect;
        let painter = ui.painter();
        let open = self.save_menu;
        painter.rect(rect, 6.0, if open { PANEL3 } else { PANEL2 }, Stroke::new(1.0, if open { ACCENT } else { LINE }), StrokeKind::Inside);
        painter.text(rect.center_top() + vec2(0.0, 9.0), Align2::CENTER_TOP, "Save", FontId::proportional(16.0), TEXT);
        let saved = if self.path.is_some() { self.show.name.clone() } else { "not saved".into() };
        painter.with_clip_rect(rect.shrink(4.0)).text(rect.center_bottom() + vec2(0.0, -8.0), Align2::CENTER_BOTTOM, saved, FontId::monospace(10.0), DIM);
        if response.clicked() {
            match self.save_tap.take() {
                Some(first) if now - first < DOUBLE_TAP => {
                    self.save_menu = false;
                    self.message = self.backup_now().map(|path| format!("Quick backup in {}", path.display()));
                }
                _ => self.save_tap = Some(now),
            }
        }
        if let Some(first) = self.save_tap {
            if now - first >= DOUBLE_TAP {
                self.save_tap = None;
                self.save_menu = !self.save_menu;
            } else {
                ui.ctx().request_repaint();
            }
        }
    }

    pub(super) fn save_menu(&mut self, ctx: &egui::Context) {
        if !self.save_menu {
            return;
        }
        let mut chosen = None;
        let anchor = self.save_button_rect;
        let area = egui::Area::new(Id::unique("save-menu")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(anchor.right_bottom() + vec2(0.0, 6.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(260.0);
                let place = self.path.as_ref().map_or("Not saved yet".to_string(), |p| p.display().to_string());
                ui.label(RichText::new(place).size(11.0).color(DIM));
                for action in ["New show", "Open show", "Save show", "Save show as"] {
                    if ui.add(egui::Button::new(RichText::new(action).size(16.0)).min_size(vec2(260.0, 52.0))).clicked() {
                        chosen = Some(action);
                    }
                }
                ui.label(RichText::new("Tap Save twice for a quick backup").size(11.0).color(DIM));
            });
        });
        if let Some(action) = chosen {
            self.save_menu = false;
            match action {
                "New show" => self.confirm_new = true,
                "Open show" => self.open_show(),
                "Save show" => self.save_show(),
                _ => self.save_as(),
            }
        } else if ctx.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && !area.response.rect.contains(pos)
            && !anchor.contains(pos)
        {
            self.save_menu = false;
        }
    }

    pub(super) fn auto_backup(&mut self, ctx: &egui::Context, now: f64) {
        let every = self.backups.minutes.max(1) as f64 * 60.0;
        if now - self.last_backup >= every {
            self.last_backup = now;
            if let Err(error) = self.backup_now() {
                self.message = Err(error);
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((self.last_backup + every - now).max(1.0)));
    }

    pub(super) fn confirm_dialogs(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_exit = true;
        }
        let dialogs = [
            (self.confirm_exit, "Exit LJ Buddy?", "Anything not saved stays in the automatic backups.", "Exit"),
            (self.confirm_new, "Create a new show?", "The open show closes. Save it first if you want to keep changes.", "New show"),
        ];
        for (index, (open, title, note, action)) in dialogs.into_iter().enumerate() {
            if !open {
                continue;
            }
            let mut decided = None;
            let modal = egui::Modal::new(Id::unique(("confirm", index))).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(20.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::close_x(ui) {
                            decided = Some(false);
                        }
                    });
                });
                ui.label(RichText::new(note).color(DIM));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new(action).size(16.0).strong().color(TEXT)).fill(RED).min_size(vec2(160.0, 52.0))).clicked() {
                        decided = Some(true);
                    }
                    if big_button(ui, "Cancel", vec2(160.0, 52.0)).clicked() {
                        decided = Some(false);
                    }
                });
            });
            let decided = decided.or(modal.should_close().then_some(false));
            match (index, decided) {
                (0, Some(true)) => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                (1, Some(true)) => self.new_show(),
                _ => {}
            }
            if decided.is_some() {
                if index == 0 {
                    self.confirm_exit = false;
                } else {
                    self.confirm_new = false;
                }
            }
        }
    }

    pub(super) fn setup_backups(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Backups").size(20.0).strong());
        ui.label(RichText::new("Every save keeps the previous save as a backup. Automatic backups go inside the same .buddy file (a zip you can open with WinRAR).").color(DIM));
        ui.add_space(8.0);
        let BackupSettings { minutes, limit } = self.backups;
        egui::Grid::new("backup-settings").spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.label(RichText::new("Every").size(15.0));
            let field = choice_button(ui, format!("{minutes} min"), "Backup minutes".into(), vec2(160.0, 48.0));
            let steps = super::setup::value_steps(ui, &field);
            if steps != 0.0 {
                self.backups.minutes = (minutes as f32 + steps).clamp(1.0, 240.0) as _;
            }
            if field.clicked() {
                self.entry = Some(Entry::numbers(Field::BackupMinutes, "Minutes between automatic backups", minutes.to_string()));
            }
            ui.end_row();
            ui.label(RichText::new("Keep").size(15.0));
            let field = choice_button(ui, format!("{limit} backups"), "Backup limit".into(), vec2(160.0, 48.0));
            let steps = super::setup::value_steps(ui, &field);
            if steps != 0.0 {
                self.backups.limit = (limit as f32 + steps).clamp(1.0, file::MAX_BACKUPS as f32) as _;
            }
            if field.clicked() {
                self.entry = Some(Entry::numbers(Field::BackupLimit, format!("Backups to keep (1 to {})", file::MAX_BACKUPS), limit.to_string()));
            }
            ui.end_row();
        });
        if limit > file::HEAVY_BACKUPS {
            ui.label(RichText::new(format!("Each backup is a full copy of the show, so with {limit} backups the show file can get heavy and slower to save.")).color(ERROR));
        }
        ui.add_space(10.0);
        let path = self.backup_path();
        ui.label(RichText::new(format!("{}  ·  {}", path.display(), size_label(file::file_size(&path)))).monospace().color(DIM));
        let list = file::backups(&path).unwrap_or_default();
        if list.is_empty() {
            ui.label(RichText::new("No backups yet").color(DIM));
            return;
        }
        let mut restore = None;
        egui::ScrollArea::vertical().id_salt("backups").show(ui, |ui| {
            for folder in &list {
                ui.horizontal(|ui| {
                    let name = if folder == file::LAST_SAVE { "Previous save".to_string() } else { folder.trim_start_matches("autosave/").to_string() };
                    ui.add_sized(vec2(260.0, 44.0), egui::Label::new(RichText::new(name).monospace().size(14.0)));
                    if big_button(ui, "Restore", vec2(120.0, 44.0)).clicked() {
                        restore = Some(folder.clone());
                    }
                });
            }
        });
        if let Some(folder) = restore {
            let keep = self.path.clone();
            match self.open_from(&path, &folder) {
                Ok(()) => {
                    self.path = keep;
                    self.message = Ok("Backup restored. Save to keep it as the show.".into());
                }
                Err(error) => self.message = Err(error),
            }
        }
    }
}

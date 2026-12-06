use egui::{Id, Layout, RichText, vec2};

use super::Console;
use super::setup::big_button;
use crate::library::FixtureType;
use crate::theme::{DIM, ERROR, GREEN};

impl Console {
    fn import_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let fixture = FixtureType::read(bytes).map_err(|e| format!("{name}: {e}"))?;
        let key = fixture.key();
        let new = self.show.import_type(fixture);
        Ok(if new { format!("{key} imported") } else { format!("{key} updated") })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn import_fixture_files(&mut self) {
        let Some(paths) = rfd::FileDialog::new().add_filter("LJ Buddy fixture", &["json"]).set_title("Import fixture types").pick_files() else { return };
        self.checkpoint();
        let mut done = Vec::new();
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let result = std::fs::read(&path).map_err(|e| format!("{name}: {e}")).and_then(|bytes| self.import_bytes(&name, &bytes));
            match result {
                Ok(text) => done.push(text),
                Err(error) => {
                    self.message = Err(error);
                    return;
                }
            }
        }
        self.message = Ok(done.join(" · "));
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn import_fixture_files(&mut self) {
        self.message = Err("Fixtures are imported on the console".into());
    }

    fn library_files(&self) -> Vec<(String, Result<String, String>, std::path::PathBuf)> {
        let Some(folder) = crate::library::library_folder() else { return Vec::new() };
        let _ = std::fs::create_dir_all(&folder);
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect())
            .unwrap_or_default();
        files.sort();
        files
            .into_iter()
            .map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let key = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| FixtureType::read(&b)).map(|t| t.key());
                (name, key, path)
            })
            .collect()
    }

    pub(super) fn library_dialog(&mut self, ctx: &egui::Context) {
        if !self.library_open {
            return;
        }
        let files = self.library_files();
        let folder = crate::library::library_folder().map(|p| p.display().to_string()).unwrap_or_default();
        let mut import = None;
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("fixture-library")).show(ctx, |ui| {
            super::steady(ui, "fixture-library", |ui| {
                ui.set_width(620.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Fixture library").size(18.0).strong());
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| close = super::close_x(ui));
                });
                ui.label(RichText::new(format!("Put LJ Buddy fixture files (.json, made with the Fixture Converter) in {folder}. Imported types are saved inside the show.")).color(DIM()));
                ui.add_space(6.0);
                if files.is_empty() {
                    ui.label(RichText::new("The library folder is empty").color(DIM()).size(15.0));
                }
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (name, key, path) in &files {
                        ui.horizontal(|ui| {
                            ui.set_min_height(44.0);
                            match key {
                                Ok(key) => {
                                    let in_show = self.show.types.iter().any(|t| t.key() == *key);
                                    ui.label(RichText::new(key).size(15.0));
                                    if in_show {
                                        ui.label(RichText::new("in show").color(GREEN));
                                    }
                                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                        let response = big_button(ui, if in_show { "Update" } else { "Import" }, vec2(110.0, 40.0));
                                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Import {key}")));
                                        if response.clicked() {
                                            import = Some((name.clone(), path.clone()));
                                        }
                                    });
                                }
                                Err(error) => {
                                    ui.label(RichText::new(format!("{name}: {error}")).color(ERROR));
                                }
                            }
                        });
                    }
                });
            })
        });
        if let Some((name, path)) = import {
            self.checkpoint();
            self.message = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| self.import_bytes(&name, &bytes));
        }
        if close || modal.should_close() {
            self.library_open = false;
        }
    }
}

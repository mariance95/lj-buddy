#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod command;
mod effects;
mod file;
mod output;
mod playback;
mod screens;
mod show;
mod theme;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LJ Buddy")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([1000.0, 600.0])
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "LJ Buddy",
        options,
        Box::new(|creation| {
            theme::apply(&creation.egui_ctx);
            Ok(Box::new(ui::Console::new(creation.storage)))
        }),
    )
}

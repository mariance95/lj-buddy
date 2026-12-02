#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod command;
mod effects;
mod file;
mod library;
mod output;
mod playback;
mod screens;
mod show;
mod theme;
mod ui;
#[cfg(not(target_arch = "wasm32"))]
mod web;

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().expect("window").document().expect("document");
        let canvas = document.get_element_by_id("console").expect("canvas").dyn_into::<web_sys::HtmlCanvasElement>().expect("canvas element");
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|creation| {
                    theme::apply(&creation.egui_ctx);
                    Ok(Box::new(ui::Console::new(creation.storage)))
                }),
            )
            .await;
        if let Err(error) = result {
            web_sys::console::error_1(&error);
        }
    });
}

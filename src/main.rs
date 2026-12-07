#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod command;
mod effects;
mod extras;
mod file;
mod library;
mod output;
mod playback;
mod screens;
mod show;
mod theme;
mod ui;
#[cfg(not(target_arch = "wasm32"))]
mod splash;
#[cfg(not(target_arch = "wasm32"))]
mod transmit;
#[cfg(not(target_arch = "wasm32"))]
mod web;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LJ Buddy")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([1000.0, 600.0])
            .with_maximized(true)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "LJ Buddy",
        options,
        Box::new(|creation| {
            theme::apply(&creation.egui_ctx);
            #[cfg(windows)]
            touch_holds_stay_pressed(creation);
            Ok(Box::new(splash::Launcher::new()))
        }),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn app_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/lj-buddy.png")) {
        Ok(image) => {
            let image = image.into_rgba8();
            egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() }
        }
        Err(_) => egui::IconData::default(),
    }
}

#[cfg(windows)]
fn touch_holds_stay_pressed(creation: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = creation.window_handle() else { return };
    let RawWindowHandle::Win32(window) = handle.as_raw() else { return };
    let name: Vec<u16> = "MicrosoftTabletPenServiceProperty\0".encode_utf16().collect();
    unsafe {
        let atom = windows_sys::Win32::System::DataExchange::GlobalAddAtomW(name.as_ptr());
        windows_sys::Win32::UI::WindowsAndMessaging::SetPropW(window.hwnd.get() as _, name.as_ptr(), 1usize as _);
        windows_sys::Win32::System::DataExchange::GlobalDeleteAtom(atom);
    }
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

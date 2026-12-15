//! MLEQ (machine-learned EQ): find a headphone EQ by blind A/B preference.

// No console window behind the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod decode;
mod engine;
mod icon;

const ICON_SIZE: usize = 512;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("MLEQ")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([800.0, 560.0])
            // Without an icon, eframe replaces the bundle's icon with its own (the egui
            // logo) right after launch.
            .with_icon(std::sync::Arc::new(eframe::egui::IconData {
                rgba: icon::icon(ICON_SIZE),
                width: ICON_SIZE as u32,
                height: ICON_SIZE as u32,
            })),
        ..Default::default()
    };
    eframe::run_native("MLEQ", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

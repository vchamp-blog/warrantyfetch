#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
//! WarrantyFetch: query Dell warranty entitlements for one or more service tags.

mod app;
mod config;
mod creds;
mod dell;
mod export;
mod logging;
mod model;
mod parse;
mod service_levels;
mod theme;

use log::info;

fn main() -> eframe::Result<()> {
    let log_path = logging::init();
    info!("{} {} starting on {} {}", app::APP_NAME, env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);

    let icon = egui::IconData { rgba: include_bytes!("../assets/logo_256.rgba").to_vec(), width: 256, height: 256 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{} — Dell Warranty & Service Level Lookup", app::APP_NAME))
            .with_app_id("warrantyfetch")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([960.0, 620.0])
            .with_icon(icon)
            .with_drag_and_drop(true),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(app::APP_NAME, options, Box::new(move |cc| Ok(Box::new(app::WarrantyFetchApp::new(cc, log_path)))))
}

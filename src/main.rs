mod core;
mod ui;

use crate::{core::monitor::Monitor, ui::App};
use eframe::egui;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    // created before the window, so a startup failure is reported by main
    let monitor = Monitor::new()?;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Tusk",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, monitor)))),
    )?;

    Ok(())
}

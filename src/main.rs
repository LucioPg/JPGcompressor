mod app;
mod utils;

use app::CompressorApp;
use egui::IconData;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_drag_and_drop(true)
            .with_icon(IconData {
                rgba: Vec::new(), // Will use default if empty
                width: 0,
                height: 0,
            }),
        ..Default::default()
    };

    eframe::run_native(
        "JPEG Compressor",
        options,
        Box::new(|_cc| Ok(Box::new(CompressorApp::default()))),
    )
}

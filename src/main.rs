#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod utils;

use app::CompressorApp;
use egui::IconData;
use image::GenericImageView;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_drag_and_drop(true)
            .with_icon(load_window_icon()), // <-- Carica e imposta l'icona
        ..Default::default()
    };

    eframe::run_native(
        "JPEG Compressor",
        options,
        Box::new(|_cc| Ok(Box::new(CompressorApp::default()))),
    )
}

fn load_window_icon() -> egui::IconData {
    // Prova a caricare l'icona PNG incorporata nell'eseguibile
    let icon_data = include_bytes!("../icons/app.png");

    match image::load_from_memory(icon_data) {
        Ok(image) => {
            println!("Icona caricata da risorsa incorporata");
            return process_image(image);
        }
        Err(e) => {
            println!("Errore caricamento icona incorporata: {}", e);
            println!("Uso icona di fallback");
        }
    }

    // Fallback: icona vuota (userà il default del sistema)
    IconData::default()
}

fn process_image(image: image::DynamicImage) -> egui::IconData {
    let (width, height) = image.dimensions();
    println!("Icona caricata: {}x{} pixel", width, height);

    // Verifica che sia quadrata
    if width != height {
        println!("Attenzione: l'icona non è quadrata! {}x{}", width, height);
    }

    // Verifica che le dimensioni siano multiple di 4
    if width % 4 != 0 || height % 4 != 0 {
        println!("Attenzione: le dimensioni non sono multiple di 4! {}x{}", width, height);
    }

    let rgba_image = image.into_rgba8();
    let (width, height) = rgba_image.dimensions();

    let icon_data = IconData {
        rgba: rgba_image.into_raw(),
        width,
        height,
    };

    println!("IconData creata: {}x{} con {} byte RGBA",
            icon_data.width, icon_data.height, icon_data.rgba.len());

    icon_data
}

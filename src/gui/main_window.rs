use eframe::egui::{self, Color32, Stroke};
use std::thread;
use crate::app::{FileInfo, FileStatus};
use crate::utils::file_dialog;

pub struct MainWindow {
    drag_over: bool,
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl MainWindow {
    pub fn new() -> Self {
        Self {
            drag_over: false,
        }
    }

    pub fn show(
        &mut self,
        app: &mut crate::app::CompressorApp,
        ctx: &egui::Context
    ) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("🖼️ JPEG Compressor");
            ui.add_space(20.0);

            // File selection area
            self.show_file_selection_area(app, ui);

            ui.add_space(20.0);

            // File list
            self.show_file_list(app, ui);

            ui.add_space(20.0);

            // Progress and controls
            self.show_progress_area(app, ui);
        });
    }

    fn show_file_selection_area(&mut self, app: &mut crate::app::CompressorApp, ui: &mut egui::Ui) {
        let frame = egui::Frame {
            fill: if self.drag_over {
                Color32::from_rgb(230, 240, 250)
            } else {
                Color32::from_rgb(240, 240, 240)
            },
            stroke: Stroke::new(2.0, Color32::from_rgb(150, 150, 150)),
            inner_margin: egui::Margin::same(20.0),
            ..Default::default()
        };

        egui::CentralPanel::default().frame(frame).show_inside(ui, |ui| {
            ui.vertical_centered(|ui| {
                if self.drag_over {
                    ui.label(egui::RichText::new("📁 Release to add files").size(18.0));
                } else {
                    ui.label(egui::RichText::new("📁 Drag & Drop JPEG files here").size(16.0));
                    ui.add_space(10.0);
                    ui.label("or");
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        if ui.button("📂 Select Files").clicked() {
                            if let Some(paths) = file_dialog::select_files() {
                                for path in paths {
                                    if let Ok(metadata) = std::fs::metadata(&path) {
                                        app.files.push(FileInfo {
                                            path,
                                            original_size: metadata.len(),
                                            compressed_size: None,
                                            status: FileStatus::Pending,
                                        });
                                    }
                                }
                            }
                        }

                        if ui.button("📁 Select Folder").clicked() {
                            if let Some(folder_path) = file_dialog::select_folder() {
                                // Scan folder for JPEG files
                                if let Ok(entries) = std::fs::read_dir(&folder_path) {
                                    for entry in entries.flatten() {
                                        let path = entry.path();
                                        if path.is_file() {
                                            if let Some(ext) = path.extension() {
                                                if ext == "jpg" || ext == "jpeg" {
                                                    if let Ok(metadata) = std::fs::metadata(&path) {
                                                        app.files.push(FileInfo {
                                                            path,
                                                            original_size: metadata.len(),
                                                            compressed_size: None,
                                                            status: FileStatus::Pending,
                                                        });
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            });
        });

        // Handle drag and drop
        self.handle_drag_drop(ui, app);
    }

    fn handle_drag_drop(&mut self, ui: &mut egui::Ui, app: &mut crate::app::CompressorApp) {
        let response = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
        self.drag_over = response.hovered() && ui.input(|i| !i.raw.hovered_files.is_empty());

        // Handle dropped files
        if response.hovered() {
            if let Some(dropped_files) = ui.input(|i| {
                if i.pointer.primary_released() {
                    Some(i.raw.hovered_files.clone())
                } else {
                    None
                }
            }) {
                for file in dropped_files {
                    if let Some(path) = file.path {
                        if path.is_file() {
                            if let Some(ext) = path.extension() {
                                if ext == "jpg" || ext == "jpeg" {
                                    if let Ok(metadata) = std::fs::metadata(&path) {
                                        app.files.push(FileInfo {
                                            path,
                                            original_size: metadata.len(),
                                            compressed_size: None,
                                            status: FileStatus::Pending,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn show_file_list(&self, app: &mut crate::app::CompressorApp, ui: &mut egui::Ui) {
        if app.files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No files selected").color(Color32::GRAY));
            });
            return;
        }

        ui.group(|ui| {
            ui.heading("Files to process:");
            ui.add_space(10.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (index, file) in app.files.iter_mut().enumerate() {
                    self.show_file_item(file, index, ui);
                }
            });
        });
    }

    fn show_file_item(&self, file: &mut FileInfo, _index: usize, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Status icon
            let status_icon = match file.status {
                FileStatus::Pending => "⏳",
                FileStatus::Processing => "⚙️",
                FileStatus::Completed => "✅",
                FileStatus::Error(_) => "❌",
            };
            ui.label(status_icon);

            // File name
            ui.label(egui::RichText::new(
                file.path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            ).strong());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Remove button
                if ui.button("🗑️").clicked() {
                    // TODO: Remove file from list
                }

                // File sizes
                if let Some(compressed_size) = file.compressed_size {
                    let reduction = (1.0 - compressed_size as f64 / file.original_size as f64) * 100.0;
                    ui.label(format!(
                        "{:.1}MB → {:.1}MB ({:.0}% reduction)",
                        file.original_size as f64 / 1024.0 / 1024.0,
                        compressed_size as f64 / 1024.0 / 1024.0,
                        reduction
                    ));
                } else {
                    ui.label(format!(
                        "{:.1}MB",
                        file.original_size as f64 / 1024.0 / 1024.0
                    ));
                }
            });
        });
    }

    pub fn show_progress_area(&mut self, app: &mut crate::app::CompressorApp, ui: &mut egui::Ui) {
        if app.processing {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Progress:");
                    ui.add(egui::ProgressBar::new(app.progress).show_percentage());
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!app.files.is_empty(), |ui| {
                    if ui.button("🚀 Process All").clicked() {
                        app.start_processing();
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("🗑️ Clear All").clicked() {
                        app.files.clear();
                    }
                });
            });
        }
    }
}
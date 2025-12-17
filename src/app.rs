use eframe::egui::{self, Color32, Stroke};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use crate::utils::file_dialog;
use image::{codecs::jpeg::JpegEncoder, ImageEncoder};
use rayon::prelude::*;

#[derive(Clone)]
pub struct JpegCompressor {
    quality: u8,
}

impl JpegCompressor {
    pub fn new() -> Self {
        Self { quality: 85 }
    }

    pub fn with_quality(quality: u8) -> Self {
        Self {
            quality: quality.clamp(1, 100)
        }
    }

    pub fn compress_file(&self, input_path: &PathBuf) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        // Read the original image using image crate
        let img = image::open(input_path)?;

        // Convert to RGB8 format for JPEG encoding
        let rgb_img = img.to_rgb8();

        // Create a buffer to hold compressed data
        let mut compressed_data = Vec::new();

        // Create a JPEG encoder with specified quality
        let encoder = JpegEncoder::new_with_quality(&mut compressed_data, self.quality);

        // Encode the image to JPEG format
        encoder.write_image(
            rgb_img.as_raw(),
            rgb_img.width(),
            rgb_img.height(),
            image::ExtendedColorType::Rgb8
        )?;

        println!("Compressed JPEG with quality {}: {} bytes", self.quality, compressed_data.len());

        Ok(compressed_data)
    }
}

pub struct CompressorApp {
    files: Vec<FileInfo>,
    processing: bool,
    progress: f32,
    compressor: JpegCompressor,
    receiver: Option<mpsc::Receiver<ProcessingMessage>>,
    total_files: usize,
    processed_files: usize,
}

#[derive(Debug, Clone)]
pub enum ProcessingMessage {
    Started(usize),
    Progress(usize, Result<u64, String>),
    Finished,
}

pub struct FileInfo {
    path: PathBuf,
    original_size: u64,
    compressed_size: Option<u64>,
    status: FileStatus,
}

#[derive(Debug, PartialEq)]
pub enum FileStatus {
    Pending,
    Processing,
    Completed,
    Error(String),
}

impl Default for CompressorApp {
    fn default() -> Self {
        Self::new()
    }
}

impl CompressorApp {
    pub fn new() -> Self {
        Self {
            files: Vec::new(),
            processing: false,
            progress: 0.0,
            compressor: JpegCompressor::new(),
            receiver: None,
            total_files: 0,
            processed_files: 0,
        }
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if let Ok(metadata) = std::fs::metadata(&path) {
                self.files.push(FileInfo {
                    path,
                    original_size: metadata.len(),
                    compressed_size: None,
                    status: FileStatus::Pending,
                });
            }
        }
    }

    fn start_processing(&mut self) {
        if self.files.is_empty() || self.processing {
            return;
        }

        self.processing = true;
        self.progress = 0.0;
        self.processed_files = 0;
        self.total_files = self.files.len();

        // Reset all file statuses
        for file in &mut self.files {
            file.status = FileStatus::Processing;
            file.compressed_size = None;
        }

        // Create channel for thread communication
        let (sender, receiver) = mpsc::channel::<ProcessingMessage>();
        self.receiver = Some(receiver);

        // Send initial message with total files
        sender.send(ProcessingMessage::Started(self.files.len())).ok();

        // Clone data for threads
        let compressor = Arc::new(self.compressor.clone());
        let files: Vec<(PathBuf, usize)> = self.files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect();

        // Handle single file case - spawn single dedicated thread
        if self.files.len() == 1 {
            let (path, index) = files[0].clone();
            thread::spawn(move || {
                let result = process_single_file_threaded(&path, &compressor);
                sender.send(ProcessingMessage::Progress(index, result)).ok();
                sender.send(ProcessingMessage::Finished).ok();
            });
            return;
        }

        // Handle multiple files case - spawn thread pool based on CPU cores
        let num_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(self.files.len())
            .max(1);

        // Spawn processing thread that will manage worker threads
        thread::spawn(move || {
            // Use rayon for parallel processing with optimal thread pool
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(num_threads)
                .build()
                .unwrap();

            pool.install(|| {
                files.into_par_iter().for_each(|(path, index)| {
                    let result = process_single_file_threaded(&path, &compressor);
                    sender.send(ProcessingMessage::Progress(index, result)).ok();
                });
            });

            // Send finished message
            sender.send(ProcessingMessage::Finished).ok();
        });
    }
}

fn process_single_file_threaded(
    input_path: &PathBuf,
    compressor: &Arc<JpegCompressor>
) -> Result<u64, String> {
    match process_single_file_internal(input_path, compressor) {
        Ok(size) => Ok(size),
        Err(e) => Err(e.to_string()),
    }
}

fn process_single_file_internal(
    input_path: &PathBuf,
    compressor: &JpegCompressor
) -> Result<u64, Box<dyn std::error::Error>> {
    // Create an output filename with _compressed suffix
    let mut compressed_path = input_path.clone();
    let file_stem = input_path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let extension = input_path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("jpg");

    compressed_path.set_file_name(format!("{}_compressed.{}", file_stem, extension));

    // Compress the file using mozjpeg
    let compressed_data = compressor.compress_file(input_path)?;

    // Write the compressed file
    std::fs::write(&compressed_path, compressed_data)?;

    // Get the size of the compressed file
    let compressed_size = std::fs::metadata(&compressed_path)?.len();

    println!("Compressed: {:?} -> {:?} ({} bytes)", input_path, compressed_path, compressed_size);

    Ok(compressed_size)
}


impl eframe::App for CompressorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for messages from processing threads
        let mut should_finish = false;
        if let Some(receiver) = &self.receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    ProcessingMessage::Started(total) => {
                        self.total_files = total;
                    }
                    ProcessingMessage::Progress(index, result) => {
                        if let Some(file) = self.files.get_mut(index) {
                            match result {
                                Ok(compressed_size) => {
                                    file.compressed_size = Some(compressed_size);
                                    file.status = FileStatus::Completed;
                                }
                                Err(error) => {
                                    file.status = FileStatus::Error(error);
                                }
                            }
                        }
                        self.processed_files += 1;
                        self.progress = self.processed_files as f32 / self.total_files as f32;
                    }
                    ProcessingMessage::Finished => {
                        should_finish = true;
                    }
                }
            }
        }

        if should_finish {
            self.processing = false;
            self.receiver = None;
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("🖼️ JPEG Compressor");
            ui.add_space(20.0);

            // 1. Button area (top)
            self.show_button_area(ui);

            ui.add_space(20.0);

            // 2. Drag and drop area (middle)
            self.show_drag_drop_area(ui);

            ui.add_space(20.0);

            // 3. File list area (bottom)
            self.show_file_list(ui);

            ui.add_space(20.0);

            // Progress and controls
            self.show_progress_area(ui);
        });

        // Request repaint if processing to update progress
        if self.processing {
            ctx.request_repaint();
        }
    }
}

impl CompressorApp {
    fn show_button_area(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("📂 Select Files").clicked() {
                if let Some(paths) = file_dialog::select_files() {
                    self.add_files(paths);
                }
            }

            if ui.button("📁 Select Folder").clicked() {
                if let Some(folder_path) = file_dialog::select_folder() {
                    if let Ok(entries) = std::fs::read_dir(&folder_path) {
                        let mut paths = Vec::new();
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_file() {
                                if let Some(ext) = path.extension() {
                                    if let Some(ext_str) = ext.to_str() {
                                        if ext_str.eq_ignore_ascii_case("jpg") || ext_str.eq_ignore_ascii_case("jpeg") {
                                            paths.push(path);
                                        }
                                    }
                                }
                            }
                        }
                        self.add_files(paths);
                    }
                }
            }
        });
    }

    fn show_drag_drop_area(&mut self, ui: &mut egui::Ui) {
        // Handle dropped files
        let dropped_files = ui.input(|i| i.raw.dropped_files.clone());
        if !dropped_files.is_empty() {
            for file in dropped_files {
                if let Some(path) = file.path {
                    if path.is_file() {
                        if let Some(ext) = path.extension() {
                            if let Some(ext_str) = ext.to_str() {
                                if ext_str.eq_ignore_ascii_case("jpg") || ext_str.eq_ignore_ascii_case("jpeg") {
                                    self.add_files(vec![path]);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Check for hover
        let has_files = ui.input(|i| !i.raw.hovered_files.is_empty());

        // Drag and drop area
        let frame = egui::Frame {
            fill: if has_files {
                Color32::from_rgb(230, 240, 250)
            } else {
                Color32::from_rgb(240, 240, 240)
            },
            stroke: Stroke::new(2.0, Color32::from_rgb(150, 150, 150)),
            inner_margin: egui::Margin::same(20.0),
            rounding: egui::Rounding::same(8.0),
            ..Default::default()
        };

        frame.show(ui, |ui| {
            ui.vertical_centered(|ui| {
                if has_files {
                    ui.label(egui::RichText::new("📁 Release to add files").size(18.0));
                } else {
                    ui.label(egui::RichText::new("📁 Drag & Drop JPEG files here").size(16.0));
                }
            });
        });
    }

    fn show_file_list(&self, ui: &mut egui::Ui) {
        if self.files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No files selected").color(Color32::GRAY));
            });
            return;
        }

        ui.group(|ui| {
            ui.heading("Files to process:");
            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for (index, file) in self.files.iter().enumerate() {
                        self.show_file_item(file, index, ui);
                    }
                });
        });
    }

    fn show_file_item(&self, file: &FileInfo, _index: usize, ui: &mut egui::Ui) {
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

    fn show_progress_area(&mut self, ui: &mut egui::Ui) {
        if self.processing {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Progress:");
                    ui.add(egui::ProgressBar::new(self.progress).show_percentage());
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.files.is_empty(), |ui| {
                    if ui.button("🚀 Process All").clicked() {
                        self.start_processing();
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("🗑️ Clear All").clicked() {
                        self.files.clear();
                    }
                });
            });
        }
    }
}
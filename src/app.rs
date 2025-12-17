use eframe::egui::{self, Color32, Stroke};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Instant;
use crate::utils::file_dialog;
use image::{codecs::jpeg::JpegEncoder, ImageEncoder, DynamicImage, ImageReader};
use rayon::prelude::*;

#[derive(Default, Clone)]
pub struct CompressionReport {
    pub show: bool,
    pub total_files: usize,
    pub original_total_size: u64,
    pub compressed_total_size: u64,
    pub average_compression_rate: f32,
    pub processing_time: std::time::Duration,
    pub successfully_compressed: usize,
    pub skipped_files: Vec<(String, String)>, // (filename, reason)
}

#[derive(Clone)]
pub struct JpegCompressor;

#[derive(Debug, Clone, Copy)]
enum ImageComplexity {
    Low,
    Medium,
    High,
}

impl JpegCompressor {
    pub fn new() -> Self {
        Self
    }

    // Read EXIF orientation from file manually
    fn read_exif_orientation(&self, input_path: &PathBuf) -> Result<u16, Box<dyn std::error::Error>> {
        let file = std::fs::File::open(input_path)?;
        let mut bufreader = std::io::BufReader::new(file);

        // Try to read EXIF data, but handle gracefully if not present
        match exif::Reader::new().read_from_container(&mut bufreader) {
            Ok(exif_data) => {
                // Look for orientation tag (0x0112)
                if let Some(orientation_field) = exif_data.get_field(exif::Tag::Orientation, exif::In::PRIMARY) {
                    if let Some(value) = orientation_field.value.get_uint(0) {
                        println!("Found EXIF orientation: {} for file {}",
                                value, input_path.file_name().unwrap().to_string_lossy());
                        return Ok(value as u16);
                    }
                }
                println!("No EXIF orientation found in metadata, using default (1) for file {}",
                        input_path.file_name().unwrap().to_string_lossy());
            },
            Err(e) => {
                println!("No EXIF metadata found ({}), using default orientation (1) for file {}",
                        e, input_path.file_name().unwrap().to_string_lossy());
            }
        }

        Ok(1) // Default orientation if not found or no EXIF data
    }

    // Apply EXIF orientation transformation to image
    fn apply_exif_orientation(&self, img: &DynamicImage, orientation: u16) -> DynamicImage {
        match orientation {
            1 => {
                println!("No transformation needed (orientation 1)");
                img.clone()
            },
            2 => {
                println!("Applying horizontal flip (orientation 2)");
                img.clone().fliph()
            },
            3 => {
                println!("Applying 180° rotation (orientation 3)");
                img.clone().rotate180()
            },
            4 => {
                println!("Applying vertical flip (orientation 4)");
                img.clone().flipv()
            },
            5 => {
                println!("Applying 90° rotation + vertical flip (orientation 5)");
                img.clone().rotate90().flipv()
            },
            6 => {
                println!("Applying 90° clockwise rotation (orientation 6)");
                img.clone().rotate90()
            },
            7 => {
                println!("Applying 90° clockwise rotation + vertical flip (orientation 7)");
                img.clone().rotate90().flipv()
            },
            8 => {
                println!("Applying 90° counter-clockwise rotation (orientation 8)");
                img.clone().rotate270()
            },
            _ => {
                println!("Unknown orientation {}, using original", orientation);
                img.clone()
            }
        }
    }

    // Load image and apply EXIF orientation manually
    fn load_image_with_orientation(&self, input_path: &PathBuf) -> Result<DynamicImage, Box<dyn std::error::Error>> {
        // Read EXIF orientation first
        let orientation = self.read_exif_orientation(input_path)?;

        // Load the image normally (without automatic EXIF processing)
        let img = ImageReader::open(input_path)?
            .decode()?;

        println!("Original image size: {}x{}", img.width(), img.height());

        // Apply orientation transformation manually
        let oriented_img = self.apply_exif_orientation(&img, orientation);

        println!("Final image size after orientation: {}x{}", oriented_img.width(), oriented_img.height());
        println!("Final image for file {}",
                input_path.file_name().unwrap().to_string_lossy());

        Ok(oriented_img)
    }

    // Solution 6: Fast detection of already optimized files
    fn is_already_optimized(&self, file_path: &PathBuf) -> Result<bool, Box<dyn std::error::Error>> {
        let data = std::fs::read(file_path)?;

        // Quick size check
        if data.len() < 1024 {
            return Ok(false);
        }

        // Quick scan for key markers - limit scan to first 8KB for speed
        let scan_limit = data.len().min(8192);
        let mut has_progressive = false;
        let mut has_optimized_huffman = false;
        let mut metadata_count = 0;
        
        let mut i = 0;
        while i < scan_limit - 1 {
            if data[i] == 0xFF {
                let marker = data[i + 1];

                match marker {
                    0xC2 => has_progressive = true,
                    0xC4 => has_optimized_huffman = true,
                    0xDA => break, // Start of scan - we're done
                    0xE0..=0xEF => metadata_count += 1,
                    0xFE => metadata_count += 1,
                    _ => {}
                }

                // Skip to next marker
                if marker != 0x00 && marker != 0xD0 && marker != 0xD1 && marker != 0xD8 && marker != 0xD9 {
                    if i + 3 < scan_limit {
                        let length = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
                        i += length.min(1024); // Cap skip for safety
                    } else {
                        break;
                    }
                }
            }
            i += 1;
        }

        // Fast decision - skip most files, only flag clearly optimized ones
        if has_progressive && has_optimized_huffman && metadata_count == 0 {
            return Ok(true);
        }

        Ok(false)
    }

    // Solution 3: Fast image complexity analysis
    fn analyze_image_complexity(&self, img: &DynamicImage) -> ImageComplexity {
        let rgb_img = img.to_rgb8();
        let (width, height) = (rgb_img.width(), rgb_img.height());
        let pixels = rgb_img.as_raw();

        // Smart sampling based on image size - much more aggressive
        let sample_size = 20; // Fixed sample grid size
        let step_x = (width / sample_size).max(1);
        let step_y = (height / sample_size).max(1);

        let mut edge_count = 0;
        let mut color_diff_sum = 0;
        let mut samples = 0;

        // Fast sampling: analyze grid of points instead of full scan
        for y in 0..sample_size {
            for x in 0..sample_size {
                let pixel_x = (x * step_x).min(width - 2);
                let pixel_y = (y * step_y).min(height - 2);

                let idx = (pixel_y * width + pixel_x) as usize * 3;
                let right_idx = (pixel_y * width + pixel_x + 1) as usize * 3;

                if idx + 2 < pixels.len() && right_idx + 2 < pixels.len() {
                    // Fast edge detection using only horizontal neighbor
                    let r_diff = (pixels[idx] as i16 - pixels[right_idx] as i16).abs();
                    let g_diff = (pixels[idx + 1] as i16 - pixels[right_idx + 1] as i16).abs();
                    let b_diff = (pixels[idx + 2] as i16 - pixels[right_idx + 2] as i16).abs();

                    let total_diff = r_diff + g_diff + b_diff;

                    // Quick edge threshold
                    if total_diff > 25 {
                        edge_count += 1;
                    }

                    color_diff_sum += total_diff;
                    samples += 1;
                }
            }
        }

        // Calculate metrics efficiently
        let edge_density = edge_count as f64 / samples as f64;
        let avg_color_diff = color_diff_sum as f64 / samples as f64;

        // Fast decision based on simplified metrics
        if edge_density > 0.15 || avg_color_diff > 40.0 {
            ImageComplexity::High
        } else if edge_density > 0.06 || avg_color_diff > 20.0 {
            ImageComplexity::Medium
        } else {
            ImageComplexity::Low
        }
    }

    fn determine_optimal_quality(&self, img: &DynamicImage) -> u8 {
        match self.analyze_image_complexity(img) {
            ImageComplexity::Low => 70,    // Simple images: more aggressive compression
            ImageComplexity::Medium => 80,  // Medium complexity: balanced approach
            ImageComplexity::High => 90,    // Complex images: preserve more detail
        }
    }

    fn compress_with_quality(&self, img: &DynamicImage, quality: u8) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let rgb_img = img.to_rgb8();
        let mut compressed_data = Vec::new();
        let encoder = JpegEncoder::new_with_quality(&mut compressed_data, quality);

        encoder.write_image(
            rgb_img.as_raw(),
            rgb_img.width(),
            rgb_img.height(),
            image::ExtendedColorType::Rgb8
        )?;

        Ok(compressed_data)
    }

    pub fn compress_file(&self, input_path: &PathBuf) -> Result<(Vec<u8>, Option<String>), Box<dyn std::error::Error>> {
        // Solution 6: Check if file is already optimized
        if self.is_already_optimized(input_path)? {
            let reason = "File already optimized - no compression needed".to_string();
            println!("File {} is already optimized, skipping compression: {}",
                    input_path.file_name().unwrap().to_string_lossy(), reason);
            let original_data = std::fs::read(input_path)?;
            return Ok((original_data, Some(reason)));
        }

        // Load image with automatic EXIF orientation handling
        let img = self.load_image_with_orientation(input_path)?;
        let original_data = std::fs::read(input_path)?;

        // Solution 3: Determine optimal quality based on image complexity
        let optimal_quality = self.determine_optimal_quality(&img);
        println!("Determined optimal quality: {} for file {}",
                optimal_quality, input_path.file_name().unwrap().to_string_lossy());

        // Solution 2: Test compression in memory and compare sizes
        let compressed_data = self.compress_with_quality(&img, optimal_quality)?;

        // Compare sizes - if compression doesn't help, use original
        if compressed_data.len() >= original_data.len() {
            let reason = format!("Compression not beneficial - original size: {} bytes, compressed: {} bytes",
                               original_data.len(), compressed_data.len());
            println!("Compression not beneficial ({} -> {} bytes), using original: {}",
                    original_data.len(), compressed_data.len(), reason);
            return Ok((original_data, Some(reason)));
        }

        let reduction = (1.0 - compressed_data.len() as f64 / original_data.len() as f64) * 100.0;
        println!("Successfully compressed: {} bytes -> {} bytes ({:.1}% reduction) with quality {}",
                original_data.len(), compressed_data.len(), reduction, optimal_quality);

        Ok((compressed_data, None)) // None means it was successfully compressed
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
    compression_report: CompressionReport,
    processing_start_time: Option<Instant>,
    show_about: bool,
}

#[derive(Debug, Clone)]
pub enum ProcessingMessage {
    Started(usize),
    Progress(usize, Result<u64, String>),
    Skipped(usize, String), // (index, reason)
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
    Skipped(String), // (reason)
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
            compression_report: CompressionReport::default(),
            processing_start_time: None,
            show_about: false,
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
        self.processing_start_time = Some(Instant::now());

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
                let result = process_single_file_internal(&path, &compressor);
                match result {
                    Ok((_size, Some(reason))) => {
                        // File was skipped
                        sender.send(ProcessingMessage::Skipped(index, reason)).ok();
                    },
                    Ok((size, None)) => {
                        // File was successfully compressed
                        sender.send(ProcessingMessage::Progress(index, Ok(size))).ok();
                    },
                    Err(e) => {
                        // File processing failed
                        sender.send(ProcessingMessage::Progress(index, Err(e.to_string()))).ok();
                    }
                }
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
                    let result = process_single_file_internal(&path, &compressor);
                    match result {
                        Ok((_size, Some(reason))) => {
                            // File was skipped
                            sender.send(ProcessingMessage::Skipped(index, reason)).ok();
                        },
                        Ok((size, None)) => {
                            // File was successfully compressed
                            sender.send(ProcessingMessage::Progress(index, Ok(size))).ok();
                        },
                        Err(e) => {
                            // File processing failed
                            sender.send(ProcessingMessage::Progress(index, Err(e.to_string()))).ok();
                        }
                    }
                });
            });

            // Send finished message
            sender.send(ProcessingMessage::Finished).ok();
        });
    }

    fn calculate_compression_report(&mut self) {
        if self.files.is_empty() {
            return;
        }

        let mut original_total_size = 0u64;
        let mut compressed_total_size = 0u64;
        let mut successfully_compressed_files = 0usize;
        let mut total_compression_rate = 0.0f32;
        let mut skipped_files = Vec::new();

        for file in &self.files {
            original_total_size += file.original_size;

            // Check file status and handle all cases
            match &file.status {
                FileStatus::Completed => {
                    if let Some(compressed_size) = file.compressed_size {
                        compressed_total_size += compressed_size;
                        successfully_compressed_files += 1;
                        let compression_rate = (1.0 - compressed_size as f32 / file.original_size as f32) * 100.0;
                        total_compression_rate += compression_rate;
                    } else {
                        // Completed but no compressed_size - treat as skipped
                        compressed_total_size += file.original_size;
                        let filename = file.path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        skipped_files.push((filename, "Completed but no compression data available".to_string()));
                    }
                },
                FileStatus::Skipped(reason) => {
                    compressed_total_size += file.original_size;
                    let filename = file.path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    skipped_files.push((filename, reason.clone()));
                },
                FileStatus::Error(reason) => {
                    compressed_total_size += file.original_size;
                    let filename = file.path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    skipped_files.push((filename, format!("Error: {}", reason)));
                },
                FileStatus::Processing => {
                    // File still in Processing state - treat as skipped with warning
                    compressed_total_size += file.original_size;
                    let filename = file.path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    println!("WARNING: File {} is still in Processing state after completion", filename);
                    skipped_files.push((filename, "File was not processed - possibly due to threading issue".to_string()));
                },
                FileStatus::Pending => {
                    // File still in Pending state - treat as skipped with warning
                    compressed_total_size += file.original_size;
                    let filename = file.path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    println!("WARNING: File {} is still in Pending state after completion", filename);
                    skipped_files.push((filename, "File was never processed - stuck in Pending state".to_string()));
                }
            }
        }

        let average_compression_rate = if successfully_compressed_files > 0 {
            total_compression_rate / successfully_compressed_files as f32
        } else {
            0.0
        };

        let processing_time = if let Some(start_time) = self.processing_start_time {
            start_time.elapsed()
        } else {
            std::time::Duration::from_secs(0)
        };

        self.compression_report = CompressionReport {
            show: true,
            total_files: self.files.len(),
            original_total_size,
            compressed_total_size,
            average_compression_rate,
            processing_time,
            successfully_compressed: successfully_compressed_files,
            skipped_files,
        };
    }

    fn show_compression_report_modal(&mut self, ctx: &egui::Context) {
        if !self.compression_report.show {
            return;
        }

        // Clone the report data to avoid borrowing issues
        let report = self.compression_report.clone();
        let mut should_close = false;

        let mut modal_open = true;
        egui::Window::new("📊 Compression Report")
            .collapsible(false)
            .resizable(false)
            .fixed_size(egui::vec2(450.0, 300.0))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut modal_open)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);

                    ui.heading("Compression Completed Successfully!");
                    ui.add_space(20.0);

                    // Statistics in a group
                    ui.group(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label("📁 Total files processed:");
                                ui.label(format!("{}", report.total_files));
                            });

                            ui.horizontal(|ui| {
                                ui.label("✅ Successfully compressed:");
                                ui.label(format!("{}", report.successfully_compressed));
                            });

                            ui.horizontal(|ui| {
                                ui.label("⏭️ Skipped:");
                                ui.label(format!("{}", report.skipped_files.len()));
                            });

                            ui.separator();

                            ui.horizontal(|ui| {
                                ui.label("📊 Original total size:");
                                ui.label(format!("{:.2} MB", report.original_total_size as f64 / 1024.0 / 1024.0));
                            });

                            ui.horizontal(|ui| {
                                ui.label("📦 Compressed total size:");
                                ui.label(format!("{:.2} MB", report.compressed_total_size as f64 / 1024.0 / 1024.0));
                            });

                            ui.horizontal(|ui| {
                                ui.label("📉 Overall compression:");
                                let overall_reduction = (1.0 - report.compressed_total_size as f64 / report.original_total_size as f64) * 100.0;
                                ui.label(format!("{:.1}%", overall_reduction));
                            });

                            ui.horizontal(|ui| {
                                ui.label("📈 Average compression rate:");
                                ui.label(format!("{:.1}%", report.average_compression_rate));
                            });

                            ui.separator();

                            ui.horizontal(|ui| {
                                ui.label("⏱️ Processing time:");
                                let seconds = report.processing_time.as_secs_f32();
                                if seconds < 60.0 {
                                    ui.label(format!("{:.1} seconds", seconds));
                                } else {
                                    let minutes = (seconds / 60.0) as u32;
                                    let remaining_seconds = seconds % 60.0;
                                    ui.label(format!("{}m {:.1}s", minutes, remaining_seconds));
                                }
                            });
                        });
                    });

                    // Skipped files details
                    if !report.skipped_files.is_empty() {
                        ui.add_space(15.0);
                        ui.heading("⏭️ Skipped Files:");

                        egui::ScrollArea::vertical()
                            .max_height(150.0)
                            .show(ui, |ui| {
                                for (filename, reason) in &report.skipped_files {
                                    ui.group(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new(filename).strong());
                                            ui.label(format!("📝 {}", reason));
                                        });
                                    });
                                }
                            });
                    }

                    ui.add_space(20.0);

                    if ui.button("Ok").clicked() {
                        should_close = true;
                    }
                });
            });

        // Close modal if requested
        if !modal_open || should_close {
            self.compression_report.show = false;
        }
    }

    fn show_about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }

        let mut modal_open = true;
        egui::Window::new("ℹ️ About")
            .collapsible(false)
            .resizable(false)
            .fixed_size(egui::vec2(450.0, 280.0))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut modal_open)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(15.0);

                    ui.heading("🖼️ JPEG Compressor");
                    ui.add_space(10.0);

                    ui.label("Optimize JPEG images without quality loss");
                    ui.add_space(20.0);

                    ui.group(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label("👤 Developer:");
                                ui.label("LucioPg");
                            });

                            ui.horizontal(|ui| {
                                ui.label("📧 Email:");
                                ui.hyperlink_to("ldcproductions@proton.me", "mailto:ldcproductions@proton.me");
                            });

                            ui.horizontal(|ui| {
                                ui.label("🔗 GitHub:");
                                ui.hyperlink_to("https://github.com/LucioPg/JPGcompressor", "github.com/LucioPg/JPGcompressor");
                            });

                            ui.separator();

                            ui.horizontal(|ui| {
                                ui.label("📦 Version:");
                                ui.label("0.1.0");
                            });

                            ui.horizontal(|ui| {
                                ui.label("📄 License:");
                                ui.label("MIT");
                            });
                        });
                    });

                    ui.add_space(20.0);

                    if ui.button("Close").clicked() {
                        self.show_about = false;
                    }
                });
            });

        // Close modal if requested
        if !modal_open {
            self.show_about = false;
        }
    }
}


fn process_single_file_internal(
    input_path: &PathBuf,
    compressor: &JpegCompressor
) -> Result<(u64, Option<String>), Box<dyn std::error::Error>> {
    // Compress the file using mozjpeg
    let (compressed_data, reason) = compressor.compress_file(input_path)?;

    // If file was skipped, return without writing to compressed folder
    if let Some(skip_reason) = &reason {
        println!("Skipped writing file: {} - {}",
                input_path.file_name().unwrap().to_string_lossy(),
                skip_reason);
        return Ok((input_path.metadata()?.len(), Some(skip_reason.clone())));
    }

    // Create compressed folder in the same directory as the input file
    let parent_dir = input_path.parent()
        .ok_or("Cannot determine parent directory")?;
    let compressed_dir = parent_dir.join("compressed");

    // Create the compressed directory if it doesn't exist
    std::fs::create_dir_all(&compressed_dir)?;

    // Get the original filename without path
    let original_filename = input_path.file_name()
        .ok_or("Cannot extract filename")?;

    // Create output path in compressed folder with same filename
    let compressed_path = compressed_dir.join(original_filename);

    // Write the compressed file only if it was actually compressed
    std::fs::write(&compressed_path, compressed_data)?;

    // Get the size of the compressed file
    let compressed_size = std::fs::metadata(&compressed_path)?.len();

    println!("Compressed: {:?} -> {:?} ({} bytes)", input_path, compressed_path, compressed_size);

    Ok((compressed_size, None)) // None means successfully compressed and written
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
                    },
                    ProcessingMessage::Skipped(index, reason) => {
                        if let Some(file) = self.files.get_mut(index) {
                            file.status = FileStatus::Skipped(reason.clone());
                            // Set compressed_size to original size for skipped files (but not written to disk)
                            file.compressed_size = Some(file.original_size);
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
            // Calculate and show compression report
            self.calculate_compression_report();
        }

        // Show compression report modal if needed
        self.show_compression_report_modal(ctx);

        // Show about modal if needed
        self.show_about_modal(ctx);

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

            // File count at the bottom
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("📁 {} file{} ready to compress",
                    self.files.len(),
                    if self.files.len() == 1 { "" } else { "s" }));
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
                FileStatus::Skipped(_) => "⏭️",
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
                // Clear All button on the left
                if ui.add_sized([120.0, 30.0], egui::Button::new("🗑️ Clear All")).clicked() {
                    self.files.clear();
                }

                // Space between buttons
                ui.add_space(10.0);

                // Process All button (only enabled if files exist)
                ui.add_enabled_ui(!self.files.is_empty(), |ui| {
                    if ui.add_sized([120.0, 30.0], egui::Button::new("🚀 Process All")).clicked() {
                        self.start_processing();
                    }
                });

                // Space between buttons
                ui.add_space(10.0);

                // About button (always enabled)
                if ui.add_sized([120.0, 30.0], egui::Button::new("ℹ️ About")).clicked() {
                    self.show_about = true;
                }
            });
        }
    }
}
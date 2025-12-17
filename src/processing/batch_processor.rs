use super::JpegOptimizer;
use anyhow::Result;
use std::path::PathBuf;
use rayon::prelude::*;

#[derive(Clone)]
pub struct BatchProcessor {
    optimizer: JpegOptimizer,
}

impl BatchProcessor {
    pub fn new() -> Self {
        Self {
            optimizer: JpegOptimizer::new(),
        }
    }

    pub fn with_quality(quality: u8) -> Self {
        Self {
            optimizer: JpegOptimizer::with_quality(quality),
        }
    }

    pub fn process_files(
        &self,
        files: Vec<PathBuf>,
        progress_callback: Box<dyn Fn(usize, usize) + Send + Sync>,
    ) -> Vec<Result<(PathBuf, u64, u64)>> {
        let files_count = files.len();
        let callback = &*progress_callback;
        let results: Vec<Result<(PathBuf, u64, u64)>> = files
            .into_par_iter()
            .enumerate()
            .map(|(index, path)| {
                callback(index, files_count);
                self.process_single_file(path)
            })
            .collect();

        results
    }

    fn process_single_file(&self, path: PathBuf) -> Result<(PathBuf, u64, u64)> {
        let original_size = self.optimizer.get_file_size(&path)?;

        // Create output filename with _compressed suffix
        let mut compressed_path = path.clone();
        let file_stem = path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        let extension = path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("jpg");

        compressed_path.set_file_name(format!("{}_compressed.{}", file_stem, extension));

        // Process and save the optimized file
        let compressed_size = self.optimizer.save_optimized_file(&path, &compressed_path)?;

        Ok((path, original_size, compressed_size))
    }
}
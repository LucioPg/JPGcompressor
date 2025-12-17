use rfd::FileDialog;
use std::path::PathBuf;

pub fn select_files() -> Option<Vec<PathBuf>> {
    FileDialog::new()
        .add_filter("JPEG Images", &["jpg", "jpeg"])
        .pick_files()
}

pub fn select_folder() -> Option<PathBuf> {
    FileDialog::new()
        .pick_folder()
}
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp"];
const SCAN_DIRS: &[&str] = &["data", "pics", "pictures", "images", "photos"];

/// Scan for images in the working directory and common subdirectories
pub fn scan_images(base_path: &Path) -> Vec<PathBuf> {
    let mut images = Vec::new();

    // Check if we're in src-tauri (dev mode) - if so, also scan parent
    let mut paths_to_scan = vec![base_path.to_path_buf()];
    if let Some(dir_name) = base_path.file_name().and_then(|n| n.to_str()) {
        if dir_name == "src-tauri" {
            if let Some(parent) = base_path.parent() {
                paths_to_scan.push(parent.to_path_buf());
            }
        }
    }

    for scan_base in &paths_to_scan {
        // Scan the base directory (non-recursive, just top level)
        scan_directory(scan_base, &mut images, false);

        // Scan known subdirectories recursively
        for dir_name in SCAN_DIRS {
            let dir_path = scan_base.join(dir_name);
            if dir_path.exists() && dir_path.is_dir() {
                scan_directory(&dir_path, &mut images, true);
            }
        }
    }

    images.sort();
    images.dedup();
    images
}

/// Scan a directory for image files
fn scan_directory(path: &Path, images: &mut Vec<PathBuf>, recursive: bool) {
    let walker = if recursive {
        WalkDir::new(path).follow_links(true)
    } else {
        WalkDir::new(path).max_depth(1).follow_links(true)
    };

    for entry in walker.into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() && is_image_file(path) {
            images.push(path.to_path_buf());
        }
    }
}

/// Check if a file has an image extension
fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_lowercase();
            IMAGE_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_image_file() {
        assert!(is_image_file(Path::new("test.jpg")));
        assert!(is_image_file(Path::new("test.JPG")));
        assert!(is_image_file(Path::new("test.png")));
        assert!(is_image_file(Path::new("path/to/image.webp")));
        assert!(!is_image_file(Path::new("test.txt")));
        assert!(!is_image_file(Path::new("test.rs")));
    }
}

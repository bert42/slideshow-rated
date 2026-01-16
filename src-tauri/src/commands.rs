use crate::db::{Database, ImageInfo, Stats};
use crate::scanner::scan_images;
use rand::prelude::*;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

pub struct AppState {
    pub db: Database,
    pub base_path: PathBuf,
    pub images: Mutex<Vec<ImageInfo>>,
    pub current_index: Mutex<Option<usize>>,
}

impl AppState {
    pub fn new(base_path: PathBuf) -> Result<Self, String> {
        let db_path = base_path.join("slideshow.db");
        let db = Database::new(&db_path).map_err(|e| e.to_string())?;

        Ok(AppState {
            db,
            base_path,
            images: Mutex::new(Vec::new()),
            current_index: Mutex::new(None),
        })
    }

    /// Rescan images and sync with database
    pub fn rescan(&self) -> Result<usize, String> {
        let paths = scan_images(&self.base_path);
        let path_strings: Vec<String> = paths
            .iter()
            .filter_map(|p| p.to_str().map(String::from))
            .collect();

        // Add new images to database
        for path in &path_strings {
            self.db.upsert_image(path).map_err(|e| e.to_string())?;
        }

        // Remove images that no longer exist
        self.db
            .cleanup_missing(&path_strings)
            .map_err(|e| e.to_string())?;

        // Reload images from database
        let images = self.db.get_all_images().map_err(|e| e.to_string())?;
        let count = images.len();
        *self.images.lock().unwrap() = images;

        Ok(count)
    }
}

/// Calculate weight for an image based on its vote
fn calculate_weight(vote: i32) -> f64 {
    // Unvoted (0) = weight 1
    // Vote 1 = weight 2
    // Vote 5 = weight 6
    1.0 + vote as f64
}

/// Select a random image using weighted selection
fn weighted_random_select(images: &[ImageInfo], exclude_index: Option<usize>) -> Option<usize> {
    if images.is_empty() {
        return None;
    }

    if images.len() == 1 {
        return Some(0);
    }

    let weights: Vec<f64> = images
        .iter()
        .enumerate()
        .map(|(i, img)| {
            if Some(i) == exclude_index {
                0.0 // Don't show the same image twice in a row
            } else {
                calculate_weight(img.vote)
            }
        })
        .collect();

    let total_weight: f64 = weights.iter().sum();
    if total_weight <= 0.0 {
        // If all weights are 0 (only one image and it's excluded), just return any
        return Some(0);
    }

    let mut rng = thread_rng();
    let mut random_point = rng.gen::<f64>() * total_weight;

    for (i, weight) in weights.iter().enumerate() {
        random_point -= weight;
        if random_point <= 0.0 {
            return Some(i);
        }
    }

    Some(images.len() - 1)
}

#[tauri::command]
pub fn scan_and_load(state: State<AppState>) -> Result<usize, String> {
    state.rescan()
}

#[tauri::command]
pub fn get_next_image(state: State<AppState>) -> Result<Option<ImageInfo>, String> {
    let images = state.images.lock().unwrap();
    if images.is_empty() {
        return Ok(None);
    }

    let current = *state.current_index.lock().unwrap();
    let next_index = weighted_random_select(&images, current);

    if let Some(idx) = next_index {
        let image = images[idx].clone();
        drop(images); // Release lock before updating

        *state.current_index.lock().unwrap() = Some(idx);

        // Mark as shown in database
        state
            .db
            .mark_shown(&image.path)
            .map_err(|e| e.to_string())?;

        Ok(Some(image))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub fn get_current_image(state: State<AppState>) -> Result<Option<ImageInfo>, String> {
    let images = state.images.lock().unwrap();
    let current = *state.current_index.lock().unwrap();

    if let Some(idx) = current {
        if idx < images.len() {
            return Ok(Some(images[idx].clone()));
        }
    }

    Ok(None)
}

#[tauri::command]
pub fn vote_image(state: State<AppState>, path: String, vote: i32) -> Result<(), String> {
    if vote < 1 || vote > 5 {
        return Err("Vote must be between 1 and 5".into());
    }

    state.db.vote_image(&path, vote).map_err(|e| e.to_string())?;

    // Update in-memory cache
    let mut images = state.images.lock().unwrap();
    if let Some(img) = images.iter_mut().find(|i| i.path == path) {
        img.vote = vote;
    }

    Ok(())
}

#[tauri::command]
pub fn get_image_info(state: State<AppState>, path: String) -> Result<Option<ImageInfo>, String> {
    state.db.get_image(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_stats(state: State<AppState>) -> Result<Stats, String> {
    state.db.get_stats().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_image(state: State<AppState>, path: String) -> Result<(), String> {
    // Delete from filesystem
    std::fs::remove_file(&path).map_err(|e| e.to_string())?;

    // Delete from database
    state.db.delete_image(&path).map_err(|e| e.to_string())?;

    // Remove from in-memory cache
    let mut images = state.images.lock().unwrap();
    images.retain(|img| img.path != path);

    // Reset current index if needed
    let mut current = state.current_index.lock().unwrap();
    *current = None;

    Ok(())
}

#[tauri::command]
pub fn get_delay(state: State<AppState>) -> Result<i32, String> {
    match state.db.get_setting("delay").map_err(|e| e.to_string())? {
        Some(value) => value.parse::<i32>().map_err(|e| e.to_string()),
        None => Ok(5), // Default delay
    }
}

#[tauri::command]
pub fn set_delay(state: State<AppState>, delay: i32) -> Result<(), String> {
    state.db.set_setting("delay", &delay.to_string()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

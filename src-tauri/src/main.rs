#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use slideshow_rated::commands::AppState;
use std::env;

fn main() {
    let base_path = env::current_dir().expect("Failed to get current directory");

    let app_state = AppState::new(base_path).expect("Failed to initialize app state");

    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            slideshow_rated::commands::scan_and_load,
            slideshow_rated::commands::get_next_image,
            slideshow_rated::commands::get_current_image,
            slideshow_rated::commands::vote_image,
            slideshow_rated::commands::get_image_info,
            slideshow_rated::commands::get_stats,
            slideshow_rated::commands::get_delay,
            slideshow_rated::commands::set_delay,
            slideshow_rated::commands::delete_image,
            slideshow_rated::commands::exit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

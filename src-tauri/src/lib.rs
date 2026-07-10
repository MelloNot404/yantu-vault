pub mod commands;
pub mod coordinate_tests;
pub mod database;
pub mod domain;
pub mod errors;
pub mod filesystem;
pub mod repositories;
pub mod security;
pub mod services;

use commands::*;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock};

pub struct AppState {
    pub db_pool: Mutex<Option<SqlitePool>>,
    pub vault_path: Mutex<Option<String>>,
    pub write_lock: RwLock<()>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            db_pool: Mutex::new(None),
            vault_path: Mutex::new(None),
            write_lock: RwLock::new(()),
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // Crucial: Register tauri_plugin_fs before tauri_plugin_persisted_scope
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .invoke_handler(tauri::generate_handler![
            init_app,
            import_document,
            update_page_count,
            save_question_card,
            get_question_cards,
            get_document_path,
            verify_path_scope,
            get_documents,
            open_document,
            mark_document_missing,
            update_document_metadata_status
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

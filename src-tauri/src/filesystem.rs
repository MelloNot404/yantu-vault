use crate::errors::AppError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BootstrapConfig {
    #[serde(rename = "activeVaultPath")]
    pub active_vault_path: String,
}

/// Get the app's config directory (Tauri AppData)
pub fn get_app_data_dir(app_handle: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    let path = app_handle.path().app_data_dir()?;
    if !path.exists() {
        fs::create_dir_all(&path)?;
    }
    Ok(path)
}

/// Load the active vault path from bootstrap.json.
/// Returns None if the file doesn't exist.
pub fn load_bootstrap_config(
    app_handle: &tauri::AppHandle,
) -> Result<Option<BootstrapConfig>, AppError> {
    let app_data_dir = get_app_data_dir(app_handle)?;
    let bootstrap_path = app_data_dir.join("bootstrap.json");
    if !bootstrap_path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(bootstrap_path)?;
    let config: BootstrapConfig = serde_json::from_str(&content)
        .map_err(|e| AppError::InvalidInputError(format!("解析 bootstrap.json 失败: {}", e)))?;
    Ok(some_config(config))
}

fn some_config(config: BootstrapConfig) -> Option<BootstrapConfig> {
    Some(config)
}

/// Save the active vault path to bootstrap.json.
pub fn save_bootstrap_config(
    app_handle: &tauri::AppHandle,
    vault_path: &str,
) -> Result<(), AppError> {
    let app_data_dir = get_app_data_dir(app_handle)?;
    let bootstrap_path = app_data_dir.join("bootstrap.json");

    // Create logs and cache subdirectories in AppData
    let logs_dir = app_data_dir.join("logs");
    let cache_dir = app_data_dir.join("cache");
    if !logs_dir.exists() {
        fs::create_dir_all(&logs_dir)?;
    }
    if !cache_dir.exists() {
        fs::create_dir_all(&cache_dir)?;
    }

    let config = BootstrapConfig {
        active_vault_path: vault_path.to_string(),
    };
    let content = serde_json::to_string_pretty(&config)
        .map_err(|e| AppError::UnknownError(format!("序列化 bootstrap 失败: {}", e)))?;
    fs::write(bootstrap_path, content)?;
    Ok(())
}

/// Setup the vault directories: data/, library/pdf/, assets/questions/, etc.
pub fn initialize_vault_directories(vault_path: &str) -> Result<(), AppError> {
    let vault_root = Path::new(vault_path);
    if !vault_root.exists() {
        fs::create_dir_all(vault_root)?;
    }

    // Write vault.json if it doesn't exist
    let vault_json_path = vault_root.join("vault.json");
    if !vault_json_path.exists() {
        let default_vault_meta = serde_json::json!({
            "vault_version": "1.0",
            "created_at": chrono::Utc::now().to_rfc3339()
        });
        fs::write(
            vault_json_path,
            serde_json::to_string_pretty(&default_vault_meta).unwrap(),
        )?;
    }

    // Subdirectories to create inside Vault
    let subdirs = [
        "data",
        "library/pdf",
        "assets/questions",
        "assets/answers",
        "assets/solutions",
        "assets/handwriting",
        "assets/thumbnails",
        "backups",
        "staging/questions",
        "staging/imports",
    ];

    for subdir in &subdirs {
        let dir_path = vault_root.join(subdir);
        if !dir_path.exists() {
            fs::create_dir_all(&dir_path)?;
        }
    }

    Ok(())
}

/// Initialise Tauri scopes at startup.
///
/// Intentionally does NOT register any recursive directory scopes.
/// Files are allowed one at a time inside each command via `allow_file()`,
/// after the path has been validated by `VaultPathPolicy::is_allowed`.
/// This prevents any file inside `data/`, `backups/`, `staging/`, or
/// `vault.json` from ever being accessible to the WebView renderer.
pub fn apply_tauri_scopes<R: tauri::Runtime>(
    _app_handle: &tauri::AppHandle<R>,
    _vault_path: &str,
) -> Result<(), AppError> {
    Ok(())
}

use crate::database;
use crate::domain::{Document, QuestionCard};
use crate::errors::AppError;
use crate::filesystem;
use crate::repositories::{DocumentRepository, QuestionRepository};
use crate::security::VaultPathPolicy;
use crate::AppState;
use std::path::{Path, PathBuf};
use tauri::Manager;
use tauri_plugin_fs::FsExt;

#[tauri::command]
pub async fn init_app(
    vault_path: Option<String>,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<String, AppError> {
    // Acquire vault write lock during initialization/migrations
    let _write_guard = state.write_lock.write().await;

    // 1. Determine target vault path
    let target_path = if let Some(p) = vault_path {
        p
    } else {
        // Load from bootstrap.json, or fallback to default
        if let Some(cfg) = filesystem::load_bootstrap_config(&app_handle)? {
            cfg.active_vault_path
        } else {
            // Default: Subdirectory in AppData
            let app_data = app_handle.path().app_data_dir()?;
            let default_vault = app_data.join("YanTuVault");
            default_vault.to_string_lossy().to_string()
        }
    };

    // 2. Initialize vault directories
    filesystem::initialize_vault_directories(&target_path)?;

    // 3. Save config to bootstrap.json
    filesystem::save_bootstrap_config(&app_handle, &target_path)?;

    // 4. Apply Tauri dynamic permission scopes
    filesystem::apply_tauri_scopes(&app_handle, &target_path)?;

    // 5. Connect database and run migrations
    let pool = database::initialize_database(&target_path).await?;

    // 6. Startup vault consistency recovery scan
    if let Ok(report) =
        crate::services::VaultConsistencyService::scan_on_startup(&pool, &target_path, 86400).await
    {
        println!("Startup vault consistency check report: {:?}", report);
    }

    // 7. Store pool and path in memory state
    let mut state_db = state.db_pool.lock().await;
    let mut state_path = state.vault_path.lock().await;
    *state_db = Some(pool);
    *state_path = Some(target_path.clone());

    Ok(target_path)
}

#[tauri::command]
pub async fn import_document(
    source_path: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<Document, AppError> {
    let _read_guard = state.write_lock.read().await;

    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    // Call service to run imports
    let doc = crate::services::DocumentImportService::import_document(
        pool,
        vault_path,
        &source_path,
        &crate::services::FailureInjector::default(),
    )
    .await?;

    let final_relative = doc
        .managed_relative_path
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("导入文件的相对路径丢失".to_string()))?;
    let final_filepath = Path::new(vault_path).join(final_relative);

    // Enforce path policy security door
    let canonical = final_filepath.canonicalize().map_err(|e| {
        AppError::FileSystemError(format!(
            "无法规范化文件路径 ({}): {}",
            final_filepath.display(),
            e
        ))
    })?;

    let policy = VaultPathPolicy::new(vault_path.clone());
    if !policy.is_allowed(&canonical) {
        return Err(AppError::SecurityError(
            "文档访问被安全策略拦截".to_string(),
        ));
    }

    // Register dynamic permission scopes
    app_handle.fs_scope().allow_file(&canonical)?;
    app_handle.asset_protocol_scope().allow_file(&canonical)?;

    Ok(doc)
}

#[tauri::command]
pub async fn update_page_count(
    document_id: String,
    page_count: i32,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;
    DocumentRepository::update_page_count(pool, &document_id, page_count).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_question_card(
    document_id: String,
    page_number: i32,
    crop_x: f64,
    crop_y: f64,
    crop_width: f64,
    crop_height: f64,
    page_rotation: i32,
    title: String,
    image_bytes: Vec<u8>,
    mime_type: String,
    width: i32,
    height: i32,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<String, AppError> {
    let _read_guard = state.write_lock.read().await;

    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let input = crate::services::QuestionSaveInput {
        document_id,
        page_number,
        crop_x,
        crop_y,
        crop_width,
        crop_height,
        page_rotation,
        title,
        image_bytes,
        mime_type,
        width,
        height,
    };

    // Save using business service
    let card_id = crate::services::QuestionPersistenceService::save_question(
        pool,
        vault_path,
        input,
        &crate::services::FailureInjector::default(),
    )
    .await?;

    // Check path policy and register scopes
    let _cards = QuestionRepository::get_cards_by_document_id(pool, &card_id)
        .await
        .unwrap_or_default();
    // If we just saved it, look up file path
    let rel_path = format!("assets/questions/{}.webp", card_id);
    let rel_path_png = format!("assets/questions/{}.png", card_id);
    let final_filepath = if Path::new(vault_path).join(&rel_path).exists() {
        Path::new(vault_path).join(&rel_path)
    } else {
        Path::new(vault_path).join(&rel_path_png)
    };

    if final_filepath.exists() {
        let canonical = final_filepath.canonicalize().map_err(|e| {
            AppError::FileSystemError(format!(
                "无法规范化文件路径 ({}): {}",
                final_filepath.display(),
                e
            ))
        })?;

        let policy = VaultPathPolicy::new(vault_path.clone());
        if !policy.is_allowed(&canonical) {
            return Err(AppError::SecurityError(
                "错题图片访问被安全策略拦截".to_string(),
            ));
        }

        app_handle.fs_scope().allow_file(&canonical)?;
        app_handle.asset_protocol_scope().allow_file(&canonical)?;
    }

    Ok(card_id)
}

#[tauri::command]
pub async fn get_question_cards(
    document_id: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<Vec<QuestionCard>, AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let mut cards = QuestionRepository::get_questions_by_document(pool, &document_id).await?;
    let policy = VaultPathPolicy::new(vault_path.clone());

    for card in &mut cards {
        let abs_path = Path::new(vault_path).join(&card.relative_path);
        if abs_path.exists() {
            let canonical = abs_path.canonicalize().map_err(|e| {
                AppError::FileSystemError(format!(
                    "无法规范化错题文件路径 ({}): {}",
                    abs_path.display(),
                    e
                ))
            })?;

            if !policy.is_allowed(&canonical) {
                return Err(AppError::SecurityError(
                    "错题图片访问被安全策略拦截".to_string(),
                ));
            }

            // Register dynamic permission scopes
            app_handle.fs_scope().allow_file(&canonical)?;
            app_handle.asset_protocol_scope().allow_file(&canonical)?;
            card.absolute_path = Some(canonical.to_string_lossy().to_string());
        } else {
            card.absolute_path = None;
        }
    }
    Ok(cards)
}

#[tauri::command]
pub async fn get_documents(state: tauri::State<'_, AppState>) -> Result<Vec<Document>, AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let mut docs = DocumentRepository::get_all_documents(pool).await?;

    for doc in &mut docs {
        let abs_path = if doc.storage_mode == "managed" {
            if let Some(ref relative) = doc.managed_relative_path {
                Path::new(vault_path).join(relative)
            } else {
                continue;
            }
        } else {
            if let Some(ref orig) = doc.original_path {
                PathBuf::from(orig)
            } else {
                continue;
            }
        };

        if !abs_path.exists() {
            if doc.import_status != "missing" {
                sqlx::query("UPDATE documents SET import_status = ?, missing_since = ?, updated_at = ? WHERE id = ?")
                    .bind("missing")
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(&doc.id)
                    .execute(pool)
                    .await?;
                doc.import_status = "missing".to_string();
            }
        } else if doc.import_status == "missing" {
            sqlx::query("UPDATE documents SET import_status = ?, missing_since = NULL, updated_at = ? WHERE id = ?")
                .bind("ready")
                .bind(chrono::Utc::now().to_rfc3339())
                .bind(&doc.id)
                .execute(pool)
                .await?;
            doc.import_status = "ready".to_string();
        }
    }

    Ok(docs)
}

#[tauri::command]
pub async fn open_document(
    document_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    sqlx::query("UPDATE documents SET last_opened_at = ?, updated_at = ? WHERE id = ?")
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&document_id)
        .execute(pool)
        .await?;

    Ok(())
}

#[tauri::command]
pub async fn get_document_path(
    document_id: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<String, AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let doc = DocumentRepository::get_document_by_id(pool, &document_id)
        .await?
        .ok_or_else(|| AppError::MissingDocumentError("找不到关联文档".to_string()))?;

    let relative = doc
        .managed_relative_path
        .ok_or_else(|| AppError::FileSystemError("无托管路径".to_string()))?;
    let abs_path = Path::new(vault_path).join(relative);

    if !abs_path.exists() {
        return Err(AppError::MissingDocumentError(format!(
            "文档文件不存在: {}",
            abs_path.to_string_lossy()
        )));
    }

    let canonical = abs_path.canonicalize().map_err(|e| {
        AppError::FileSystemError(format!(
            "无法规范化文档路径 ({}): {}",
            abs_path.display(),
            e
        ))
    })?;

    let policy = VaultPathPolicy::new(vault_path.clone());
    if !policy.is_allowed(&canonical) {
        return Err(AppError::SecurityError(
            "文档访问被安全策略拦截".to_string(),
        ));
    }

    // Ensure it is allowed in scope
    app_handle.fs_scope().allow_file(&canonical)?;
    app_handle.asset_protocol_scope().allow_file(&canonical)?;

    Ok(canonical.to_string_lossy().to_string())
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ScopeVerificationResult {
    pub fs_scope_allowed: bool,
    pub asset_scope_allowed: bool,
    pub policy_allowed: bool,
}

#[tauri::command]
pub async fn verify_path_scope(
    path: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<ScopeVerificationResult, AppError> {
    let p = Path::new(&path);

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let fs_scope_allowed = app_handle.fs_scope().is_allowed(p);
    let asset_scope_allowed = app_handle.asset_protocol_scope().is_allowed(p);
    let policy_allowed = VaultPathPolicy::is_allowed_static(vault_path, &path);

    Ok(ScopeVerificationResult {
        fs_scope_allowed,
        asset_scope_allowed,
        policy_allowed,
    })
}

/// Mark a document as missing (file not found on disk).
/// Does NOT delete any file or other database records.
#[tauri::command]
pub async fn mark_document_missing(
    document_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    sqlx::query(
        "UPDATE documents SET import_status = ?, missing_since = ?, updated_at = ? WHERE id = ?",
    )
    .bind("missing")
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(&document_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Update the metadata status of a document to a whitelisted value.
/// Does NOT delete any file or other database records.
#[tauri::command]
pub async fn update_document_metadata_status(
    document_id: String,
    status: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let allowed = ["clean", "invalid", "password_required"];
    if !allowed.contains(&status.as_str()) {
        return Err(AppError::InvalidInputError(format!(
            "不允许的状态值: {}",
            status
        )));
    }

    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    sqlx::query("UPDATE documents SET import_status = ?, updated_at = ? WHERE id = ?")
        .bind(&status)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&document_id)
        .execute(pool)
        .await?;

    Ok(())
}

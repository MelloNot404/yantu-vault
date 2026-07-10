use crate::database;
use crate::domain::{Document, QuestionCard};
use crate::errors::AppError;
use crate::filesystem;
use crate::repositories::{DocumentRepository, ImportJobRepository, QuestionRepository};
use crate::security::VaultPathPolicy;
use crate::AppState;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;
use tauri_plugin_fs::FsExt;
use uuid::Uuid;

/// Helper to compute SHA-256 of bytes
fn compute_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Helper to compute SHA-256 of a file path
fn compute_file_sha256(path: &Path) -> Result<String, std::io::Error> {
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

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

    // 6. Startup cleanup: clean unfinished import jobs and their temp files
    let unfinished_jobs = ImportJobRepository::get_all_jobs(&pool).await?;
    for (job_id, temp_path) in unfinished_jobs {
        let t_path = Path::new(&temp_path);
        if t_path.exists() {
            let _ = fs::remove_file(t_path);
        }
        let _ = ImportJobRepository::delete_job(&pool, &job_id).await;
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
    // Acquire read lock
    let _read_guard = state.write_lock.read().await;

    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    let src_path = Path::new(&source_path);
    if !src_path.exists() {
        return Err(AppError::MissingDocumentError(format!(
            "找不到源文件: {}",
            source_path
        )));
    }

    // 1. Validate PDF file properties
    let file_size = fs::metadata(src_path)?.len() as i64;
    if file_size == 0 {
        return Err(AppError::FileSystemError("PDF文件不能为空".to_string()));
    }
    // Limit size to 500MB
    if file_size > 500 * 1024 * 1024 {
        return Err(AppError::FileSystemError("PDF文件超过500MB大小限制".to_string()));
    }

    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "pdf" {
        return Err(AppError::FileSystemError("文件扩展名必须为.pdf".to_string()));
    }

    // Validate PDF magic bytes: %PDF-
    let mut file = fs::File::open(src_path)?;
    let mut magic = [0u8; 4];
    use std::io::Read;
    if file.read_exact(&mut magic).is_err() || &magic != b"%PDF" {
        return Err(AppError::FileSystemError(
            "非法的PDF格式头，必须以%PDF开头".to_string(),
        ));
    }

    let file_hash = compute_file_sha256(src_path)
        .map_err(|e| AppError::FileSystemError(format!("计算文件哈希失败: {}", e)))?;

    // Check duplicate
    if let Some(existing) = DocumentRepository::get_document_by_hash(pool, &file_hash).await? {
        return Err(AppError::DuplicateDocumentError(existing.id));
    }

    let doc_id = Uuid::new_v4().to_string();
    let temp_name = format!("{}.tmp", doc_id);
    let temp_file_path = Path::new(vault_path)
        .join("staging")
        .join("imports")
        .join(&temp_name);
    let final_name = format!("{}.pdf", doc_id);
    let final_file_path = Path::new(vault_path)
        .join("library")
        .join("pdf")
        .join(&final_name);

    // Insert import job
    ImportJobRepository::insert_job(
        pool,
        &doc_id,
        &source_path,
        &temp_file_path.to_string_lossy(),
        "pending",
    )
    .await?;

    // 2. Copy PDF file to staging folder
    ImportJobRepository::update_job_status(pool, &doc_id, "copying", None).await?;
    if let Err(e) = fs::copy(src_path, &temp_file_path) {
        let _ = fs::remove_file(&temp_file_path);
        ImportJobRepository::update_job_status(pool, &doc_id, "failed", Some(&e.to_string())).await?;
        return Err(AppError::FileSystemError(format!("复制文件到Staging失败: {}", e)));
    }

    // Validate size and hash of copied file
    let copied_size = fs::metadata(&temp_file_path)?.len() as i64;
    if copied_size != file_size {
        let _ = fs::remove_file(&temp_file_path);
        return Err(AppError::FileSystemError("Staging复制文件大小不匹配".to_string()));
    }
    let copied_hash = compute_file_sha256(&temp_file_path)?;
    if copied_hash != file_hash {
        let _ = fs::remove_file(&temp_file_path);
        return Err(AppError::FileSystemError("Staging复制文件哈希不匹配".to_string()));
    }

    // 3. Open DB Transaction
    let mut tx = match pool.begin().await {
        Ok(t) => t,
        Err(e) => {
            let _ = fs::remove_file(&temp_file_path);
            return Err(AppError::DatabaseError(format!("无法开启数据库事务: {}", e)));
        }
    };

    let original_filename = src_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown.pdf".to_string());

    let title = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let now = chrono::Utc::now().to_rfc3339();
    let doc = Document {
        id: doc_id.clone(),
        category_id: None,
        title,
        original_filename,
        storage_mode: "managed".to_string(),
        original_path: Some(source_path),
        managed_relative_path: Some(format!("library/pdf/{}", final_name)),
        file_hash,
        file_size,
        page_count: None, // Will be set by PDF.js after loading
        last_page: 1,
        last_position: None,
        cover_relative_path: None,
        is_favorite: 0,
        created_at: now.clone(),
        updated_at: now,
        import_status: "ready".to_string(),
    };

    // 4. Create Document record in transaction
    let db_result = DocumentRepository::insert_document_in_tx(&mut tx, &doc).await;
    if let Err(e) = db_result {
        let _ = tx.rollback().await;
        if temp_file_path.exists() {
            let _ = fs::remove_file(&temp_file_path);
        }
        return Err(e);
    }

    // 5. Atomic rename staging file to final library folder
    if let Err(e) = fs::rename(&temp_file_path, &final_file_path) {
        let _ = tx.rollback().await;
        if temp_file_path.exists() {
            let _ = fs::remove_file(&temp_file_path);
        }
        return Err(AppError::FileSystemError(format!(
            "重命名文件到library失败: {}",
            e
        )));
    }

    // 6. Commit database transaction
    if let Err(e) = tx.commit().await {
        if final_file_path.exists() {
            let _ = fs::remove_file(&final_file_path);
        }
        if temp_file_path.exists() {
            let _ = fs::remove_file(&temp_file_path);
        }
        return Err(AppError::DatabaseError(format!("提交导入文档事务失败: {}", e)));
    }

    // 7. Delete import job record
    let _ = ImportJobRepository::delete_job(pool, &doc_id).await;

    // Dynamic scope allow for this specific file path
    app_handle.fs_scope().allow_file(&final_file_path)?;
    app_handle
        .asset_protocol_scope()
        .allow_file(&final_file_path)?;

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
) -> Result<String, AppError> {
    let _read_guard = state.write_lock.read().await;

    // 1. Inputs validation
    // Limit image size to 10MB
    if image_bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::FileSystemError(
            "图片文件大小超过10MB限制".to_string(),
        ));
    }

    // Validate MIME type
    if mime_type != "image/webp" && mime_type != "image/png" {
        return Err(AppError::FileSystemError(format!(
            "不支持的图片格式: {}",
            mime_type
        )));
    }

    // Check magic bytes match MIME
    if mime_type == "image/webp" {
        if image_bytes.len() < 12 || &image_bytes[0..4] != b"RIFF" || &image_bytes[8..12] != b"WEBP" {
            return Err(AppError::FileSystemError("WebP图片魔数校验失败".to_string()));
        }
    } else if mime_type == "image/png" {
        if image_bytes.len() < 4 || &image_bytes[0..4] != b"\x89PNG" {
            return Err(AppError::FileSystemError("PNG图片魔数校验失败".to_string()));
        }
    }

    // Validate size dimensions
    if width <= 0 || width > 4096 || height <= 0 || height > 4096 {
        return Err(AppError::FileSystemError(
            "图片尺寸超出1~4096像素限制范围".to_string(),
        ));
    }

    // Validate crop coordinates (allowing 1e-4 rounding tolerancing)
    if crop_x < 0.0 || crop_y < 0.0 || crop_width <= 0.0 || crop_height <= 0.0 
       || (crop_x + crop_width) > 1.0001 || (crop_y + crop_height) > 1.0001 {
        return Err(AppError::FileSystemError(
            "框选坐标超出合理边界 [0, 1] 范围".to_string(),
        ));
    }

    // Validate page rotation
    if page_rotation != 0 && page_rotation != 90 && page_rotation != 180 && page_rotation != 270 {
        return Err(AppError::FileSystemError(format!(
            "不支持的页面旋转角度: {}",
            page_rotation
        )));
    }

    let pool_guard = state.db_pool.lock().await;
    let pool = pool_guard
        .as_ref()
        .ok_or_else(|| AppError::DatabaseError("数据库未初始化".to_string()))?;

    let path_guard = state.vault_path.lock().await;
    let vault_path = path_guard
        .as_ref()
        .ok_or_else(|| AppError::FileSystemError("Vault未初始化".to_string()))?;

    // Verify document exists and page number is valid
    let doc = DocumentRepository::get_document_by_id(pool, &document_id)
        .await?
        .ok_or_else(|| AppError::MissingDocumentError("关联文档不存在".to_string()))?;

    if let Some(count) = doc.page_count {
        if page_number <= 0 || page_number > count {
            return Err(AppError::FileSystemError(format!(
                "页码 {} 超出文档最大页数限制 {}",
                page_number, count
            )));
        }
    } else if page_number <= 0 {
        return Err(AppError::FileSystemError("页码必须大于0".to_string()));
    }

    // Generate IDs
    let question_uuid = Uuid::new_v4().to_string();
    let asset_uuid = Uuid::new_v4().to_string();

    let ext = if mime_type == "image/png" { "png" } else { "webp" };
    let final_filename = format!("{}.{}", question_uuid, ext);
    let relative_path = format!("assets/questions/{}", final_filename);

    let staging_filename = format!("{}.tmp", question_uuid);
    let staging_filepath = Path::new(vault_path)
        .join("staging")
        .join("questions")
        .join(&staging_filename);
    let final_filepath = Path::new(vault_path)
        .join("assets")
        .join("questions")
        .join(&final_filename);

    // 2. Write image file to staging folder
    if let Err(e) = fs::write(&staging_filepath, &image_bytes) {
        return Err(AppError::FileSystemError(format!(
            "无法写入Staging错题文件: {}",
            e
        )));
    }

    // Force flush/sync staging file to disk
    let sync_result = (|| -> Result<(), std::io::Error> {
        let file = fs::File::open(&staging_filepath)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = sync_result {
        let _ = fs::remove_file(&staging_filepath);
        return Err(AppError::FileSystemError(format!(
            "同步Staging文件失败: {}",
            e
        )));
    }

    // 3. Open SQLite Transaction
    let mut tx = match pool.begin().await {
        Ok(t) => t,
        Err(e) => {
            let _ = fs::remove_file(&staging_filepath);
            return Err(AppError::DatabaseError(format!("无法开启数据库事务: {}", e)));
        }
    };

    let file_size = image_bytes.len() as i64;
    let file_hash = compute_sha256(&image_bytes);
    let now = chrono::Utc::now().to_rfc3339();

    let card = QuestionCard {
        id: question_uuid.clone(),
        document_id: doc.id,
        page_number,
        crop_x,
        crop_y,
        crop_width,
        crop_height,
        page_rotation,
        coordinate_version: 1,
        title,
        difficulty: "normal".to_string(),
        status: "new".to_string(),
        created_at: now.clone(),
        updated_at: now,
        relative_path: relative_path.clone(),
        absolute_path: None,
    };

    // 4. Insert question card & asset in transaction
    let db_result = QuestionRepository::insert_card_and_asset_in_tx(
        &mut tx,
        &card,
        &asset_uuid,
        file_size,
        &file_hash,
        width,
        height,
    )
    .await;

    if let Err(e) = db_result {
        let _ = tx.rollback().await;
        if staging_filepath.exists() {
            let _ = fs::remove_file(&staging_filepath);
        }
        return Err(e);
    }

    // 5. Atomic rename staging file to final destination
    if let Err(e) = fs::rename(&staging_filepath, &final_filepath) {
        let _ = tx.rollback().await;
        if staging_filepath.exists() {
            let _ = fs::remove_file(&staging_filepath);
        }
        return Err(AppError::FileSystemError(format!(
            "无法完成错题文件原子重命名: {}",
            e
        )));
    }

    // 6. Commit database transaction
    if let Err(e) = tx.commit().await {
        // Rollback failed commit, delete both staging and final files
        if final_filepath.exists() {
            let _ = fs::remove_file(&final_filepath);
        }
        if staging_filepath.exists() {
            let _ = fs::remove_file(&staging_filepath);
        }
        return Err(AppError::DatabaseError(format!(
            "提交错题卡事务失败: {}",
            e
        )));
    }

    Ok(question_uuid)
}

#[tauri::command]
pub async fn get_question_cards(
    document_id: String,
    state: tauri::State<'_, AppState>,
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
    for card in &mut cards {
        let abs_path = Path::new(vault_path).join(&card.relative_path);
        if abs_path.exists() {
            card.absolute_path = Some(abs_path.to_string_lossy().to_string());
        } else {
            card.absolute_path = None;
        }
    }
    Ok(cards)
}

#[tauri::command]
pub async fn get_documents(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Document>, AppError> {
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

    let abs_path = if doc.storage_mode == "managed" {
        let relative = doc
            .managed_relative_path
            .ok_or_else(|| AppError::FileSystemError("无托管路径".to_string()))?;
        Path::new(vault_path).join(relative)
    } else {
        PathBuf::from(
            doc.original_path
                .ok_or_else(|| AppError::FileSystemError("无原始路径".to_string()))?,
        )
    };

    if !abs_path.exists() {
        return Err(AppError::MissingDocumentError(format!(
            "文档文件不存在: {}",
            abs_path.to_string_lossy()
        )));
    }

    // Ensure it is allowed in scope
    app_handle.fs_scope().allow_file(&abs_path)?;
    app_handle.asset_protocol_scope().allow_file(&abs_path)?;

    Ok(abs_path.to_string_lossy().to_string())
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
    let policy_allowed = VaultPathPolicy::is_allowed(vault_path, &path);

    Ok(ScopeVerificationResult {
        fs_scope_allowed,
        asset_scope_allowed,
        policy_allowed,
    })
}

#[tauri::command]
pub async fn mark_document_failed(
    document_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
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

    if doc.storage_mode == "managed" {
        if let Some(ref relative) = doc.managed_relative_path {
            let abs_path = std::path::Path::new(vault_path).join(relative);
            if abs_path.exists() {
                let _ = std::fs::remove_file(&abs_path);
            }
        }
    }

    sqlx::query("UPDATE documents SET import_status = ?, updated_at = ? WHERE id = ?")
        .bind("failed")
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&document_id)
        .execute(pool)
        .await?;

    Ok(())
}

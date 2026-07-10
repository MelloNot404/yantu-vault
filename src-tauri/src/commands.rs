use crate::database;
use crate::domain::{Document, QuestionCard};
use crate::errors::AppError;
use crate::filesystem;
use crate::repositories::{DocumentRepository, ImportJobRepository, QuestionRepository};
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
    // Acquire read lock (multiple imports or card writes can run in parallel, but not during backups)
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

    // Calculate metadata
    let file_size = fs::metadata(src_path)?.len() as i64;
    let file_hash = compute_file_sha256(src_path)
        .map_err(|e| AppError::FileSystemError(format!("计算文件哈希失败: {}", e)))?;

    // Check duplicate
    if let Some(existing) = DocumentRepository::get_document_by_hash(pool, &file_hash).await? {
        return Err(AppError::DuplicateDocumentError(existing.id));
    }

    let doc_id = Uuid::new_v4().to_string();
    let temp_name = format!("temp_{}.pdf.tmp", doc_id);
    let temp_file_path = Path::new(vault_path)
        .join("library")
        .join("pdf")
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

    // Copy file with cleanup rollback
    ImportJobRepository::update_job_status(pool, &doc_id, "copying", None).await?;
    let copy_result = (|| -> Result<(), AppError> {
        fs::copy(src_path, &temp_file_path)?;

        // Validate size and hash of copied file
        let copied_size = fs::metadata(&temp_file_path)?.len() as i64;
        if copied_size != file_size {
            return Err(AppError::FileSystemError("复制文件大小不匹配".to_string()));
        }
        let copied_hash = compute_file_sha256(&temp_file_path)?;
        if copied_hash != file_hash {
            return Err(AppError::FileSystemError("复制文件哈希不匹配".to_string()));
        }

        // Atomic rename
        fs::rename(&temp_file_path, &final_file_path)?;
        Ok(())
    })();

    if let Err(e) = copy_result {
        // Cleanup temp file on failure
        if temp_file_path.exists() {
            let _ = fs::remove_file(&temp_file_path);
        }
        ImportJobRepository::update_job_status(pool, &doc_id, "failed", Some(&e.to_string()))
            .await?;
        return Err(e);
    }

    // Dynamic scope allow for this specific file path
    app_handle.fs_scope().allow_file(&final_file_path)?;
    app_handle
        .asset_protocol_scope()
        .allow_file(&final_file_path)?;

    // Create Document record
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

    DocumentRepository::insert_document(pool, &doc).await?;
    ImportJobRepository::delete_job(pool, &doc_id).await?;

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
    width: i32,
    height: i32,
    state: tauri::State<'_, AppState>,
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

    // Verify document exists
    let doc = DocumentRepository::get_document_by_id(pool, &document_id)
        .await?
        .ok_or_else(|| AppError::MissingDocumentError("关联文档不存在".to_string()))?;

    // Generate IDs
    let question_uuid = Uuid::new_v4().to_string();
    let asset_uuid = Uuid::new_v4().to_string();

    // Determine extension (support WebP & PNG)
    let ext = if image_bytes.len() > 4 && &image_bytes[0..4] == b"RIFF" {
        "webp"
    } else if image_bytes.len() > 4 && &image_bytes[0..4] == b"\x89PNG" {
        "png"
    } else {
        "webp"
    };

    let filename = format!("{}.{}", question_uuid, ext);
    let relative_path = format!("assets/questions/{}", filename);
    let temp_filename = format!("{}.{}.tmp", question_uuid, ext);
    let temp_filepath = Path::new(vault_path)
        .join("assets")
        .join("questions")
        .join(&temp_filename);
    let final_filepath = Path::new(vault_path)
        .join("assets")
        .join("questions")
        .join(&filename);

    // Save image to temp file
    fs::write(&temp_filepath, &image_bytes)?;

    // Sync to disk to ensure integrity
    {
        let file = fs::File::open(&temp_filepath)?;
        file.sync_all()?;
    }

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
    };

    // Insert into DB inside a transaction & rename file
    let db_result = QuestionRepository::insert_question_card_with_asset(
        pool,
        &card,
        &asset_uuid,
        &relative_path,
        file_size,
        &file_hash,
        width,
        height,
    )
    .await;

    match db_result {
        Ok(_) => {
            // Rename to final file path
            if let Err(e) = fs::rename(&temp_filepath, &final_filepath) {
                // rename failed, try to cleanup and return error
                let _ = fs::remove_file(&temp_filepath);
                return Err(AppError::FileSystemError(format!(
                    "无法完成文件原子重命名: {}",
                    e
                )));
            }
            Ok(question_uuid)
        }
        Err(e) => {
            // Cleanup temp file on SQL failure
            if temp_filepath.exists() {
                let _ = fs::remove_file(&temp_filepath);
            }
            Err(e)
        }
    }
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
    QuestionRepository::get_questions_by_document(pool, &document_id).await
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

#[tauri::command]
pub fn verify_path_scope(path: String, app_handle: tauri::AppHandle) -> bool {
    let p = Path::new(&path);
    app_handle.fs_scope().is_allowed(p)
}

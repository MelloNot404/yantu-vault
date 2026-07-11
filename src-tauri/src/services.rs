use crate::domain::{Document, QuestionCard};
use crate::errors::AppError;
use crate::repositories::{DocumentRepository, ImportJobRepository, QuestionRepository};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Default)]
pub struct FailureInjector {
    pub fail_staging_write: bool,
    pub fail_staging_sync: bool,
    pub fail_rename: bool,
    pub fail_db_insert: bool,
    pub fail_commit: bool,
}

fn compute_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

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

pub struct QuestionSaveInput {
    pub document_id: String,
    pub page_number: i32,
    pub crop_x: f64,
    pub crop_y: f64,
    pub crop_width: f64,
    pub crop_height: f64,
    pub page_rotation: i32,
    pub title: String,
    pub image_bytes: Vec<u8>,
    pub mime_type: String,
    pub width: i32,
    pub height: i32,
}

pub struct QuestionPersistenceService;

impl QuestionPersistenceService {
    pub async fn save_question(
        pool: &sqlx::SqlitePool,
        vault_path: &str,
        input: QuestionSaveInput,
        injector: &FailureInjector,
    ) -> Result<String, AppError> {
        // Validation checks
        if input.image_bytes.len() > 10 * 1024 * 1024 {
            return Err(AppError::FileSystemError(
                "图片文件大小超过10MB限制".to_string(),
            ));
        }
        if input.mime_type != "image/webp" && input.mime_type != "image/png" {
            return Err(AppError::FileSystemError(format!(
                "不支持的图片格式: {}",
                input.mime_type
            )));
        }
        if input.mime_type == "image/webp" {
            if input.image_bytes.len() < 12
                || &input.image_bytes[0..4] != b"RIFF"
                || &input.image_bytes[8..12] != b"WEBP"
            {
                return Err(AppError::FileSystemError(
                    "WebP图片魔数校验失败".to_string(),
                ));
            }
        } else if input.mime_type == "image/png"
            && (input.image_bytes.len() < 4 || &input.image_bytes[0..4] != b"\x89PNG")
        {
            return Err(AppError::FileSystemError("PNG图片魔数校验失败".to_string()));
        }
        if input.width <= 0 || input.width > 4096 || input.height <= 0 || input.height > 4096 {
            return Err(AppError::FileSystemError(
                "图片尺寸超出1~4096像素限制范围".to_string(),
            ));
        }
        if input.crop_x < 0.0
            || input.crop_y < 0.0
            || input.crop_width <= 0.0
            || input.crop_height <= 0.0
            || (input.crop_x + input.crop_width) > 1.0001
            || (input.crop_y + input.crop_height) > 1.0001
        {
            return Err(AppError::FileSystemError(
                "框选坐标超出合理边界 [0, 1] 范围".to_string(),
            ));
        }
        if input.page_rotation != 0
            && input.page_rotation != 90
            && input.page_rotation != 180
            && input.page_rotation != 270
        {
            return Err(AppError::FileSystemError(format!(
                "不支持的页面旋转角度: {}",
                input.page_rotation
            )));
        }

        let doc = DocumentRepository::get_document_by_id(pool, &input.document_id)
            .await?
            .ok_or_else(|| AppError::MissingDocumentError("关联文档不存在".to_string()))?;

        if let Some(count) = doc.page_count {
            if input.page_number <= 0 || input.page_number > count {
                return Err(AppError::FileSystemError(format!(
                    "页码 {} 超出文档最大页数限制 {}",
                    input.page_number, count
                )));
            }
        } else if input.page_number <= 0 {
            return Err(AppError::FileSystemError("页码必须大于0".to_string()));
        }

        let question_uuid = Uuid::new_v4().to_string();
        let asset_uuid = Uuid::new_v4().to_string();

        let ext = if input.mime_type == "image/png" {
            "png"
        } else {
            "webp"
        };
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

        // Inject Staging Write failure
        if injector.fail_staging_write {
            return Err(AppError::FileSystemError(
                "注入 Staging 写入错误".to_string(),
            ));
        }

        fs::write(&staging_filepath, &input.image_bytes)?;

        // Inject Staging Sync failure
        if injector.fail_staging_sync {
            let _ = fs::remove_file(&staging_filepath);
            return Err(AppError::FileSystemError(
                "注入 Staging 同步错误".to_string(),
            ));
        }

        let sync_result = (|| -> Result<(), std::io::Error> {
            // sync_all on Windows requires write access; use OpenOptions with write=true
            let file = fs::OpenOptions::new().write(true).open(&staging_filepath)?;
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

        let mut tx = pool.begin().await?;

        // Inject Database Insert failure
        if injector.fail_db_insert {
            let _ = tx.rollback().await;
            if staging_filepath.exists() {
                let _ = fs::remove_file(&staging_filepath);
            }
            return Err(AppError::DatabaseError("注入数据库写入错误".to_string()));
        }

        let file_size = input.image_bytes.len() as i64;
        let file_hash = compute_sha256(&input.image_bytes);
        let now = chrono::Utc::now().to_rfc3339();

        let card = QuestionCard {
            id: question_uuid.clone(),
            document_id: doc.id,
            page_number: input.page_number,
            crop_x: input.crop_x,
            crop_y: input.crop_y,
            crop_width: input.crop_width,
            crop_height: input.crop_height,
            page_rotation: input.page_rotation,
            coordinate_version: 1,
            title: input.title,
            difficulty: "normal".to_string(),
            status: "new".to_string(),
            created_at: now.clone(),
            updated_at: now,
            relative_path: relative_path.clone(),
            absolute_path: None,
        };

        if let Err(e) = QuestionRepository::insert_card_and_asset_in_tx(
            &mut tx,
            &card,
            &asset_uuid,
            file_size,
            &file_hash,
            input.width,
            input.height,
        )
        .await
        {
            let _ = tx.rollback().await;
            if staging_filepath.exists() {
                let _ = fs::remove_file(&staging_filepath);
            }
            return Err(e);
        }

        // Inject Rename failure
        if injector.fail_rename {
            let _ = tx.rollback().await;
            if staging_filepath.exists() {
                let _ = fs::remove_file(&staging_filepath);
            }
            return Err(AppError::FileSystemError("注入重命名错误".to_string()));
        }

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

        // Inject Commit failure
        if injector.fail_commit {
            let _ = tx.rollback().await;
            if final_filepath.exists() {
                let _ = fs::remove_file(&final_filepath);
            }
            if staging_filepath.exists() {
                let _ = fs::remove_file(&staging_filepath);
            }
            return Err(AppError::DatabaseError("注入数据库提交错误".to_string()));
        }

        if let Err(e) = tx.commit().await {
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
}

pub struct DocumentImportService;

impl DocumentImportService {
    pub async fn import_document(
        pool: &sqlx::SqlitePool,
        vault_path: &str,
        source_path: &str,
        injector: &FailureInjector,
    ) -> Result<Document, AppError> {
        let src_path = Path::new(source_path);
        if !src_path.exists() {
            return Err(AppError::MissingDocumentError(format!(
                "找不到源文件: {}",
                source_path
            )));
        }

        let file_size = fs::metadata(src_path)?.len() as i64;
        if file_size == 0 {
            return Err(AppError::FileSystemError("PDF文件不能为空".to_string()));
        }
        if file_size > 500 * 1024 * 1024 {
            return Err(AppError::FileSystemError(
                "PDF文件超过500MB大小限制".to_string(),
            ));
        }

        let ext = src_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext != "pdf" {
            return Err(AppError::FileSystemError(
                "文件扩展名必须为.pdf".to_string(),
            ));
        }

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

        ImportJobRepository::insert_job(
            pool,
            &doc_id,
            source_path,
            &temp_file_path.to_string_lossy(),
            "pending",
        )
        .await?;

        ImportJobRepository::update_job_status(pool, &doc_id, "copying", None).await?;

        if injector.fail_staging_write {
            let _ = fs::remove_file(&temp_file_path);
            ImportJobRepository::update_job_status(
                pool,
                &doc_id,
                "failed",
                Some("注入 staging 写入失败"),
            )
            .await?;
            return Err(AppError::FileSystemError(
                "注入 Staging 写入错误".to_string(),
            ));
        }

        if let Err(e) = fs::copy(src_path, &temp_file_path) {
            let _ = fs::remove_file(&temp_file_path);
            ImportJobRepository::update_job_status(pool, &doc_id, "failed", Some(&e.to_string()))
                .await?;
            return Err(AppError::FileSystemError(format!(
                "复制文件到Staging失败: {}",
                e
            )));
        }

        let copied_size = fs::metadata(&temp_file_path)?.len() as i64;
        if copied_size != file_size {
            let _ = fs::remove_file(&temp_file_path);
            return Err(AppError::FileSystemError(
                "Staging复制文件大小不匹配".to_string(),
            ));
        }
        let copied_hash = compute_file_sha256(&temp_file_path)?;
        if copied_hash != file_hash {
            let _ = fs::remove_file(&temp_file_path);
            return Err(AppError::FileSystemError(
                "Staging复制文件哈希不匹配".to_string(),
            ));
        }

        let mut tx = match pool.begin().await {
            Ok(t) => t,
            Err(e) => {
                let _ = fs::remove_file(&temp_file_path);
                return Err(AppError::DatabaseError(format!(
                    "无法开启数据库事务: {}",
                    e
                )));
            }
        };

        if injector.fail_db_insert {
            let _ = tx.rollback().await;
            if temp_file_path.exists() {
                let _ = fs::remove_file(&temp_file_path);
            }
            return Err(AppError::DatabaseError("注入数据库写入错误".to_string()));
        }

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
            original_path: Some(source_path.to_string()),
            managed_relative_path: Some(format!("library/pdf/{}", final_name)),
            file_hash,
            file_size,
            page_count: None,
            last_page: 1,
            last_position: None,
            cover_relative_path: None,
            is_favorite: 0,
            created_at: now.clone(),
            updated_at: now,
            import_status: "ready".to_string(),
            metadata_status: "pending".to_string(),
        };

        if let Err(e) = DocumentRepository::insert_document_in_tx(&mut tx, &doc).await {
            let _ = tx.rollback().await;
            if temp_file_path.exists() {
                let _ = fs::remove_file(&temp_file_path);
            }
            return Err(e);
        }

        if injector.fail_rename {
            let _ = tx.rollback().await;
            if temp_file_path.exists() {
                let _ = fs::remove_file(&temp_file_path);
            }
            return Err(AppError::FileSystemError("注入重命名错误".to_string()));
        }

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

        if injector.fail_commit {
            let _ = tx.rollback().await;
            if final_file_path.exists() {
                let _ = fs::remove_file(&final_file_path);
            }
            if temp_file_path.exists() {
                let _ = fs::remove_file(&temp_file_path);
            }
            return Err(AppError::DatabaseError("注入数据库提交错误".to_string()));
        }

        if let Err(e) = tx.commit().await {
            if final_file_path.exists() {
                let _ = fs::remove_file(&final_file_path);
            }
            if temp_file_path.exists() {
                let _ = fs::remove_file(&temp_file_path);
            }
            return Err(AppError::DatabaseError(format!(
                "提交导入文档事务失败: {}",
                e
            )));
        }

        let _ = ImportJobRepository::delete_job(pool, &doc_id).await;

        Ok(doc)
    }
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ConsistencyReport {
    pub cleaned_temp_imports: usize,
    pub cleaned_temp_questions: usize,
    pub missing_questions_marked: usize,
    pub orphan_questions_recovered: usize,
    pub orphan_documents_recovered: usize,
    pub missing_documents_marked: usize,
}

pub struct VaultConsistencyService;

impl VaultConsistencyService {
    pub async fn scan_on_startup(
        pool: &sqlx::SqlitePool,
        vault_path: &str,
        max_age_secs: u64,
    ) -> Result<ConsistencyReport, AppError> {
        use sqlx::Row;
        let mut report = ConsistencyReport::default();
        let vault = Path::new(vault_path);

        // 1. Clean staging/imports/*.tmp older than max_age_secs
        let imports_dir = vault.join("staging").join("imports");
        if imports_dir.exists() {
            if let Ok(entries) = fs::read_dir(imports_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("tmp") {
                        if let Ok(meta) = fs::metadata(&path) {
                            if let Ok(modified) = meta.modified() {
                                if let Ok(elapsed) = modified.elapsed() {
                                    if elapsed.as_secs() > max_age_secs
                                        && fs::remove_file(&path).is_ok()
                                    {
                                        report.cleaned_temp_imports += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Also clean up import job records in DB
        let unfinished_jobs = ImportJobRepository::get_all_jobs(pool).await?;
        for (job_id, temp_path) in unfinished_jobs {
            let t_path = Path::new(&temp_path);
            if t_path.exists() {
                let _ = fs::remove_file(t_path);
            }
            let _ = ImportJobRepository::delete_job(pool, &job_id).await;
        }

        // 2. Clean staging/questions/*.tmp older than max_age_secs
        let questions_dir = vault.join("staging").join("questions");
        if questions_dir.exists() {
            if let Ok(entries) = fs::read_dir(questions_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("tmp") {
                        if let Ok(meta) = fs::metadata(&path) {
                            if let Ok(modified) = meta.modified() {
                                if let Ok(elapsed) = modified.elapsed() {
                                    if elapsed.as_secs() > max_age_secs
                                        && fs::remove_file(&path).is_ok()
                                    {
                                        report.cleaned_temp_questions += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Database has question asset but physical crop file is missing -> mark status='suspended'
        let card_rows = sqlx::query(
            "SELECT qc.id, qc.status, qa.relative_path 
             FROM question_cards qc
             JOIN question_assets qa ON qc.id = qa.question_id AND qa.is_primary = 1
             WHERE qa.deleted_at IS NULL",
        )
        .fetch_all(pool)
        .await?;
        for row in &card_rows {
            let card_id: String = row.get("id");
            let card_status: String = row.get("status");
            let rel_path: String = row.get("relative_path");
            let card_path = vault.join(&rel_path);
            if !card_path.exists() && card_status != "suspended" {
                sqlx::query("UPDATE question_cards SET status = ?, updated_at = ? WHERE id = ?")
                    .bind("suspended")
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(&card_id)
                    .execute(pool)
                    .await?;
                report.missing_questions_marked += 1;
            }
        }

        // 4. Physical image exists but database has no question asset -> move to recovery/orphans/
        let formal_questions_dir = vault.join("assets").join("questions");
        if formal_questions_dir.exists() {
            if let Ok(entries) = fs::read_dir(&formal_questions_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        let filename = path.file_name().unwrap().to_string_lossy().to_string();
                        let rel_path = format!("assets/questions/{}", filename);
                        let count: i32 = sqlx::query_scalar(
                            "SELECT COUNT(*) FROM question_assets WHERE relative_path = ? AND deleted_at IS NULL"
                        )
                        .bind(&rel_path)
                        .fetch_one(pool)
                        .await?;

                        if count == 0 {
                            let orphans_dest_dir = vault
                                .join("recovery")
                                .join("orphans")
                                .join("assets")
                                .join("questions");
                            let _ = fs::create_dir_all(&orphans_dest_dir);
                            let dest_path = orphans_dest_dir.join(&filename);
                            if fs::rename(&path, &dest_path).is_ok() {
                                report.orphan_questions_recovered += 1;
                            }
                        }
                    }
                }
            }
        }

        // 5. Managed PDF exists but database has no document -> move to recovery/orphans/
        let library_dir = vault.join("library").join("pdf");
        if library_dir.exists() {
            if let Ok(entries) = fs::read_dir(&library_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("pdf") {
                        let filename = path.file_name().unwrap().to_string_lossy().to_string();
                        let rel_path = format!("library/pdf/{}", filename);
                        let count: i32 = sqlx::query_scalar(
                            "SELECT COUNT(*) FROM documents WHERE managed_relative_path = ?",
                        )
                        .bind(&rel_path)
                        .fetch_one(pool)
                        .await?;

                        if count == 0 {
                            let orphans_dest_dir = vault
                                .join("recovery")
                                .join("orphans")
                                .join("library")
                                .join("pdf");
                            let _ = fs::create_dir_all(&orphans_dest_dir);
                            let dest_path = orphans_dest_dir.join(&filename);
                            if fs::rename(&path, &dest_path).is_ok() {
                                report.orphan_documents_recovered += 1;
                            }
                        }
                    }
                }
            }
        }

        // 6. Document exists but managed PDF is missing -> mark import_status='missing'
        let doc_rows = sqlx::query(
            "SELECT id, managed_relative_path FROM documents WHERE storage_mode = 'managed' AND import_status = 'ready'"
        )
        .fetch_all(pool)
        .await?;
        for row in &doc_rows {
            let doc_id: String = row.get("id");
            let managed_path: Option<String> = row.get("managed_relative_path");
            if let Some(ref relative) = managed_path {
                let doc_path = vault.join(relative);
                if !doc_path.exists() {
                    sqlx::query(
                        "UPDATE documents SET import_status = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind("missing")
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(&doc_id)
                    .execute(pool)
                    .await?;
                    report.missing_documents_marked += 1;
                }
            }
        }

        Ok(report)
    }
}

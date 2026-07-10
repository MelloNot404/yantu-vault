use crate::domain::{Document, QuestionCard};
use crate::errors::AppError;
use sqlx::{Row, SqlitePool};

pub struct DocumentRepository;

impl DocumentRepository {
    pub async fn insert_document_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        doc: &Document,
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO documents (
                id, category_id, title, original_filename, storage_mode, 
                original_path, managed_relative_path, file_hash, file_size, 
                page_count, last_page, last_position, cover_relative_path, 
                is_favorite, created_at, updated_at, import_status, metadata_status
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&doc.id)
        .bind(&doc.category_id)
        .bind(&doc.title)
        .bind(&doc.original_filename)
        .bind(&doc.storage_mode)
        .bind(&doc.original_path)
        .bind(&doc.managed_relative_path)
        .bind(&doc.file_hash)
        .bind(doc.file_size)
        .bind(doc.page_count)
        .bind(doc.last_page)
        .bind(&doc.last_position)
        .bind(&doc.cover_relative_path)
        .bind(doc.is_favorite)
        .bind(&doc.created_at)
        .bind(&doc.updated_at)
        .bind(&doc.import_status)
        .bind("clean")
        .execute(&mut **tx)
        .await?;

        Ok(())
    }

    pub async fn insert_document(pool: &SqlitePool, doc: &Document) -> Result<(), AppError> {
        let mut tx = pool.begin().await?;
        Self::insert_document_in_tx(&mut tx, doc).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_document_by_id(
        pool: &SqlitePool,
        id: &str,
    ) -> Result<Option<Document>, AppError> {
        let row = sqlx::query("SELECT * FROM documents WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;

        if let Some(r) = row {
            Ok(Some(Document {
                id: r.get("id"),
                category_id: r.get("category_id"),
                title: r.get("title"),
                original_filename: r.get("original_filename"),
                storage_mode: r.get("storage_mode"),
                original_path: r.get("original_path"),
                managed_relative_path: r.get("managed_relative_path"),
                file_hash: r.get("file_hash"),
                file_size: r.get("file_size"),
                page_count: r.get("page_count"),
                last_page: r.get("last_page"),
                last_position: r.get("last_position"),
                cover_relative_path: r.get("cover_relative_path"),
                is_favorite: r.get("is_favorite"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                import_status: r.get("import_status"),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn get_document_by_hash(
        pool: &SqlitePool,
        hash: &str,
    ) -> Result<Option<Document>, AppError> {
        let row =
            sqlx::query("SELECT * FROM documents WHERE file_hash = ? AND import_status = 'ready'")
                .bind(hash)
                .fetch_optional(pool)
                .await?;

        if let Some(r) = row {
            Ok(Some(Document {
                id: r.get("id"),
                category_id: r.get("category_id"),
                title: r.get("title"),
                original_filename: r.get("original_filename"),
                storage_mode: r.get("storage_mode"),
                original_path: r.get("original_path"),
                managed_relative_path: r.get("managed_relative_path"),
                file_hash: r.get("file_hash"),
                file_size: r.get("file_size"),
                page_count: r.get("page_count"),
                last_page: r.get("last_page"),
                last_position: r.get("last_position"),
                cover_relative_path: r.get("cover_relative_path"),
                is_favorite: r.get("is_favorite"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                import_status: r.get("import_status"),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn update_page_count(
        pool: &SqlitePool,
        id: &str,
        page_count: i32,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE documents SET page_count = ?, updated_at = ? WHERE id = ?")
            .bind(page_count)
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn get_all_documents(pool: &SqlitePool) -> Result<Vec<Document>, AppError> {
        let rows = sqlx::query(
            "SELECT * FROM documents 
             WHERE (import_status = 'ready' OR import_status = 'missing') 
               AND deleted_at IS NULL 
             ORDER BY last_opened_at DESC, created_at DESC"
        )
        .fetch_all(pool)
        .await?;

        let mut docs = Vec::new();
        for r in rows {
            docs.push(Document {
                id: r.get("id"),
                category_id: r.get("category_id"),
                title: r.get("title"),
                original_filename: r.get("original_filename"),
                storage_mode: r.get("storage_mode"),
                original_path: r.get("original_path"),
                managed_relative_path: r.get("managed_relative_path"),
                file_hash: r.get("file_hash"),
                file_size: r.get("file_size"),
                page_count: r.get("page_count"),
                last_page: r.get("last_page"),
                last_position: r.get("last_position"),
                cover_relative_path: r.get("cover_relative_path"),
                is_favorite: r.get("is_favorite"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                import_status: r.get("import_status"),
            });
        }
        Ok(docs)
    }
}

pub struct QuestionRepository;

impl QuestionRepository {
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_card_and_asset_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        card: &QuestionCard,
        asset_id: &str,
        file_size: i64,
        file_hash: &str,
        width: i32,
        height: i32,
    ) -> Result<(), AppError> {
        // 1. Insert Question Card
        sqlx::query(
            "INSERT INTO question_cards (
                id, document_id, page_number, crop_x, crop_y, crop_width, crop_height,
                page_rotation, coordinate_version, title, difficulty, status,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&card.id)
        .bind(&card.document_id)
        .bind(card.page_number)
        .bind(card.crop_x)
        .bind(card.crop_y)
        .bind(card.crop_width)
        .bind(card.crop_height)
        .bind(card.page_rotation)
        .bind(card.coordinate_version)
        .bind(&card.title)
        .bind(&card.difficulty)
        .bind(&card.status)
        .bind(&card.created_at)
        .bind(&card.updated_at)
        .execute(&mut **tx)
        .await?;

        // 2. Insert Primary Question Asset
        sqlx::query(
            "INSERT INTO question_assets (
                id, question_id, asset_type, relative_path, width, height,
                file_size, file_hash, sort_order, is_primary, created_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, 1, ?)",
        )
        .bind(asset_id)
        .bind(&card.id)
        .bind("question")
        .bind(&card.relative_path)
        .bind(width)
        .bind(height)
        .bind(file_size)
        .bind(file_hash)
        .bind(&card.created_at)
        .execute(&mut **tx)
        .await?;

        Ok(())
    }

    /// Inserts a question card and its primary asset inside a transaction.
    /// Rollbacks database changes if any SQL queries fail.
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_question_card_with_asset(
        pool: &SqlitePool,
        card: &QuestionCard,
        asset_id: &str,
        _relative_path: &str,
        file_size: i64,
        file_hash: &str,
        width: i32,
        height: i32,
    ) -> Result<(), AppError> {
        let mut tx = pool.begin().await?;
        Self::insert_card_and_asset_in_tx(
            &mut tx,
            card,
            asset_id,
            file_size,
            file_hash,
            width,
            height,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_questions_by_document(
        pool: &SqlitePool,
        doc_id: &str,
    ) -> Result<Vec<QuestionCard>, AppError> {
        let rows = sqlx::query(
            "SELECT qc.*, qa.relative_path 
             FROM question_cards qc
             JOIN question_assets qa ON qc.id = qa.question_id
             WHERE qc.document_id = ? AND qa.is_primary = 1 AND qa.deleted_at IS NULL",
        )
        .bind(doc_id)
        .fetch_all(pool)
        .await?;

        let mut cards = Vec::new();
        for r in rows {
            cards.push(QuestionCard {
                id: r.get("id"),
                document_id: r.get("document_id"),
                page_number: r.get("page_number"),
                crop_x: r.get("crop_x"),
                crop_y: r.get("crop_y"),
                crop_width: r.get("crop_width"),
                crop_height: r.get("crop_height"),
                page_rotation: r.get("page_rotation"),
                coordinate_version: r.get("coordinate_version"),
                title: r.get("title"),
                difficulty: r.get("difficulty"),
                status: r.get("status"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                relative_path: r.get("relative_path"),
                absolute_path: None,
            });
        }
        Ok(cards)
    }

    pub async fn get_cards_by_document_id(
        pool: &SqlitePool,
        doc_id: &str,
    ) -> Result<Vec<QuestionCard>, AppError> {
        Self::get_questions_by_document(pool, doc_id).await
    }

    pub async fn get_question_by_id(
        pool: &SqlitePool,
        id: &str,
    ) -> Result<Option<QuestionCard>, AppError> {
        let row = sqlx::query(
            "SELECT qc.*, qa.relative_path 
             FROM question_cards qc
             LEFT JOIN question_assets qa ON qc.id = qa.question_id AND qa.is_primary = 1 AND qa.deleted_at IS NULL
             WHERE qc.id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

        if let Some(r) = row {
            Ok(Some(QuestionCard {
                id: r.get("id"),
                document_id: r.get("document_id"),
                page_number: r.get("page_number"),
                crop_x: r.get("crop_x"),
                crop_y: r.get("crop_y"),
                crop_width: r.get("crop_width"),
                crop_height: r.get("crop_height"),
                page_rotation: r.get("page_rotation"),
                coordinate_version: r.get("coordinate_version"),
                title: r.get("title"),
                difficulty: r.get("difficulty"),
                status: r.get("status"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                relative_path: r.try_get("relative_path").unwrap_or_default(),
                absolute_path: None,
            }))
        } else {
            Ok(None)
        }
    }
}

pub struct ImportJobRepository;

impl ImportJobRepository {
    pub async fn insert_job(
        pool: &SqlitePool,
        id: &str,
        original_path: &str,
        temp_path: &str,
        status: &str,
    ) -> Result<(), AppError> {
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO document_import_jobs (id, original_path, temp_path, status, created_at, updated_at) 
             VALUES (?, ?, ?, ?, ?, ?)"
        )
        .bind(id)
        .bind(original_path)
        .bind(temp_path)
        .bind(status)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn update_job_status(
        pool: &SqlitePool,
        id: &str,
        status: &str,
        error_message: Option<&str>,
    ) -> Result<(), AppError> {
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE document_import_jobs SET status = ?, error_message = ?, updated_at = ? WHERE id = ?"
        )
        .bind(status)
        .bind(error_message)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn delete_job(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
        sqlx::query("DELETE FROM document_import_jobs WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn get_all_jobs(pool: &SqlitePool) -> Result<Vec<(String, String)>, AppError> {
        let rows = sqlx::query("SELECT id, temp_path FROM document_import_jobs")
            .fetch_all(pool)
            .await?;
        let mut jobs = Vec::new();
        for r in rows {
            jobs.push((r.get("id"), r.get("temp_path")));
        }
        Ok(jobs)
    }
}

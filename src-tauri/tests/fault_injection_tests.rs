use std::fs;
use std::path::Path;
use tauri_app_lib::database::initialize_database;
use tauri_app_lib::errors::AppError;
use tauri_app_lib::repositories::{DocumentRepository, QuestionRepository};
use tauri_app_lib::services::{
    DocumentImportService, FailureInjector, QuestionPersistenceService, QuestionSaveInput,
    VaultConsistencyService,
};
use uuid::Uuid;

async fn setup_test_vault(name: &str) -> (sqlx::SqlitePool, String) {
    let temp_uuid = Uuid::new_v4().to_string();
    let vault_dir = std::env::temp_dir().join(format!("yantu_test_{}_{}", name, temp_uuid));
    let vault_path = vault_dir.to_string_lossy().to_string();

    // Create vault directories
    fs::create_dir_all(vault_dir.join("data")).unwrap();
    fs::create_dir_all(vault_dir.join("staging").join("questions")).unwrap();
    fs::create_dir_all(vault_dir.join("staging").join("imports")).unwrap();
    fs::create_dir_all(vault_dir.join("assets").join("questions")).unwrap();
    fs::create_dir_all(vault_dir.join("library").join("pdf")).unwrap();

    let pool = initialize_database(&vault_path).await.unwrap();
    (pool, vault_path)
}

#[tokio::test]
async fn test_question_save_failures() {
    let (pool, vault_path) = setup_test_vault("q_fail").await;

    // Pre-insert a document for associations
    let now = chrono::Utc::now().to_rfc3339();
    let doc = tauri_app_lib::domain::Document {
        id: "doc-1".to_string(),
        category_id: None,
        title: "Test Doc".to_string(),
        original_filename: "test.pdf".to_string(),
        storage_mode: "managed".to_string(),
        original_path: Some("orig/path".to_string()),
        managed_relative_path: Some("library/pdf/doc-1.pdf".to_string()),
        file_hash: "hash-doc".to_string(),
        file_size: 100,
        page_count: Some(10),
        last_page: 1,
        last_position: None,
        cover_relative_path: None,
        is_favorite: 0,
        created_at: now.clone(),
        updated_at: now,
        import_status: "ready".to_string(),
        metadata_status: "pending".to_string(),
    };
    let mut doc_tx = pool.begin().await.unwrap();
    DocumentRepository::insert_document_in_tx(&mut doc_tx, &doc)
        .await
        .unwrap();
    doc_tx.commit().await.unwrap();

    let make_input = || QuestionSaveInput {
        document_id: "doc-1".to_string(),
        page_number: 2,
        crop_x: 0.1,
        crop_y: 0.1,
        crop_width: 0.2,
        crop_height: 0.2,
        page_rotation: 0,
        title: "Crop Test".to_string(),
        image_bytes: b"\x89PNG\r\n\x1a\nDATA_MOCK".to_vec(), // valid png magic
        mime_type: "image/png".to_string(),
        width: 100,
        height: 100,
    };

    // 1. Staging write failure injection
    let injector = FailureInjector {
        fail_staging_write: true,
        ..Default::default()
    };
    let res =
        QuestionPersistenceService::save_question(&pool, &vault_path, make_input(), &injector)
            .await;
    assert!(res.is_err());
    // verify cleanliness
    let cards = QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
        .await
        .unwrap();
    assert_eq!(cards.len(), 0);
    // staging and assets questions dirs should be empty
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("assets").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 2. Staging sync failure injection
    let injector = FailureInjector {
        fail_staging_sync: true,
        ..Default::default()
    };
    let res =
        QuestionPersistenceService::save_question(&pool, &vault_path, make_input(), &injector)
            .await;
    assert!(res.is_err());
    assert_eq!(
        QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 3. Database insert failure injection
    let injector = FailureInjector {
        fail_db_insert: true,
        ..Default::default()
    };
    let res =
        QuestionPersistenceService::save_question(&pool, &vault_path, make_input(), &injector)
            .await;
    assert!(res.is_err());
    assert_eq!(
        QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 4. Rename failure injection
    let injector = FailureInjector {
        fail_rename: true,
        ..Default::default()
    };
    let res =
        QuestionPersistenceService::save_question(&pool, &vault_path, make_input(), &injector)
            .await;
    assert!(res.is_err());
    assert_eq!(
        QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 5. Commit failure injection
    let injector = FailureInjector {
        fail_commit: true,
        ..Default::default()
    };
    let res =
        QuestionPersistenceService::save_question(&pool, &vault_path, make_input(), &injector)
            .await;
    assert!(res.is_err());
    assert_eq!(
        QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("assets").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 6. Normal save success
    let res = QuestionPersistenceService::save_question(
        &pool,
        &vault_path,
        make_input(),
        &FailureInjector::default(),
    )
    .await;
    assert!(res.is_ok(), "Normal save failed: {:?}", res.err());
    let card_id = res.unwrap();
    let cards = QuestionRepository::get_cards_by_document_id(&pool, "doc-1")
        .await
        .unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, card_id);

    // files exist check
    let formal_file = Path::new(&vault_path)
        .join("assets")
        .join("questions")
        .join(format!("{}.png", card_id));
    assert!(formal_file.exists());
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("questions"))
            .unwrap()
            .count(),
        0
    );

    // 7. Duplicate key collision
    // Try to pre-insert the exact card ID in DB, and then save
    // Here we can test duplicate key constraint. But since we generate random UUIDs internally in save_question,
    // we can test file path collision or we can test unique key constraint in sqlite.
    // Let's call the repository insert directly to verify UNIQUE constraint rollback.
    let mut tx = pool.begin().await.unwrap();
    let dup_res = QuestionRepository::insert_card_and_asset_in_tx(
        &mut tx,
        &cards[0],
        "another-asset",
        100,
        "hash2",
        100,
        100,
    )
    .await;
    assert!(dup_res.is_err());
    let _ = tx.rollback().await;

    let _ = fs::remove_dir_all(&vault_path);
}

#[tokio::test]
async fn test_document_import_failures() {
    let (pool, vault_path) = setup_test_vault("doc_fail").await;

    // Write a dummy source file
    let temp_src = Path::new(&vault_path).join("src_doc.pdf");
    fs::write(&temp_src, b"%PDF-1.4\ncontent").unwrap();

    // 1. Staging write failure
    let injector = FailureInjector {
        fail_staging_write: true,
        ..Default::default()
    };
    let res = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &injector,
    )
    .await;
    assert!(res.is_err());
    assert_eq!(
        DocumentRepository::get_all_documents(&pool)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("imports"))
            .unwrap()
            .count(),
        0
    );

    // 2. Db insert failure
    let injector = FailureInjector {
        fail_db_insert: true,
        ..Default::default()
    };
    let res = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &injector,
    )
    .await;
    assert!(res.is_err());
    assert_eq!(
        DocumentRepository::get_all_documents(&pool)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("imports"))
            .unwrap()
            .count(),
        0
    );

    // 3. Rename failure
    let injector = FailureInjector {
        fail_rename: true,
        ..Default::default()
    };
    let res = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &injector,
    )
    .await;
    assert!(res.is_err());
    assert_eq!(
        DocumentRepository::get_all_documents(&pool)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("imports"))
            .unwrap()
            .count(),
        0
    );

    // 4. Commit failure
    let injector = FailureInjector {
        fail_commit: true,
        ..Default::default()
    };
    let res = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &injector,
    )
    .await;
    assert!(res.is_err());
    assert_eq!(
        DocumentRepository::get_all_documents(&pool)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("imports"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("library").join("pdf"))
            .unwrap()
            .count(),
        0
    );

    // 5. Normal import success
    let res = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &FailureInjector::default(),
    )
    .await;
    assert!(res.is_ok());
    let doc = res.unwrap();
    let docs = DocumentRepository::get_all_documents(&pool).await.unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].id, doc.id);
    let final_file = Path::new(&vault_path)
        .join("library")
        .join("pdf")
        .join(format!("{}.pdf", doc.id));
    assert!(final_file.exists());
    assert_eq!(
        fs::read_dir(Path::new(&vault_path).join("staging").join("imports"))
            .unwrap()
            .count(),
        0
    );

    // 6. Duplicate hash check
    let res_dup = DocumentImportService::import_document(
        &pool,
        &vault_path,
        &temp_src.to_string_lossy(),
        &FailureInjector::default(),
    )
    .await;
    assert!(res_dup.is_err());
    if let Err(AppError::DuplicateDocumentError(id)) = res_dup {
        assert_eq!(id, doc.id);
    } else {
        panic!("Expected DuplicateDocumentError");
    }

    let _ = fs::remove_dir_all(&vault_path);
}

#[tokio::test]
async fn test_vault_consistency_service() {
    let (pool, vault_path) = setup_test_vault("consistency").await;
    let vault = Path::new(&vault_path);

    // Prepare scenarios:
    // 1. A staging/imports/*.tmp file older than max_age (e.g. max_age = 1 second)
    let old_import_tmp = vault.join("staging").join("imports").join("old_import.tmp");
    fs::write(&old_import_tmp, b"temp").unwrap();

    // 2. A staging/questions/*.tmp file older than max_age
    let old_question_tmp = vault
        .join("staging")
        .join("questions")
        .join("old_question.tmp");
    fs::write(&old_question_tmp, b"temp").unwrap();

    // 3. Database has question card but physical crop image is missing -> should mark status='missing'
    let now = chrono::Utc::now().to_rfc3339();
    let card = tauri_app_lib::domain::QuestionCard {
        id: "missing-card".to_string(),
        document_id: "doc-123".to_string(),
        page_number: 1,
        crop_x: 0.0,
        crop_y: 0.0,
        crop_width: 0.5,
        crop_height: 0.5,
        page_rotation: 0,
        coordinate_version: 1,
        title: "Missing".to_string(),
        difficulty: "normal".to_string(),
        status: "new".to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
        relative_path: "assets/questions/missing-card.png".to_string(),
        absolute_path: None,
    };
    // Need a document for FK constraint
    let doc_for_fk = tauri_app_lib::domain::Document {
        id: "doc-123".to_string(),
        category_id: None,
        title: "FK Doc".to_string(),
        original_filename: "fk.pdf".to_string(),
        storage_mode: "managed".to_string(),
        original_path: None,
        managed_relative_path: Some("library/pdf/doc-123.pdf".to_string()),
        file_hash: "hash-fk".to_string(),
        file_size: 50,
        page_count: None,
        last_page: 1,
        last_position: None,
        cover_relative_path: None,
        is_favorite: 0,
        created_at: now.clone(),
        updated_at: now.clone(),
        import_status: "ready".to_string(),
        metadata_status: "pending".to_string(),
    };
    let mut fk_tx = pool.begin().await.unwrap();
    DocumentRepository::insert_document_in_tx(&mut fk_tx, &doc_for_fk)
        .await
        .unwrap();
    fk_tx.commit().await.unwrap();
    // Create the FK doc's PDF so it won't be marked missing
    fs::write(
        vault.join("library").join("pdf").join("doc-123.pdf"),
        b"%PDF",
    )
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    QuestionRepository::insert_card_and_asset_in_tx(
        &mut tx,
        &card,
        "asset-123",
        100,
        "hash",
        100,
        100,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // 4. Physical image exists but database has no question asset -> should move to recovery/orphans/assets/questions/
    let orphan_img = vault
        .join("assets")
        .join("questions")
        .join("orphan-card.png");
    fs::write(&orphan_img, b"data").unwrap();

    // 5. Managed PDF exists but database has no document -> should move to recovery/orphans/library/pdf/
    let orphan_pdf = vault.join("library").join("pdf").join("orphan-doc.pdf");
    fs::write(&orphan_pdf, b"%PDF-1.4").unwrap();

    // 6. Document exists but managed PDF is missing -> should mark missing
    let doc = tauri_app_lib::domain::Document {
        id: "missing-doc".to_string(),
        category_id: None,
        title: "Missing Doc".to_string(),
        original_filename: "missing.pdf".to_string(),
        storage_mode: "managed".to_string(),
        original_path: Some("orig/path".to_string()),
        managed_relative_path: Some("library/pdf/missing-doc.pdf".to_string()),
        file_hash: "hash-missing-doc".to_string(),
        file_size: 100,
        page_count: Some(5),
        last_page: 1,
        last_position: None,
        cover_relative_path: None,
        is_favorite: 0,
        created_at: now.clone(),
        updated_at: now,
        import_status: "ready".to_string(),
        metadata_status: "pending".to_string(),
    };
    let mut doc_tx = pool.begin().await.unwrap();
    DocumentRepository::insert_document_in_tx(&mut doc_tx, &doc)
        .await
        .unwrap();
    doc_tx.commit().await.unwrap();

    // Wait 2 seconds to make sure modified time exceeds max_age_secs = 1
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    // Run consistency scan!
    let report = VaultConsistencyService::scan_on_startup(&pool, &vault_path, 1)
        .await
        .unwrap();

    // Assert counts
    assert_eq!(report.cleaned_temp_imports, 1);
    assert_eq!(report.cleaned_temp_questions, 1);
    assert_eq!(report.missing_questions_marked, 1);
    assert_eq!(report.orphan_questions_recovered, 1);
    assert_eq!(report.orphan_documents_recovered, 1);
    assert_eq!(report.missing_documents_marked, 1);

    // Verify disk outcomes:
    // staging files deleted
    assert!(!old_import_tmp.exists());
    assert!(!old_question_tmp.exists());

    // missing card status updated to "suspended" (since 'missing' violates CHECK constraint)
    let updated_card = QuestionRepository::get_question_by_id(&pool, "missing-card")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated_card.status, "suspended");

    // orphans moved
    assert!(!orphan_img.exists());
    assert!(vault
        .join("recovery")
        .join("orphans")
        .join("assets")
        .join("questions")
        .join("orphan-card.png")
        .exists());

    assert!(!orphan_pdf.exists());
    assert!(vault
        .join("recovery")
        .join("orphans")
        .join("library")
        .join("pdf")
        .join("orphan-doc.pdf")
        .exists());

    // missing document status updated to "missing"
    let updated_doc = DocumentRepository::get_document_by_id(&pool, "missing-doc")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated_doc.import_status, "missing");

    let _ = fs::remove_dir_all(&vault_path);
}

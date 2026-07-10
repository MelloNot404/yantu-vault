use std::fs;
use uuid::Uuid;
use sqlx::SqlitePool;
use tauri_app_lib::repositories::QuestionRepository;
use tauri_app_lib::domain::QuestionCard;

#[tokio::test]
async fn test_fault_injection_db_failure() {
    let temp_uuid = Uuid::new_v4().to_string();
    let vault_dir = std::env::temp_dir().join(format!("yantu_fault_db_{}", temp_uuid));
    fs::create_dir_all(&vault_dir).unwrap();

    let db_path = vault_dir.join("app.db");
    let pool = SqlitePool::connect(&format!("sqlite:{}?mode=rwc", db_path.to_string_lossy())).await.unwrap();

    // Create schema tables manually for isolated testing
    sqlx::query("CREATE TABLE question_cards (id TEXT PRIMARY KEY, document_id TEXT NOT NULL, page_number INTEGER, crop_x REAL, crop_y REAL, crop_width REAL, crop_height REAL, page_rotation INTEGER, coordinate_version INTEGER, title TEXT, difficulty TEXT, status TEXT, created_at TEXT, updated_at TEXT)")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("CREATE TABLE question_assets (id TEXT PRIMARY KEY, question_id TEXT NOT NULL, asset_type TEXT, relative_path TEXT, width INTEGER, height INTEGER, file_size INTEGER, file_hash TEXT, sort_order INTEGER, is_primary INTEGER, created_at TEXT)")
        .execute(&pool)
        .await
        .unwrap();

    let mut tx = pool.begin().await.unwrap();

    let card = QuestionCard {
        id: "card-uniq".to_string(),
        document_id: "doc-123".to_string(),
        page_number: 1,
        crop_x: 0.1,
        crop_y: 0.1,
        crop_width: 0.2,
        crop_height: 0.2,
        page_rotation: 0,
        coordinate_version: 1,
        title: "Test".to_string(),
        difficulty: "normal".to_string(),
        status: "new".to_string(),
        created_at: "now".to_string(),
        updated_at: "now".to_string(),
        relative_path: "relative/path".to_string(),
        absolute_path: None,
    };

    // Insert first succeeds
    let res = QuestionRepository::insert_card_and_asset_in_tx(
        &mut tx,
        &card,
        "asset-uniq-1",
        15,
        "hash",
        100,
        100,
    ).await;
    assert!(res.is_ok());

    // Insert second with duplicate card ID fails UNIQUE constraint
    let res_fail = QuestionRepository::insert_card_and_asset_in_tx(
        &mut tx,
        &card,
        "asset-uniq-2",
        15,
        "hash",
        100,
        100,
    ).await;
    assert!(res_fail.is_err());

    let _ = tx.rollback().await;
    let _ = fs::remove_dir_all(&vault_dir);
}

#[tokio::test]
async fn test_fault_injection_rename_failure() {
    let temp_uuid = Uuid::new_v4().to_string();
    let vault_dir = std::env::temp_dir().join(format!("yantu_fault_rename_{}", temp_uuid));
    fs::create_dir_all(&vault_dir).unwrap();

    let staging_file = vault_dir.join("staging.tmp");
    fs::write(&staging_file, b"data").unwrap();

    // Create a directory at the target rename path to trigger OS rename failure
    let conflict_dir = vault_dir.join("conflict_dir");
    fs::create_dir_all(&conflict_dir).unwrap();

    let rename_res = fs::rename(&staging_file, &conflict_dir);
    assert!(rename_res.is_err());

    assert!(staging_file.exists());
    let _ = fs::remove_dir_all(&vault_dir);
}

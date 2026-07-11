use std::fs;
use tauri_app_lib::database;
use tauri_app_lib::domain::{Document, QuestionCard};
use tauri_app_lib::errors::AppError;
use tauri_app_lib::filesystem;
use tauri_app_lib::repositories::{DocumentRepository, QuestionRepository};
use uuid::Uuid;

const EPSILON: f64 = 1e-6;

#[tokio::test]
async fn test_vault_persistence_roundtrip() -> Result<(), AppError> {
    // 1. Setup a unique temporary Vault directory
    let temp_uuid = Uuid::new_v4().to_string();
    let temp_vault_dir = std::env::temp_dir().join(format!("yantu_vault_test_{}", temp_uuid));
    let vault_path = temp_vault_dir.to_string_lossy().to_string();

    // 2. Initialize Vault folders
    filesystem::initialize_vault_directories(&vault_path)?;

    // 3. Connect to database and run migrations
    let pool = database::initialize_database(&vault_path).await?;

    // 4. Create and insert document
    let doc_id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let doc = Document {
        id: doc_id.clone(),
        category_id: None,
        title: "测试PDF".to_string(),
        original_filename: "test.pdf".to_string(),
        storage_mode: "managed".to_string(),
        original_path: Some("C:/test.pdf".to_string()),
        managed_relative_path: Some(format!("library/pdf/{}.pdf", doc_id)),
        file_hash: "abcd1234hash".to_string(),
        file_size: 1024,
        page_count: Some(10),
        last_page: 1,
        last_position: None,
        cover_relative_path: None,
        is_favorite: 0,
        created_at: now.clone(),
        updated_at: now.clone(),
        import_status: "ready".to_string(),
        metadata_status: "pending".to_string(),
    };
    DocumentRepository::insert_document(&pool, &doc).await?;

    // 5. Create and save question card & asset
    let question_id = Uuid::new_v4().to_string();
    let asset_id = Uuid::new_v4().to_string();
    let target_x = 0.123456;
    let target_y = 0.654321;
    let target_w = 0.333333;
    let target_h = 0.222222;

    let card = QuestionCard {
        id: question_id.clone(),
        document_id: doc_id.clone(),
        page_number: 3,
        crop_x: target_x,
        crop_y: target_y,
        crop_width: target_w,
        crop_height: target_h,
        page_rotation: 90,
        coordinate_version: 1,
        title: "测试截题".to_string(),
        difficulty: "normal".to_string(),
        status: "new".to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
        relative_path: format!("assets/questions/{}.webp", question_id),
        absolute_path: None,
    };

    // Simulate writing crop image file
    let img_filename = format!("{}.webp", question_id);
    let img_filepath = temp_vault_dir
        .join("assets")
        .join("questions")
        .join(&img_filename);
    fs::write(&img_filepath, b"RIFFfake_webp_bytes")?;

    QuestionRepository::insert_question_card_with_asset(
        &pool,
        &card,
        &asset_id,
        &card.relative_path,
        20,
        "fake_image_hash",
        200,
        150,
    )
    .await?;

    // 6. Close the connection pool to simulate application exit
    pool.close().await;

    // 7. Reopen database to simulate application restart
    let new_pool = database::initialize_database(&vault_path).await?;

    // 8. Retrieve questions list from reopened database
    let fetched = QuestionRepository::get_questions_by_document(&new_pool, &doc_id).await?;

    // 9. Assertions for persistence consistency
    assert_eq!(fetched.len(), 1, "应该只检索出1个错题卡片");
    let fetched_card = &fetched[0];
    assert_eq!(fetched_card.id, question_id, "卡片ID必须匹配");
    assert_eq!(fetched_card.page_number, 3, "页码必须匹配");
    assert_eq!(fetched_card.page_rotation, 90, "旋转角度必须匹配");
    assert_eq!(
        fetched_card.relative_path,
        format!("assets/questions/{}.webp", question_id),
        "相对路径匹配"
    );

    // Coordinate float precision check (error <= 1e-6)
    assert!(
        (fetched_card.crop_x - target_x).abs() <= EPSILON,
        "x坐标精度误差偏大"
    );
    assert!(
        (fetched_card.crop_y - target_y).abs() <= EPSILON,
        "y坐标精度误差偏大"
    );
    assert!(
        (fetched_card.crop_width - target_w).abs() <= EPSILON,
        "w坐标精度误差偏大"
    );
    assert!(
        (fetched_card.crop_height - target_h).abs() <= EPSILON,
        "h坐标精度误差偏大"
    );

    // Check image file exists in temp vault directory
    assert!(img_filepath.exists(), "错题图片文件应该存在于磁盘上");

    // Close pool and clean up files
    new_pool.close().await;

    // Use retry loop with sleep for Windows handle lock releases
    let mut retries = 5;
    while retries > 0 {
        if let Err(e) = fs::remove_dir_all(&temp_vault_dir) {
            retries -= 1;
            if retries == 0 {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        } else {
            break;
        }
    }

    Ok(())
}

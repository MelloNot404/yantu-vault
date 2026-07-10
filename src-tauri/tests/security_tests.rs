use std::fs;
use tauri_app_lib::security::VaultPathPolicy;
use uuid::Uuid;

#[test]
fn test_integration_path_security_policy() {
    let temp_uuid = Uuid::new_v4().to_string();
    let vault_dir = std::env::temp_dir().join(format!("yantu_integration_sec_{}", temp_uuid));
    fs::create_dir_all(&vault_dir).unwrap();

    // Create folders
    let library_pdf = vault_dir.join("library").join("pdf");
    let assets_questions = vault_dir.join("assets").join("questions");
    let data_dir = vault_dir.join("data");
    let backups_dir = vault_dir.join("backups");
    let staging_dir = vault_dir.join("staging").join("questions");

    fs::create_dir_all(&library_pdf).unwrap();
    fs::create_dir_all(&assets_questions).unwrap();
    fs::create_dir_all(&data_dir).unwrap();
    fs::create_dir_all(&backups_dir).unwrap();
    fs::create_dir_all(&staging_dir).unwrap();

    // Create mock files
    let pdf_file = library_pdf.join("doc1.pdf");
    let png_file = assets_questions.join("img.png");
    let webp_file = assets_questions.join("img.webp");
    let db_file = data_dir.join("app.db");
    let root_json = vault_dir.join("vault.json");
    let root_tmp = vault_dir.join("temp.tmp");
    let staging_file = staging_dir.join("temp_img.tmp");

    fs::write(&pdf_file, b"").unwrap();
    fs::write(&png_file, b"").unwrap();
    fs::write(&webp_file, b"").unwrap();
    fs::write(&db_file, b"").unwrap();
    fs::write(&root_json, b"").unwrap();
    fs::write(&root_tmp, b"").unwrap();
    fs::write(&staging_file, b"").unwrap();

    let vault_str = vault_dir
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .to_string();

    // Allowed paths
    assert!(VaultPathPolicy::is_allowed_static(
        &vault_str,
        &pdf_file.canonicalize().unwrap().to_string_lossy()
    ));
    assert!(VaultPathPolicy::is_allowed_static(
        &vault_str,
        &png_file.canonicalize().unwrap().to_string_lossy()
    ));
    assert!(VaultPathPolicy::is_allowed_static(
        &vault_str,
        &webp_file.canonicalize().unwrap().to_string_lossy()
    ));

    // Blocked paths
    assert!(!VaultPathPolicy::is_allowed_static(
        &vault_str,
        &db_file.canonicalize().unwrap().to_string_lossy()
    ));
    assert!(!VaultPathPolicy::is_allowed_static(
        &vault_str,
        &root_json.canonicalize().unwrap().to_string_lossy()
    ));
    assert!(!VaultPathPolicy::is_allowed_static(
        &vault_str,
        &root_tmp.canonicalize().unwrap().to_string_lossy()
    ));
    assert!(!VaultPathPolicy::is_allowed_static(
        &vault_str,
        &staging_file.canonicalize().unwrap().to_string_lossy()
    ));

    // Clean up
    let _ = fs::remove_dir_all(&vault_dir);
}

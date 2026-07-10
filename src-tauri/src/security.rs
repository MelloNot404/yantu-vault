use std::path::Path;

pub struct VaultPathPolicy {
    vault_path: String,
}

impl VaultPathPolicy {
    pub fn new(vault_path: String) -> Self {
        Self { vault_path }
    }

    /// Instance method: validates if the given path is allowed by the vault policy.
    /// Accepts a Path (typically a canonicalized PathBuf).
    pub fn is_allowed(&self, target: &Path) -> bool {
        Self::is_allowed_static(&self.vault_path, &target.to_string_lossy())
    }

    /// Validates if target_path is strictly permitted inside vault_path under security bounds.
    pub fn is_allowed_static(vault_path: &str, target_path: &str) -> bool {
        let vault = Path::new(vault_path);
        let target = Path::new(target_path);

        // 1. Resolve canonical path representation (resolves symlinks & path traversals)
        let vault_canonical = match vault.canonicalize() {
            Ok(p) => p,
            Err(_) => return false,
        };

        let target_canonical = if target.exists() {
            match target.canonicalize() {
                Ok(p) => p,
                Err(_) => return false,
            }
        } else {
            if let Some(parent) = target.parent() {
                match parent.canonicalize() {
                    Ok(p) => p.join(target.file_name().unwrap_or_default()),
                    Err(_) => return false,
                }
            } else {
                return false;
            }
        };

        // 2. Base directory checks: target must start with vault root
        if !target_canonical.starts_with(&vault_canonical) {
            return false;
        }

        // 3. Extract relative components
        let rel_path = match target_canonical.strip_prefix(&vault_canonical) {
            Ok(p) => p,
            Err(_) => return false,
        };

        let components: Vec<String> = rel_path
            .components()
            .map(|c| {
                c.as_os_str()
                    .to_string_lossy()
                    .to_string()
                    .replace('\\', "/")
            })
            .collect();

        if components.is_empty() {
            return false;
        }

        // Deny target files inside the root directory (e.g., vault.json, *.tmp)
        if components.len() == 1 {
            return false;
        }

        let first = &components[0];

        // Deny staging, backups, and database directory
        if first == "data" || first == "backups" || first == "staging" {
            return false;
        }

        // Allow library/pdf/*.pdf
        if first == "library" && components.len() == 3 && components[1] == "pdf" {
            if let Some(file_name) = components.get(2) {
                let lower = file_name.to_lowercase();
                if lower.ends_with(".pdf") {
                    return true;
                }
            }
        }

        // Allow assets/{questions,answers,solutions,handwriting,thumbnails}/*.{webp,png}
        if first == "assets" && components.len() == 3 {
            let sub = &components[1];
            if sub == "questions"
                || sub == "answers"
                || sub == "solutions"
                || sub == "handwriting"
                || sub == "thumbnails"
            {
                if let Some(file_name) = components.get(2) {
                    let lower = file_name.to_lowercase();
                    if lower.ends_with(".webp") || lower.ends_with(".png") {
                        return true;
                    }
                }
            }
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn test_vault_path_policy() {
        let temp_uuid = Uuid::new_v4().to_string();
        let vault_dir = std::env::temp_dir().join(format!("yantu_sec_policy_{}", temp_uuid));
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

        // 1. Assert allowed paths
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

        // 2. Assert blocked paths inside Vault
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

        // 3. Assert path traversal attempt blocking
        let _traversal_path = vault_dir.join("..").join("some_outside_file.txt");
        // write fake file to check canonicalize
        let outside_dir = std::env::temp_dir().join("yantu_outside_test");
        let _ = fs::create_dir_all(&outside_dir);
        let outside_file = outside_dir.join("test.txt");
        fs::write(&outside_file, b"").unwrap();

        assert!(!VaultPathPolicy::is_allowed_static(
            &vault_str,
            &outside_file.canonicalize().unwrap().to_string_lossy()
        ));

        // Clean up
        let _ = fs::remove_dir_all(&vault_dir);
        let _ = fs::remove_dir_all(&outside_dir);
    }
}

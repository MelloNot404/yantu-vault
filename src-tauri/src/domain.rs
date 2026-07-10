use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Document {
    pub id: String,
    pub category_id: Option<String>,
    pub title: String,
    pub original_filename: String,
    pub storage_mode: String,
    pub original_path: Option<String>,
    pub managed_relative_path: Option<String>,
    pub file_hash: String,
    pub file_size: i64,
    pub page_count: Option<i32>,
    pub last_page: i32,
    pub last_position: Option<String>,
    pub cover_relative_path: Option<String>,
    pub is_favorite: i32,
    pub created_at: String,
    pub updated_at: String,
    pub import_status: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct QuestionCard {
    pub id: String,
    pub document_id: String,
    pub page_number: i32,
    pub crop_x: f64,
    pub crop_y: f64,
    pub crop_width: f64,
    pub crop_height: f64,
    pub page_rotation: i32,
    pub coordinate_version: i32,
    pub title: String,
    pub difficulty: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    // Joined primary asset info
    pub relative_path: String,
    pub absolute_path: Option<String>,
}

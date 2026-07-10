use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug)]
pub enum AppError {
    DatabaseError(String),
    FileSystemError(String),
    PdfLoadError(String),
    InvalidInputError(String),
    DuplicateDocumentError(String),
    MissingDocumentError(String),
    BackupError(String),
    MigrationError(String),
    PermissionError(String),
    SecurityError(String),
    UnknownError(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::DatabaseError(msg) => write!(f, "数据库错误: {}", msg),
            AppError::FileSystemError(msg) => write!(f, "文件系统错误: {}", msg),
            AppError::PdfLoadError(msg) => write!(f, "PDF加载错误: {}", msg),
            AppError::InvalidInputError(msg) => write!(f, "输入无效: {}", msg),
            AppError::DuplicateDocumentError(msg) => write!(f, "资料已存在: {}", msg),
            AppError::MissingDocumentError(msg) => write!(f, "找不到资料: {}", msg),
            AppError::BackupError(msg) => write!(f, "备份恢复错误: {}", msg),
            AppError::MigrationError(msg) => write!(f, "数据库迁移错误: {}", msg),
            AppError::PermissionError(msg) => write!(f, "权限不足: {}", msg),
            AppError::SecurityError(msg) => write!(f, "安全策略拦截: {}", msg),
            AppError::UnknownError(msg) => write!(f, "未知错误: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}

// Custom serializer to return a structured JSON to the frontend
#[derive(Serialize)]
struct SerializedAppError {
    #[serde(rename = "errorCode")]
    error_code: &'static str,
    #[serde(rename = "userFriendlyMessage")]
    user_friendly_message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (code, msg) = match self {
            AppError::DatabaseError(m) => ("DatabaseError", m.clone()),
            AppError::FileSystemError(m) => ("FileSystemError", m.clone()),
            AppError::PdfLoadError(m) => ("PdfLoadError", m.clone()),
            AppError::InvalidInputError(m) => ("InvalidInputError", m.clone()),
            AppError::DuplicateDocumentError(m) => ("DuplicateDocumentError", m.clone()),
            AppError::MissingDocumentError(m) => ("MissingDocumentError", m.clone()),
            AppError::BackupError(m) => ("BackupError", m.clone()),
            AppError::MigrationError(m) => ("MigrationError", m.clone()),
            AppError::PermissionError(m) => ("PermissionError", m.clone()),
            AppError::SecurityError(m) => ("SecurityError", m.clone()),
            AppError::UnknownError(m) => ("UnknownError", m.clone()),
        };

        SerializedAppError {
            error_code: code,
            user_friendly_message: format!("{}: {}", self, msg),
        }
        .serialize(serializer)
    }
}

// Convert common errors to AppError
impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::DatabaseError(err.to_string())
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(err: sqlx::migrate::MigrateError) -> Self {
        AppError::MigrationError(err.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::FileSystemError(err.to_string())
    }
}

impl From<tauri::Error> for AppError {
    fn from(err: tauri::Error) -> Self {
        AppError::UnknownError(err.to_string())
    }
}

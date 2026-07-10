use crate::errors::AppError;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::Path;

/// Initialize SQLite database at `<vault_path>/data/app.db`
/// Enables WAL journal mode, sets busy_timeout, enforces foreign keys, and executes migrations.
pub async fn initialize_database(vault_path: &str) -> Result<SqlitePool, AppError> {
    let vault_root = Path::new(vault_path);
    let db_path = vault_root.join("data").join("app.db");

    let connection_options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_millis(5000));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(connection_options)
        .await
        .map_err(|e| AppError::DatabaseError(format!("无法连接数据库: {}", e)))?;

    // Enable Foreign Keys for this connection pool
    sqlx::query("PRAGMA foreign_keys = ON;")
        .execute(&pool)
        .await
        .map_err(|e| AppError::DatabaseError(format!("无法启用外键约束: {}", e)))?;

    // Run Migrations
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::MigrationError(format!("数据库迁移失败: {}", e)))?;

    Ok(pool)
}

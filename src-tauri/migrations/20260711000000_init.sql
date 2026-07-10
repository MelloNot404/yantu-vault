-- Enable SQLite Foreign Keys
PRAGMA foreign_keys = ON;

-- 1. App Settings Table
CREATE TABLE IF NOT EXISTS app_settings (
    setting_key TEXT PRIMARY KEY,
    setting_value TEXT NOT NULL
);

-- 2. Categories Table
CREATE TABLE IF NOT EXISTS categories (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    parent_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    category_type TEXT NOT NULL CHECK(category_type IN ('subject', 'resource_type', 'custom')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 3. Document Import Jobs Table (for temporary tracking during copies)
CREATE TABLE IF NOT EXISTS document_import_jobs (
    id TEXT PRIMARY KEY,
    original_path TEXT NOT NULL,
    temp_path TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('pending', 'copying', 'failed')),
    error_message TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 4. Documents Table
CREATE TABLE IF NOT EXISTS documents (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    original_filename TEXT NOT NULL,
    storage_mode TEXT NOT NULL CHECK(storage_mode IN ('managed', 'linked')),
    original_path TEXT,
    managed_relative_path TEXT,
    file_hash TEXT NOT NULL,
    file_size INTEGER NOT NULL CHECK(file_size >= 0),
    page_count INTEGER CHECK(page_count IS NULL OR page_count > 0),
    last_page INTEGER NOT NULL DEFAULT 1 CHECK(last_page > 0),
    last_position TEXT,
    cover_relative_path TEXT,
    is_favorite INTEGER NOT NULL DEFAULT 0 CHECK(is_favorite IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_opened_at TEXT,
    deleted_at TEXT,
    source_modified_at TEXT,
    import_status TEXT NOT NULL CHECK(import_status IN ('pending', 'copying', 'ready', 'failed', 'missing')),
    metadata_status TEXT NOT NULL DEFAULT 'clean',
    missing_since TEXT,
    last_verified_at TEXT,
    pdf_fingerprint TEXT
);

-- 5. Tags Table
CREATE TABLE IF NOT EXISTS tags (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL UNIQUE,
    tag_type TEXT NOT NULL DEFAULT 'custom',
    created_at TEXT NOT NULL
);

-- 6. Document Tags Relationship Table
CREATE TABLE IF NOT EXISTS document_tags (
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (document_id, tag_id)
);

-- 7. Bookmarks Table
CREATE TABLE IF NOT EXISTS bookmarks (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_number INTEGER NOT NULL CHECK(page_number > 0),
    position TEXT,
    title TEXT NOT NULL,
    note TEXT,
    created_at TEXT NOT NULL
);

-- 8. Page Notes Table
CREATE TABLE IF NOT EXISTS page_notes (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_number INTEGER NOT NULL CHECK(page_number > 0),
    content TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 9. Knowledge Points Table
CREATE TABLE IF NOT EXISTS knowledge_points (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    parent_id TEXT REFERENCES knowledge_points(id) ON DELETE SET NULL,
    subject_category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    description TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 10. Question Cards Table
CREATE TABLE IF NOT EXISTS question_cards (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_number INTEGER NOT NULL CHECK(page_number > 0),
    crop_x REAL NOT NULL CHECK(crop_x >= 0.0 AND crop_x <= 1.0),
    crop_y REAL NOT NULL CHECK(crop_y >= 0.0 AND crop_y <= 1.0),
    crop_width REAL NOT NULL CHECK(crop_width > 0.0 AND crop_width <= 1.0),
    crop_height REAL NOT NULL CHECK(crop_height > 0.0 AND crop_height <= 1.0),
    page_rotation INTEGER NOT NULL CHECK(page_rotation IN (0, 90, 180, 270)),
    coordinate_version INTEGER NOT NULL DEFAULT 1 CHECK(coordinate_version >= 1),
    title TEXT NOT NULL,
    question_type TEXT CHECK(question_type IN ('single_choice', 'multiple_choice', 'essay', 'fill_in', 'other')),
    error_type TEXT,
    difficulty TEXT NOT NULL CHECK(difficulty IN ('easy', 'normal', 'hard', 'very_hard')),
    status TEXT NOT NULL CHECK(status IN ('new', 'pending', 'learning', 'basically_mastered', 'mastered', 'suspended', 'archived')),
    answer_text TEXT,
    analysis_text TEXT,
    personal_note TEXT,
    mastery_level INTEGER NOT NULL DEFAULT 0 CHECK(mastery_level >= 0),
    current_interval_days INTEGER NOT NULL DEFAULT 0 CHECK(current_interval_days >= 0),
    next_review_date TEXT, -- Saved as YYYY-MM-DD in user's local timezone
    lapse_count INTEGER NOT NULL DEFAULT 0 CHECK(lapse_count >= 0),
    review_count INTEGER NOT NULL DEFAULT 0 CHECK(review_count >= 0),
    consecutive_success_count INTEGER NOT NULL DEFAULT 0 CHECK(consecutive_success_count >= 0),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT
);

-- 11. Question Assets Table
CREATE TABLE IF NOT EXISTS question_assets (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    question_id TEXT NOT NULL REFERENCES question_cards(id) ON DELETE CASCADE,
    asset_type TEXT NOT NULL CHECK(asset_type IN ('question', 'answer', 'solution', 'handwriting', 'supplement')),
    relative_path TEXT NOT NULL,
    width INTEGER NOT NULL CHECK(width > 0),
    height INTEGER NOT NULL CHECK(height > 0),
    file_size INTEGER NOT NULL CHECK(file_size >= 0),
    file_hash TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_primary INTEGER NOT NULL DEFAULT 0 CHECK(is_primary IN (0, 1)),
    caption TEXT,
    created_at TEXT NOT NULL,
    deleted_at TEXT
);

-- 12. Question Knowledge Points Link Table
CREATE TABLE IF NOT EXISTS question_knowledge_points (
    question_id TEXT NOT NULL REFERENCES question_cards(id) ON DELETE CASCADE,
    knowledge_point_id TEXT NOT NULL REFERENCES knowledge_points(id) ON DELETE CASCADE,
    PRIMARY KEY (question_id, knowledge_point_id)
);

-- 13. Review Records Table
CREATE TABLE IF NOT EXISTS review_records (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    question_id TEXT NOT NULL REFERENCES question_cards(id) ON DELETE CASCADE,
    rating TEXT NOT NULL CHECK(rating IN ('forgot', 'hard', 'good', 'easy')),
    previous_interval_days INTEGER NOT NULL CHECK(previous_interval_days >= 0),
    next_interval_days INTEGER NOT NULL CHECK(next_interval_days >= 0),
    duration_seconds INTEGER CHECK(duration_seconds IS NULL OR duration_seconds >= 0),
    reviewed_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    algorithm_version TEXT NOT NULL,
    previous_next_review_at TEXT,
    calculated_next_review_at TEXT NOT NULL,
    manual_override INTEGER NOT NULL DEFAULT 0 CHECK(manual_override IN (0, 1)),
    previous_mastery_level INTEGER NOT NULL CHECK(previous_mastery_level >= 0),
    next_mastery_level INTEGER NOT NULL CHECK(next_mastery_level >= 0)
);

-- 14. Study Tasks Table
CREATE TABLE IF NOT EXISTS study_tasks (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    task_type TEXT NOT NULL,
    document_id TEXT REFERENCES documents(id) ON DELETE SET NULL,
    knowledge_point_id TEXT REFERENCES knowledge_points(id) ON DELETE SET NULL,
    planned_date TEXT NOT NULL,
    estimated_minutes INTEGER NOT NULL CHECK(estimated_minutes >= 0),
    actual_minutes INTEGER NOT NULL DEFAULT 0 CHECK(actual_minutes >= 0),
    target_amount INTEGER,
    completed_amount INTEGER DEFAULT 0,
    status TEXT NOT NULL CHECK(status IN ('planned', 'in_progress', 'completed', 'cancelled')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 15. Study Sessions Table
CREATE TABLE IF NOT EXISTS study_sessions (
    db_id INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    document_id TEXT REFERENCES documents(id) ON DELETE SET NULL,
    task_id TEXT REFERENCES study_tasks(id) ON DELETE SET NULL,
    session_type TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK(duration_seconds >= 0),
    question_count INTEGER NOT NULL DEFAULT 0 CHECK(question_count >= 0),
    new_question_card_count INTEGER NOT NULL DEFAULT 0 CHECK(new_question_card_count >= 0),
    note TEXT
);

-- Indexes for performance
CREATE INDEX IF NOT EXISTS idx_documents_hash ON documents(file_hash);
CREATE INDEX IF NOT EXISTS idx_question_cards_document ON question_cards(document_id);
CREATE INDEX IF NOT EXISTS idx_question_assets_question ON question_assets(question_id);
CREATE INDEX IF NOT EXISTS idx_review_records_question ON review_records(question_id);

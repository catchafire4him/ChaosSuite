pub const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS collections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    color TEXT NOT NULL DEFAULT '#3B82F6',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS clips (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    clip_type TEXT NOT NULL,
    content_text TEXT,
    content_html TEXT,
    image_path TEXT,
    thumb_path TEXT,
    image_width INTEGER,
    image_height INTEGER,
    image_size_bytes INTEGER,
    file_paths_json TEXT,
    ocr_text TEXT,
    content_hash TEXT NOT NULL UNIQUE,
    source_app TEXT,
    source_app_path TEXT,
    is_pinned INTEGER NOT NULL DEFAULT 0,
    collection_id INTEGER REFERENCES collections(id) ON DELETE SET NULL,
    use_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_clips_updated_at ON clips(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_clips_type ON clips(clip_type);
CREATE INDEX IF NOT EXISTS idx_clips_pinned ON clips(is_pinned);
CREATE INDEX IF NOT EXISTS idx_clips_collection ON clips(collection_id);
CREATE INDEX IF NOT EXISTS idx_clips_source_app ON clips(source_app);

CREATE VIRTUAL TABLE IF NOT EXISTS clips_fts USING fts5(
    content_text,
    ocr_text,
    source_app,
    file_paths_json,
    content='clips',
    content_rowid='id'
);

CREATE TRIGGER IF NOT EXISTS clips_ai AFTER INSERT ON clips BEGIN
    INSERT INTO clips_fts(rowid, content_text, ocr_text, source_app, file_paths_json)
    VALUES (new.id, COALESCE(new.content_text, ''), COALESCE(new.ocr_text, ''), COALESCE(new.source_app, ''), COALESCE(new.file_paths_json, ''));
END;

CREATE TRIGGER IF NOT EXISTS clips_ad AFTER DELETE ON clips BEGIN
    INSERT INTO clips_fts(clips_fts, rowid, content_text, ocr_text, source_app, file_paths_json)
    VALUES ('delete', old.id, COALESCE(old.content_text, ''), COALESCE(old.ocr_text, ''), COALESCE(old.source_app, ''), COALESCE(old.file_paths_json, ''));
END;

CREATE TRIGGER IF NOT EXISTS clips_au AFTER UPDATE OF content_text, ocr_text, source_app, file_paths_json ON clips BEGIN
    INSERT INTO clips_fts(clips_fts, rowid, content_text, ocr_text, source_app, file_paths_json)
    VALUES ('delete', old.id, COALESCE(old.content_text, ''), COALESCE(old.ocr_text, ''), COALESCE(old.source_app, ''), COALESCE(old.file_paths_json, ''));
    INSERT INTO clips_fts(rowid, content_text, ocr_text, source_app, file_paths_json)
    VALUES (new.id, COALESCE(new.content_text, ''), COALESCE(new.ocr_text, ''), COALESCE(new.source_app, ''), COALESCE(new.file_paths_json, ''));
END;

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

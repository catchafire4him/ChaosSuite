pub mod schema;

use chrono::Utc;
use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: i64,
    pub clip_type: String,
    pub content_text: Option<String>,
    pub content_html: Option<String>,
    pub image_path: Option<String>,
    pub thumb_path: Option<String>,
    pub image_width: Option<i64>,
    pub image_height: Option<i64>,
    pub image_size_bytes: Option<i64>,
    pub file_paths_json: Option<String>,
    pub ocr_text: Option<String>,
    pub content_hash: String,
    pub source_app: Option<String>,
    pub source_app_path: Option<String>,
    pub is_pinned: bool,
    pub collection_id: Option<i64>,
    pub use_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewClip {
    pub clip_type: String,
    pub content_text: Option<String>,
    pub content_html: Option<String>,
    pub image_path: Option<String>,
    pub thumb_path: Option<String>,
    pub image_width: Option<i64>,
    pub image_height: Option<i64>,
    pub image_size_bytes: Option<i64>,
    pub file_paths_json: Option<String>,
    pub content_hash: String,
    pub source_app: Option<String>,
    pub source_app_path: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ClipQuery {
    pub search: Option<String>,
    pub clip_type: Option<String>,
    pub source_app: Option<String>,
    pub collection_id: Option<i64>,
    pub pinned_only: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub hotkey: String,
    pub paste_stack_hotkey: String,
    pub max_history: i64,
    pub ocr_enabled: bool,
    pub launch_at_startup: bool,
    pub theme: String,
    pub ignored_apps: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Backquote".to_string(),
            paste_stack_hotkey: "Ctrl+Shift+V".to_string(),
            max_history: 1000,
            ocr_enabled: true,
            launch_at_startup: false,
            theme: "dark".to_string(),
            ignored_apps: vec![
                "1Password.exe".to_string(),
                "Bitwarden.exe".to_string(),
                "KeePass.exe".to_string(),
                "KeePassXC.exe".to_string(),
                "LastPass.exe".to_string(),
            ],
        }
    }
}

pub struct Db {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub images_dir: PathBuf,
    pub thumbs_dir: PathBuf,
}

impl Db {
    pub fn init() -> Result<Self, String> {
        let data_dir = crate::core::paths::clip_dir();
        let images_dir = data_dir.join("images");
        let thumbs_dir = data_dir.join("thumbs");
        fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(&thumbs_dir).map_err(|e| e.to_string())?;

        let db_path = data_dir.join("winclip.db");
        let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
        conn.execute_batch(schema::SCHEMA_SQL)
            .map_err(|e| e.to_string())?;

        Ok(Self {
            conn: Mutex::new(conn),
            data_dir,
            images_dir,
            thumbs_dir,
        })
    }

    /// Safely imports a legacy Winclip SQLite database (including any `-wal` pages)
    /// into the live open connection via SQLite's online Backup API, then rewrites
    /// image/thumb paths to the new Chaos Suite directory.
    pub fn import_from_legacy(
        &self,
        src_db_path: &Path,
        old_prefix: &str,
        new_prefix: &str,
    ) -> Result<(), String> {
        let src = Connection::open(src_db_path).map_err(|e| format!("Failed opening legacy WinClip DB: {e}"))?;
        let mut dst = self.conn.lock().map_err(|e| e.to_string())?;
        {
            let backup = rusqlite::backup::Backup::new(&src, &mut *dst)
                .map_err(|e| format!("Failed starting WinClip DB backup: {e}"))?;
            backup
                .run_to_completion(100, std::time::Duration::from_millis(5), None)
                .map_err(|e| format!("Failed copying WinClip DB: {e}"))?;
        }
        let _ = dst.execute(
            "UPDATE clips SET image_path = REPLACE(image_path, ?1, ?2) WHERE image_path IS NOT NULL",
            params![old_prefix, new_prefix],
        );
        let _ = dst.execute(
            "UPDATE clips SET thumb_path = REPLACE(thumb_path, ?1, ?2) WHERE thumb_path IS NOT NULL",
            params![old_prefix, new_prefix],
        );
        Ok(())
    }

    #[cfg(test)]
    pub fn init_in_memory(temp_dir: PathBuf) -> Result<Self, String> {
        let images_dir = temp_dir.join("images");
        let thumbs_dir = temp_dir.join("thumbs");
        fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(&thumbs_dir).map_err(|e| e.to_string())?;
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        conn.execute_batch(schema::SCHEMA_SQL)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            conn: Mutex::new(conn),
            data_dir: temp_dir,
            images_dir,
            thumbs_dir,
        })
    }

    fn row_to_clip(row: &rusqlite::Row) -> rusqlite::Result<Clip> {
        Ok(Clip {
            id: row.get(0)?,
            clip_type: row.get(1)?,
            content_text: row.get(2)?,
            content_html: row.get(3)?,
            image_path: row.get(4)?,
            thumb_path: row.get(5)?,
            image_width: row.get(6)?,
            image_height: row.get(7)?,
            image_size_bytes: row.get(8)?,
            file_paths_json: row.get(9)?,
            ocr_text: row.get(10)?,
            content_hash: row.get(11)?,
            source_app: row.get(12)?,
            source_app_path: row.get(13)?,
            is_pinned: row.get::<_, i64>(14)? != 0,
            collection_id: row.get(15)?,
            use_count: row.get(16)?,
            created_at: row.get(17)?,
            updated_at: row.get(18)?,
        })
    }

    const CLIP_SELECT: &'static str = "
        SELECT c.id, c.clip_type, c.content_text, c.content_html,
               c.image_path, c.thumb_path, c.image_width, c.image_height, c.image_size_bytes,
               c.file_paths_json, c.ocr_text, c.content_hash,
               c.source_app, c.source_app_path, c.is_pinned, c.collection_id,
               c.use_count, c.created_at, c.updated_at
        FROM clips c
    ";

    pub fn upsert_clip(&self, new_clip: NewClip, max_history: i64) -> Result<(Clip, bool), String> {
        let now = Utc::now().timestamp_millis();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let existing_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM clips WHERE content_hash = ?1",
                params![&new_clip.content_hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let (clip_id, is_new) = if let Some(id) = existing_id {
            conn.execute(
                "UPDATE clips SET updated_at = ?1, source_app = COALESCE(?2, source_app), source_app_path = COALESCE(?3, source_app_path) WHERE id = ?4",
                params![now, &new_clip.source_app, &new_clip.source_app_path, id],
            )
            .map_err(|e| e.to_string())?;
            (id, false)
        } else {
            conn.execute(
                "INSERT INTO clips (
                    clip_type, content_text, content_html,
                    image_path, thumb_path, image_width, image_height, image_size_bytes,
                    file_paths_json, content_hash, source_app, source_app_path,
                    created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    &new_clip.clip_type,
                    &new_clip.content_text,
                    &new_clip.content_html,
                    &new_clip.image_path,
                    &new_clip.thumb_path,
                    new_clip.image_width,
                    new_clip.image_height,
                    new_clip.image_size_bytes,
                    &new_clip.file_paths_json,
                    &new_clip.content_hash,
                    &new_clip.source_app,
                    &new_clip.source_app_path,
                    now,
                    now
                ],
            )
            .map_err(|e| e.to_string())?;
            (conn.last_insert_rowid(), true)
        };

        if max_history > 0 {
            self.prune_excess_locked(&conn, max_history)?;
        }

        let clip = conn
            .query_row(
                &format!("{} WHERE c.id = ?1", Self::CLIP_SELECT),
                params![clip_id],
                Self::row_to_clip,
            )
            .map_err(|e| e.to_string())?;

        Ok((clip, is_new))
    }

    fn prune_excess_locked(&self, conn: &Connection, max_history: i64) -> Result<(), String> {
        let mut stmt = conn
            .prepare(
                "SELECT id, image_path, thumb_path FROM clips
                 WHERE is_pinned = 0 AND collection_id IS NULL
                 ORDER BY updated_at DESC, id DESC
                 LIMIT -1 OFFSET ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows: Vec<(i64, Option<String>, Option<String>)> = stmt
            .query_map(params![max_history], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();

        for (id, img, thumb) in rows {
            conn.execute("DELETE FROM clips WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            remove_file_if_exists(img.as_deref());
            remove_file_if_exists(thumb.as_deref());
        }
        Ok(())
    }

    pub fn get_clip(&self, id: i64) -> Result<Option<Clip>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            &format!("{} WHERE c.id = ?1", Self::CLIP_SELECT),
            params![id],
            Self::row_to_clip,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn query_clips(&self, q: ClipQuery) -> Result<Vec<Clip>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut sql = String::from(Self::CLIP_SELECT);
        let mut conditions: Vec<String> = Vec::new();
        let mut values: Vec<Value> = Vec::new();

        let search_trimmed = q.search.as_deref().map(str::trim).unwrap_or("");
        let fts_query = if !search_trimmed.is_empty() {
            build_fts_query(search_trimmed)
        } else {
            None
        };

        if let Some(ref fts) = fts_query {
            let pattern = format!("%{}%", search_trimmed);
            conditions.push(
                "(c.id IN (SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?) OR c.content_text LIKE ? OR c.ocr_text LIKE ? OR c.source_app LIKE ? OR c.file_paths_json LIKE ?)".to_string(),
            );
            values.push(Value::Text(fts.clone()));
            for _ in 0..4 {
                values.push(Value::Text(pattern.clone()));
            }
        } else if !search_trimmed.is_empty() {
            let pattern = format!("%{}%", search_trimmed);
            conditions.push(
                "(c.content_text LIKE ? OR c.ocr_text LIKE ? OR c.source_app LIKE ? OR c.file_paths_json LIKE ?)".to_string(),
            );
            for _ in 0..4 {
                values.push(Value::Text(pattern.clone()));
            }
        }

        if let Some(ref clip_type) = q.clip_type {
            if !clip_type.is_empty() && clip_type != "all" {
                conditions.push("c.clip_type = ?".to_string());
                values.push(Value::Text(clip_type.clone()));
            }
        }

        if let Some(ref source_app) = q.source_app {
            if !source_app.is_empty() && source_app != "all" {
                conditions.push("c.source_app = ?".to_string());
                values.push(Value::Text(source_app.clone()));
            }
        }

        if let Some(col_id) = q.collection_id {
            conditions.push("c.collection_id = ?".to_string());
            values.push(Value::Integer(col_id));
        }

        if q.pinned_only == Some(true) {
            conditions.push("c.is_pinned = 1".to_string());
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY c.is_pinned DESC, c.updated_at DESC LIMIT ? OFFSET ?");
        values.push(Value::Integer(q.limit.unwrap_or(100)));
        values.push(Value::Integer(q.offset.unwrap_or(0)));

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let clips = stmt
            .query_map(params_from_iter(values.iter()), Self::row_to_clip)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(clips)
    }

    pub fn update_ocr_text(&self, clip_id: i64, ocr_text: String) -> Result<Option<Clip>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE clips SET ocr_text = ?1 WHERE id = ?2",
            params![ocr_text, clip_id],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            &format!("{} WHERE c.id = ?1", Self::CLIP_SELECT),
            params![clip_id],
            Self::row_to_clip,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn increment_use_count(&self, clip_id: i64) -> Result<(), String> {
        let now = Utc::now().timestamp_millis();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE clips SET use_count = use_count + 1, updated_at = ?1 WHERE id = ?2",
            params![now, clip_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_pin(&self, clip_id: i64) -> Result<Option<Clip>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE clips SET is_pinned = CASE WHEN is_pinned = 1 THEN 0 ELSE 1 END WHERE id = ?1",
            params![clip_id],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            &format!("{} WHERE c.id = ?1", Self::CLIP_SELECT),
            params![clip_id],
            Self::row_to_clip,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn assign_collection(
        &self,
        clip_id: i64,
        collection_id: Option<i64>,
    ) -> Result<Option<Clip>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE clips SET collection_id = ?1 WHERE id = ?2",
            params![collection_id, clip_id],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            &format!("{} WHERE c.id = ?1", Self::CLIP_SELECT),
            params![clip_id],
            Self::row_to_clip,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn delete_clip(&self, clip_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let paths: Option<(Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT image_path, thumb_path FROM clips WHERE id = ?1",
                params![clip_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        conn.execute("DELETE FROM clips WHERE id = ?1", params![clip_id])
            .map_err(|e| e.to_string())?;

        if let Some((img, thumb)) = paths {
            remove_file_if_exists(img.as_deref());
            remove_file_if_exists(thumb.as_deref());
        }
        Ok(())
    }

    pub fn clear_unpinned_history(&self) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT image_path, thumb_path FROM clips WHERE is_pinned = 0 AND collection_id IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let paths: Vec<(Option<String>, Option<String>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();

        let deleted = conn
            .execute(
                "DELETE FROM clips WHERE is_pinned = 0 AND collection_id IS NULL",
                [],
            )
            .map_err(|e| e.to_string())?;

        for (img, thumb) in paths {
            remove_file_if_exists(img.as_deref());
            remove_file_if_exists(thumb.as_deref());
        }
        Ok(deleted)
    }

    pub fn list_source_apps(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT source_app FROM clips
                 WHERE source_app IS NOT NULL AND source_app != ''
                 ORDER BY source_app ASC",
            )
            .map_err(|e| e.to_string())?;
        let apps = stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<String>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(apps)
    }

    pub fn list_collections(&self) -> Result<Vec<Collection>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, color, sort_order, created_at FROM collections ORDER BY sort_order ASC, name ASC")
            .map_err(|e| e.to_string())?;
        let cols = stmt
            .query_map([], |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    sort_order: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(cols)
    }

    pub fn create_collection(&self, name: String, color: String) -> Result<Collection, String> {
        let now = Utc::now().timestamp_millis();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO collections (name, color, created_at) VALUES (?1, ?2, ?3)",
            params![name.trim(), color, now],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        Ok(Collection {
            id,
            name: name.trim().to_string(),
            color,
            sort_order: 0,
            created_at: now,
        })
    }

    pub fn rename_collection(
        &self,
        id: i64,
        name: String,
        color: String,
    ) -> Result<Collection, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE collections SET name = ?1, color = ?2 WHERE id = ?3",
            params![name.trim(), color, id],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, name, color, sort_order, created_at FROM collections WHERE id = ?1",
            params![id],
            |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    sort_order: r.get(3)?,
                    created_at: r.get(4)?,
                })
            },
        )
        .map_err(|e| e.to_string())
    }

    pub fn delete_collection(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM collections WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        match val {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn remove_file_if_exists(path: Option<&str>) {
    if let Some(p) = path {
        let path = Path::new(p);
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Sanitizes a user search string into a safe FTS5 prefix query.
/// Returns `None` if no alphanumeric tokens exist (triggering LIKE fallback for `#3B82F6`, `++`, etc.).
pub fn build_fts_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split_whitespace()
        .filter_map(|raw| {
            let cleaned: String = raw
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(format!("\"{}\"*", cleaned))
            }
        })
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn make_test_db() -> Db {
        let dir = env::temp_dir().join(format!("winclip_test_{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)));
        Db::init_in_memory(dir).unwrap()
    }

    fn text_clip(text: &str, hash: &str, app: &str) -> NewClip {
        NewClip {
            clip_type: "text".to_string(),
            content_text: Some(text.to_string()),
            content_html: None,
            image_path: None,
            thumb_path: None,
            image_width: None,
            image_height: None,
            image_size_bytes: None,
            file_paths_json: None,
            content_hash: hash.to_string(),
            source_app: Some(app.to_string()),
            source_app_path: None,
        }
    }

    #[test]
    fn test_upsert_dedup_and_fts_search() {
        let db = make_test_db();
        let (c1, is_new1) = db.upsert_clip(text_clip("Hello Rust World", "h1", "VS Code"), 100).unwrap();
        assert!(is_new1);
        let (c1_dup, is_new2) = db.upsert_clip(text_clip("Hello Rust World", "h1", "VS Code"), 100).unwrap();
        assert!(!is_new2);
        assert_eq!(c1.id, c1_dup.id);

        db.upsert_clip(text_clip("#3B82F6", "h2", "Figma"), 100).unwrap();

        let res = db.query_clips(ClipQuery {
            search: Some("Rus".to_string()),
            ..Default::default()
        }).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, c1.id);

        // Punctuation-heavy query should not error
        let res_hex = db.query_clips(ClipQuery {
            search: Some("#3B82F6".to_string()),
            ..Default::default()
        }).unwrap();
        assert_eq!(res_hex.len(), 1);

        // Mid-word substring search (e.g. "gmail" inside an email or "4829" inside an ID)
        db.upsert_clip(text_clip("contact: john@gmail.com", "h4", "Mail"), 100).unwrap();
        let res_sub = db.query_clips(ClipQuery {
            search: Some("gmail".to_string()),
            ..Default::default()
        }).unwrap();
        assert_eq!(res_sub.len(), 1);
    }

    #[test]
    fn test_ocr_text_is_searchable() {
        let db = make_test_db();
        let (img, _) = db.upsert_clip(
            NewClip {
                clip_type: "image".to_string(),
                content_text: None,
                content_html: None,
                image_path: Some("fake.png".to_string()),
                thumb_path: Some("fake_thumb.png".to_string()),
                image_width: Some(800),
                image_height: Some(600),
                image_size_bytes: Some(12345),
                file_paths_json: None,
                content_hash: "img1".to_string(),
                source_app: Some("Snipping Tool".to_string()),
                source_app_path: None,
            },
            100,
        ).unwrap();

        db.update_ocr_text(img.id, "Invoice #4829 Total Due".to_string()).unwrap();

        let res = db.query_clips(ClipQuery {
            search: Some("Invoice".to_string()),
            ..Default::default()
        }).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, img.id);
    }

    #[test]
    fn test_pruning_preserves_pinned_and_collections() {
        let db = make_test_db();
        let col = db.create_collection("Snippets".to_string(), "#10B981".to_string()).unwrap();

        let (c1, _) = db.upsert_clip(text_clip("Pinned one", "p1", "App"), 10).unwrap();
        db.toggle_pin(c1.id).unwrap();

        let (c2, _) = db.upsert_clip(text_clip("In collection", "p2", "App"), 10).unwrap();
        db.assign_collection(c2.id, Some(col.id)).unwrap();

        db.upsert_clip(text_clip("Unpinned 1", "u1", "App"), 1).unwrap();
        db.upsert_clip(text_clip("Unpinned 2", "u2", "App"), 1).unwrap();

        let all = db.query_clips(ClipQuery::default()).unwrap();
        assert_eq!(all.len(), 3); // pinned + collection + 1 newest unpinned
    }
}

use rusqlite::{Connection, OpenFlags, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::{BufWriter, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoRecord {
    pub video_id: String,
    pub url: String,
    pub author: String,
    pub description: String,
    pub kind: String,
    pub watched_count: i64,
    pub local_favorite: bool,
    pub tags: String,
    pub notes: String,
    pub last_seen: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingFavoriteRecord {
    pub id: i64,
    pub video_id: String,
    pub url: String,
    pub author: String,
    pub status_code: i32,
    pub filter_mode: String,
    pub created_at: i64,
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub id: i64,
    pub name: String,
    pub item_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchQueueItem {
    pub id: i64,
    pub video_id: String,
    pub url: String,
    pub author: String,
    pub description: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchlistCreator {
    pub author: String,
    pub last_seen_video_id: String,
    pub notes: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct LibrarySummary {
    pub total_videos: i64,
    pub local_favorites: i64,
    pub pending_favorites: i64,
    pub collections_count: i64,
    pub watch_queue_count: i64,
    pub watchlist_count: i64,
}

#[derive(Clone)]
pub struct LibraryDb {
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn extract_video_id_from_url(url: &str) -> String {
    for marker in ["/video/", "/photo/"] {
        if let Some((_, rest)) = url.split_once(marker) {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return digits;
            }
        }
    }
    let clean: String = url
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .rev()
        .take(18)
        .collect();
    if clean.is_empty() {
        format!("vid_{}", now_epoch())
    } else {
        clean
    }
}

fn extract_author_from_url(url: &str) -> String {
    if let Some((_, rest)) = url.split_once("/@") {
        let handle: String = rest
            .chars()
            .take_while(|c| !matches!(c, '/' | '?' | '#'))
            .collect();
        if !handle.is_empty() {
            return format!("@{handle}");
        }
    }
    String::new()
}

fn csv_escape(s: &str) -> String {
    let clean = s.replace(['\r', '\n'], " ");
    let trimmed_start = clean.trim_start();
    let formula_risk = trimmed_start
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t'));
    let neutralized = if formula_risk {
        format!("'{clean}")
    } else {
        clean
    };
    if formula_risk || neutralized.contains([',', '"']) {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

fn canonical_clean_path(p: &Path) -> PathBuf {
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let raw = abs.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        abs
    }
}

const EXPORT_VIDEOS: &str = "SELECT video_id, url, author, description, kind, watched_count,
    local_favorite, tags, notes, last_seen FROM videos ORDER BY last_seen DESC";

fn video_row(row: &Row<'_>) -> rusqlite::Result<VideoRecord> {
    Ok(VideoRecord {
        video_id: row.get(0)?,
        url: row.get(1)?,
        author: row.get(2)?,
        description: row.get(3)?,
        kind: row.get(4)?,
        watched_count: row.get(5)?,
        local_favorite: row.get::<_, i64>(6)? != 0,
        tags: row.get(7)?,
        notes: row.get(8)?,
        last_seen: row.get(9)?,
    })
}

fn queue_row(r: &Row<'_>) -> rusqlite::Result<WatchQueueItem> {
    Ok(WatchQueueItem {
        id: r.get(0)?,
        video_id: r.get(1)?,
        url: r.get(2)?,
        author: r.get(3)?,
        description: r.get(4)?,
        added_at: r.get(5)?,
    })
}

fn watchlist_row(r: &Row<'_>) -> rusqlite::Result<WatchlistCreator> {
    Ok(WatchlistCreator {
        author: r.get(0)?,
        last_seen_video_id: r.get(1)?,
        notes: r.get(2)?,
        updated_at: r.get(3)?,
    })
}

fn collection_row(r: &Row<'_>) -> rusqlite::Result<CollectionRecord> {
    Ok(CollectionRecord {
        id: r.get(0)?,
        name: r.get(1)?,
        item_count: r.get(2)?,
    })
}

const COLLECTIONS: &str = "SELECT c.id, c.name, COUNT(ci.video_id) FROM collections c
    LEFT JOIN collection_items ci ON ci.collection_id = c.id GROUP BY c.id ORDER BY c.name COLLATE NOCASE";

fn summary_on(conn: &Connection) -> rusqlite::Result<LibrarySummary> {
    conn.query_row(
        "SELECT (SELECT COUNT(*) FROM videos),
        (SELECT COUNT(*) FROM videos WHERE local_favorite = 1),
        (SELECT COUNT(*) FROM pending_favorites WHERE resolved = 0),
        (SELECT COUNT(*) FROM collections), (SELECT COUNT(*) FROM watch_queue),
        (SELECT COUNT(*) FROM watchlist)",
        [],
        |r| {
            Ok(LibrarySummary {
                total_videos: r.get(0)?,
                local_favorites: r.get(1)?,
                pending_favorites: r.get(2)?,
                collections_count: r.get(3)?,
                watch_queue_count: r.get(4)?,
                watchlist_count: r.get(5)?,
            })
        },
    )
}

type ExportError = Box<dyn std::error::Error>;

// A partial file lives beside its destination for a same-volume rename. Its name
// is reserved with create_new; we never remove a path we didn't create.
struct PartialExport {
    path: PathBuf,
    owned: bool,
}

impl Drop for PartialExport {
    fn drop(&mut self) {
        if self.owned {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn write_json_rows<T: Serialize>(
    out: &mut impl Write,
    conn: &Connection,
    sql: &str,
    map: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<(), ExportError> {
    out.write_all(b"[")?;
    let mut stmt = conn.prepare(sql)?;
    for (i, row) in stmt.query_map([], map)?.enumerate() {
        if i != 0 {
            out.write_all(b",")?;
        }
        serde_json::to_writer(&mut *out, &row?)?;
    }
    out.write_all(b"]")?;
    Ok(())
}

impl LibraryDb {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path).map_err(|e| format!("open sqlite: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS videos (
               video_id TEXT PRIMARY KEY,
               url TEXT NOT NULL,
               author TEXT NOT NULL DEFAULT '',
               description TEXT NOT NULL DEFAULT '',
               kind TEXT NOT NULL DEFAULT 'video',
               watched_count INTEGER NOT NULL DEFAULT 1,
               local_favorite INTEGER NOT NULL DEFAULT 0,
               tags TEXT NOT NULL DEFAULT '',
               notes TEXT NOT NULL DEFAULT '',
               first_seen INTEGER NOT NULL,
               last_seen INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_videos_last_seen ON videos(last_seen DESC);
             CREATE INDEX IF NOT EXISTS idx_videos_fav ON videos(local_favorite, last_seen DESC);
             CREATE TABLE IF NOT EXISTS pending_favorites (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               video_id TEXT NOT NULL DEFAULT '',
               url TEXT NOT NULL,
               author TEXT NOT NULL DEFAULT '',
               status_code INTEGER NOT NULL,
               filter_mode TEXT NOT NULL DEFAULT 'off',
               created_at INTEGER NOT NULL,
               resolved INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS collections (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               name TEXT NOT NULL UNIQUE,
               created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS collection_items (
               collection_id INTEGER NOT NULL,
               video_id TEXT NOT NULL,
               added_at INTEGER NOT NULL,
               PRIMARY KEY (collection_id, video_id),
               FOREIGN KEY (collection_id) REFERENCES collections(id) ON DELETE CASCADE
             );
             CREATE TABLE IF NOT EXISTS watch_queue (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               video_id TEXT NOT NULL,
               url TEXT NOT NULL UNIQUE,
               author TEXT NOT NULL DEFAULT '',
               description TEXT NOT NULL DEFAULT '',
               added_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS watchlist (
               author TEXT PRIMARY KEY,
               last_seen_video_id TEXT NOT NULL DEFAULT '',
               notes TEXT NOT NULL DEFAULT '',
               updated_at INTEGER NOT NULL
             );",
        )
        .map_err(|e| format!("init schema: {e}"))?;

        // Safe migration for v0.3 databases missing `notes` column
        let _ = conn.execute(
            "ALTER TABLE videos ADD COLUMN notes TEXT NOT NULL DEFAULT ''",
            [],
        );

        Ok(Self {
            db_path: db_path.to_path_buf(),
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn upsert_watched(
        &self,
        video_id: &str,
        url: &str,
        author: &str,
        description: &str,
        kind: &str,
    ) -> Result<(), String> {
        let vid = video_id.trim();
        if vid.is_empty() || !crate::win32_native::is_valid_https_tiktok_url(url) {
            return Ok(());
        }
        let ts = now_epoch();
        let desc_clean: String = description.chars().take(400).collect();
        let author_clean: String = author.chars().take(80).collect();
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO videos (video_id, url, author, description, kind, watched_count, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)
             ON CONFLICT(video_id) DO UPDATE SET
               url = excluded.url,
               author = CASE WHEN excluded.author != '' THEN excluded.author ELSE videos.author END,
               description = CASE WHEN excluded.description != '' THEN excluded.description ELSE videos.description END,
               watched_count = videos.watched_count + 1,
               last_seen = excluded.last_seen",
            params![vid, url, author_clean, desc_clean, kind, ts],
        )
        .map_err(|e| format!("upsert_watched: {e}"))?;
        Ok(())
    }

    pub fn toggle_local_favorite(
        &self,
        video_id: &str,
        url: &str,
        author: &str,
        description: &str,
    ) -> Result<bool, String> {
        let vid = video_id.trim();
        if vid.is_empty() {
            return Err("video_id vazio".into());
        }
        let ts = now_epoch();
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        let existing: Option<i64> = conn
            .query_row(
                "SELECT local_favorite FROM videos WHERE video_id = ?1",
                params![vid],
                |row| row.get(0),
            )
            .ok();

        let next_fav = match existing {
            Some(v) => v == 0,
            None => true,
        };

        if existing.is_some() {
            conn.execute(
                "UPDATE videos SET local_favorite = ?1, last_seen = ?2 WHERE video_id = ?3",
                params![if next_fav { 1 } else { 0 }, ts, vid],
            )
            .map_err(|e| format!("update fav: {e}"))?;
        } else {
            conn.execute(
                "INSERT INTO videos (video_id, url, author, description, kind, watched_count, local_favorite, first_seen, last_seen)
                 VALUES (?1, ?2, ?3, ?4, 'video', 1, 1, ?5, ?5)",
                params![vid, url, author, description, ts],
            )
            .map_err(|e| format!("insert fav: {e}"))?;
        }
        Ok(next_fav)
    }

    pub fn set_tags(&self, video_id: &str, tags: &str) -> Result<(), String> {
        let clean: String = tags.chars().take(200).collect();
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "UPDATE videos SET tags = ?1 WHERE video_id = ?2",
            params![clean, video_id],
        )
        .map_err(|e| format!("set_tags: {e}"))?;
        Ok(())
    }

    pub fn set_notes(&self, video_id: &str, notes: &str) -> Result<(), String> {
        let clean: String = notes.chars().take(1000).collect();
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "UPDATE videos SET notes = ?1 WHERE video_id = ?2",
            params![clean, video_id],
        )
        .map_err(|e| format!("set_notes: {e}"))?;
        Ok(())
    }

    pub fn search(&self, query: &str, only_favorites: bool, limit: usize) -> Vec<VideoRecord> {
        self.search_with_collection(query, only_favorites, None, limit)
    }

    pub fn search_with_collection(
        &self,
        query: &str,
        only_favorites: bool,
        collection_id: Option<i64>,
        limit: usize,
    ) -> Vec<VideoRecord> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let like = format!("%{}%", query.trim());
        let lim = limit.clamp(1, 250) as i64;

        if let Some(cid) = collection_id {
            let sql = "SELECT v.video_id, v.url, v.author, v.description, v.kind, v.watched_count, v.local_favorite, v.tags, v.notes, v.last_seen
                       FROM videos v
                       INNER JOIN collection_items ci ON ci.video_id = v.video_id
                       WHERE ci.collection_id = ?1
                         AND (v.author LIKE ?2 OR v.description LIKE ?2 OR v.tags LIKE ?2 OR v.notes LIKE ?2 OR v.url LIKE ?2)
                       ORDER BY ci.added_at DESC LIMIT ?3";
            let Ok(mut stmt) = conn.prepare(sql) else {
                return Vec::new();
            };
            let Ok(rows) = stmt.query_map(params![cid, like, lim], video_row) else {
                return Vec::new();
            };
            return rows.flatten().collect();
        }

        let sql = if only_favorites {
            "SELECT video_id, url, author, description, kind, watched_count, local_favorite, tags, notes, last_seen
             FROM videos
             WHERE local_favorite = 1 AND (author LIKE ?1 OR description LIKE ?1 OR tags LIKE ?1 OR notes LIKE ?1 OR url LIKE ?1)
             ORDER BY last_seen DESC LIMIT ?2"
        } else {
            "SELECT video_id, url, author, description, kind, watched_count, local_favorite, tags, notes, last_seen
             FROM videos
             WHERE author LIKE ?1 OR description LIKE ?1 OR tags LIKE ?1 OR notes LIKE ?1 OR url LIKE ?1
             ORDER BY last_seen DESC LIMIT ?2"
        };

        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![like, lim], video_row) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    // -----------------------------------------------------------------------
    // Collections (v0.4.0)
    // -----------------------------------------------------------------------
    pub fn create_collection(&self, name: &str) -> Result<i64, String> {
        let clean: String = name.trim().chars().take(60).collect();
        if clean.is_empty() {
            return Err("Nome da colecao vazio".into());
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO collections (name, created_at) VALUES (?1, ?2)",
            params![clean, now_epoch()],
        )
        .map_err(|e| format!("create_collection: {e}"))?;
        let id: i64 = conn
            .query_row(
                "SELECT id FROM collections WHERE name = ?1",
                params![clean],
                |r| r.get(0),
            )
            .map_err(|e| format!("select_collection: {e}"))?;
        Ok(id)
    }

    pub fn delete_collection(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute("DELETE FROM collections WHERE id = ?1", params![id])
            .map_err(|e| format!("delete_collection: {e}"))?;
        Ok(())
    }

    pub fn add_to_collection(&self, collection_id: i64, video_id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO collection_items (collection_id, video_id, added_at) VALUES (?1, ?2, ?3)",
            params![collection_id, video_id.trim(), now_epoch()],
        )
        .map_err(|e| format!("add_to_collection: {e}"))?;
        Ok(())
    }

    pub fn list_collections(&self) -> Vec<CollectionRecord> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = conn.prepare(COLLECTIONS) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], collection_row) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    // -----------------------------------------------------------------------
    // Watch Later Queue (v0.4.0)
    // -----------------------------------------------------------------------
    pub fn enqueue_watch(
        &self,
        video_id: &str,
        url: &str,
        author: &str,
        description: &str,
    ) -> Result<(), String> {
        if !crate::win32_native::is_valid_https_tiktok_url(url) {
            return Err("URL invalida para fila".into());
        }
        let vid = if video_id.trim().is_empty() {
            extract_video_id_from_url(url)
        } else {
            video_id.trim().to_string()
        };
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO watch_queue (video_id, url, author, description, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                vid,
                url.trim(),
                author.chars().take(80).collect::<String>(),
                description.chars().take(240).collect::<String>(),
                now_epoch()
            ],
        )
        .map_err(|e| format!("enqueue_watch: {e}"))?;
        Ok(())
    }

    pub fn list_watch_queue(&self, limit: usize) -> Vec<WatchQueueItem> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let lim = limit.clamp(1, 100) as i64;
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, video_id, url, author, description, added_at
             FROM watch_queue ORDER BY id ASC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![lim], queue_row) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn pop_watch_queue(&self) -> Option<WatchQueueItem> {
        let conn = self.conn.lock().ok()?;
        let item = conn
            .query_row(
                "SELECT id, video_id, url, author, description, added_at
                 FROM watch_queue ORDER BY id ASC LIMIT 1",
                [],
                |r| {
                    Ok(WatchQueueItem {
                        id: r.get(0)?,
                        video_id: r.get(1)?,
                        url: r.get(2)?,
                        author: r.get(3)?,
                        description: r.get(4)?,
                        added_at: r.get(5)?,
                    })
                },
            )
            .ok()?;
        let _ = conn.execute("DELETE FROM watch_queue WHERE id = ?1", params![item.id]);
        Some(item)
    }

    pub fn remove_watch_queue(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute("DELETE FROM watch_queue WHERE id = ?1", params![id])
            .map_err(|e| format!("remove_watch_queue: {e}"))?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Offline Creator Watchlist (v0.4.0)
    // -----------------------------------------------------------------------
    pub fn upsert_watchlist(&self, author: &str, notes: &str) -> Result<(), String> {
        let raw = author.trim().trim_start_matches('@');
        let clean_handle: String = raw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            .take(50)
            .collect();
        if clean_handle.is_empty() {
            return Err("Handle do criador invalido".into());
        }
        let handle = format!("@{clean_handle}");
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO watchlist (author, last_seen_video_id, notes, updated_at)
             VALUES (?1, '', ?2, ?3)
             ON CONFLICT(author) DO UPDATE SET
               notes = CASE WHEN excluded.notes != '' THEN excluded.notes ELSE watchlist.notes END,
               updated_at = excluded.updated_at",
            params![
                handle,
                notes.chars().take(200).collect::<String>(),
                now_epoch()
            ],
        )
        .map_err(|e| format!("upsert_watchlist: {e}"))?;
        Ok(())
    }

    pub fn mark_watchlist_seen(&self, author: &str, video_id: &str) -> Result<(), String> {
        let handle = if author.starts_with('@') {
            author.to_string()
        } else {
            format!("@{}", author.trim())
        };
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "UPDATE watchlist SET last_seen_video_id = ?1, updated_at = ?2 WHERE author = ?3",
            params![video_id.trim(), now_epoch(), handle],
        )
        .map_err(|e| format!("mark_watchlist_seen: {e}"))?;
        Ok(())
    }

    pub fn remove_watchlist(&self, author: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "DELETE FROM watchlist WHERE author = ?1",
            params![author.trim()],
        )
        .map_err(|e| format!("remove_watchlist: {e}"))?;
        Ok(())
    }

    pub fn list_watchlist(&self) -> Vec<WatchlistCreator> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = conn.prepare(
            "SELECT author, last_seen_video_id, notes, updated_at
             FROM watchlist ORDER BY updated_at DESC LIMIT 100",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], watchlist_row) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    // -----------------------------------------------------------------------
    // Export (JSON / CSV / Obsidian .base), Official TikTok JSON Import & zstd Backup
    // -----------------------------------------------------------------------
    pub fn export_library(&self, out_dir: &Path, format: &str) -> Result<PathBuf, String> {
        self.export_library_at(out_dir, format, now_epoch())
    }

    fn export_library_at(
        &self,
        out_dir: &Path,
        format: &str,
        stamp: i64,
    ) -> Result<PathBuf, String> {
        fs::create_dir_all(out_dir).map_err(|e| format!("mkdir exports: {e}"))?;
        let (stem, ext) = match format {
            "csv" => ("tiktok_library_", "csv"),
            "obsidian_base" => ("TikTok-Cofre-", "base"),
            _ => ("tiktok_library_", "json"),
        };
        use std::sync::atomic::{AtomicU64, Ordering};
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
        use windows::Win32::Storage::FileSystem::MoveFileW;
        use windows::core::{HRESULT, HSTRING};

        static PART_SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let (mut part, file) = loop {
            let n = PART_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let name = format!(".tokforge-export-{}-{n}.part", std::process::id());
            let path = out_dir.join(name);
            match fs::File::create_new(&path) {
                Ok(file) => break (PartialExport { path, owned: true }, file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("create export: {e}")),
            }
        };
        {
            let mut out = BufWriter::new(file);
            self.write_export(&mut out, format, stamp)
                .map_err(|e| format!("write export: {e}"))?;
            out.flush().map_err(|e| format!("flush export: {e}"))?;
        }
        let source = HSTRING::from(part.path.as_path());
        // MoveFileW (unlike fs::rename on Windows) never replaces another export.
        for sequence in 0..=u32::MAX {
            let suffix = if sequence == 0 {
                String::new()
            } else {
                format!("_{sequence}")
            };
            let path = out_dir.join(format!("{stem}{stamp}{suffix}.{ext}"));
            // SAFETY: both paths are owned, NUL-terminated UTF-16 for the duration of the call.
            match unsafe { MoveFileW(&source, &HSTRING::from(path.as_path())) } {
                Ok(()) => {
                    part.owned = false;
                    return Ok(path);
                }
                Err(e)
                    if e.code() == HRESULT::from_win32(ERROR_FILE_EXISTS.0)
                        || e.code() == HRESULT::from_win32(ERROR_ALREADY_EXISTS.0) =>
                {
                    continue;
                }
                Err(e) => return Err(format!("finish export: {e}")),
            }
        }
        Err("no available export filename".into())
    }

    fn write_export(
        &self,
        out: &mut impl Write,
        format: &str,
        stamp: i64,
    ) -> Result<(), ExportError> {
        if format == "obsidian_base" {
            out.write_all(b"filters:\n  and:\n    - source == \"tiktok\"\nviews:\n  - type: table\n    name: TikTok Cofre\n    order:\n      - file.name\n      - author\n      - url\n      - tags\n")?;
            return Ok(());
        }

        // One snapshot for counts and rows. A separate WAL reader leaves app writers free
        // while a large export streams to disk; the UI's pagination caps do not apply.
        let mut reader =
            Connection::open_with_flags(&self.db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let tx = reader.transaction()?;
        if format == "csv" {
            writeln!(
                out,
                "video_id,author,local_favorite,watched_count,tags,notes,description,url"
            )?;
            let mut stmt = tx.prepare(EXPORT_VIDEOS)?;
            for row in stmt.query_map([], video_row)? {
                let r = row?;
                writeln!(
                    out,
                    "{},{},{},{},{},{},{},{}",
                    csv_escape(&r.video_id),
                    csv_escape(&r.author),
                    i32::from(r.local_favorite),
                    r.watched_count,
                    csv_escape(&r.tags),
                    csv_escape(&r.notes),
                    csv_escape(&r.description),
                    csv_escape(&r.url)
                )?;
            }
        } else {
            write!(out, "{{\"exported_at\":{stamp},\"summary\":")?;
            serde_json::to_writer(&mut *out, &summary_on(&tx)?)?;
            out.write_all(b",\"collections\":")?;
            write_json_rows(out, &tx, COLLECTIONS, collection_row)?;
            out.write_all(b",\"collection_items\":")?;
            write_json_rows(
                out,
                &tx,
                "SELECT collection_id, video_id, added_at FROM collection_items ORDER BY collection_id, added_at DESC, video_id",
                |r| {
                    Ok(serde_json::json!({ "collection_id": r.get::<_,i64>(0)?,
                    "video_id": r.get::<_,String>(1)?, "added_at": r.get::<_,i64>(2)? }))
                },
            )?;
            out.write_all(b",\"watchlist\":")?;
            write_json_rows(
                out,
                &tx,
                "SELECT author,last_seen_video_id,notes,updated_at FROM watchlist ORDER BY updated_at DESC",
                watchlist_row,
            )?;
            out.write_all(b",\"watch_queue\":")?;
            write_json_rows(
                out,
                &tx,
                "SELECT id,video_id,url,author,description,added_at FROM watch_queue ORDER BY id",
                queue_row,
            )?;
            out.write_all(b",\"videos\":")?;
            write_json_rows(out, &tx, EXPORT_VIDEOS, video_row)?;
            out.write_all(b"}\n")?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Imports favorites/likes from TikTok's official `user_data_tiktok.json` GDPR/data export.
    pub fn import_tiktok_official_json(&self, json_path: &Path) -> Result<usize, String> {
        let meta = fs::symlink_metadata(json_path).map_err(|e| format!("stat json: {e}"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err("Arquivo JSON invalido (links simbolicos nao sao aceitos)".into());
        }
        if !json_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            return Err("Somente arquivos .json sao aceitos na importacao oficial".into());
        }
        if meta.len() > 100 * 1024 * 1024 {
            return Err("Arquivo JSON oficial excede o limite de 100 MB".into());
        }
        let raw = fs::read_to_string(json_path).map_err(|e| format!("read json: {e}"))?;
        let val: Value = serde_json::from_str(&raw).map_err(|e| format!("parse json: {e}"))?;
        let mut urls: Vec<(String, String)> = Vec::new();
        collect_tiktok_export_links(&val, &mut urls, 0);
        if urls.is_empty() {
            return Err("Nenhum link TikTok encontrado no JSON oficial".into());
        }

        let ts = now_epoch();
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        let tx = conn
            .transaction()
            .map_err(|e| format!("start import: {e}"))?;
        let mut imported = 0usize;
        {
            let mut insert = tx.prepare(
                "INSERT INTO videos (video_id, url, author, description, kind, watched_count, local_favorite, tags, notes, first_seen, last_seen)
                 VALUES (?1, ?2, ?3, '', 'video', 1, 1, 'importado', ?4, ?5, ?5)
                 ON CONFLICT(video_id) DO UPDATE SET local_favorite = 1 WHERE videos.local_favorite = 0"
            ).map_err(|e| format!("prepare import: {e}"))?;
            for (url, date_label) in urls {
                let vid = extract_video_id_from_url(&url);
                let author = extract_author_from_url(&url);
                let note = if date_label.is_empty() {
                    "Importado de user_data_tiktok.json".to_string()
                } else {
                    format!("Importado ({date_label})")
                };
                imported += insert
                    .execute(params![vid, url, author, note, ts])
                    .map_err(|e| format!("import favorite: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("commit import: {e}"))?;
        Ok(imported)
    }

    /// Creates a zstd-compressed backup of `library.db` via NanaZipC (fallback: direct SQLite copy).
    pub fn backup_zstd(&self, backup_dir: &Path) -> Result<PathBuf, String> {
        fs::create_dir_all(backup_dir).map_err(|e| format!("mkdir backup: {e}"))?;
        // Flush WAL into main db file before archiving
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        let stamp = now_epoch();
        let safe_backup_dir = canonical_clean_path(backup_dir);
        let safe_db_path = canonical_clean_path(&self.db_path);
        let archive = safe_backup_dir.join(format!("tiktok_library_backup_{stamp}.7z"));
        let nanazip = Command::new("NanaZipC.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "a",
                "-t7z",
                "-m0=zstd",
                "-mx=3",
                "--",
                &archive.display().to_string(),
                &safe_db_path.display().to_string(),
            ])
            .output();
        if let Ok(out) = nanazip
            && out.status.success()
            && archive.is_file()
        {
            return Ok(archive);
        }
        let fallback = safe_backup_dir.join(format!("tiktok_library_backup_{stamp}.db"));
        fs::copy(&safe_db_path, &fallback).map_err(|e| format!("backup copy: {e}"))?;
        Ok(fallback)
    }

    pub fn record_pending_favorite(
        &self,
        video_id: &str,
        url: &str,
        author: &str,
        status_code: i32,
        filter_mode: &str,
    ) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO pending_favorites (video_id, url, author, status_code, filter_mode, created_at, resolved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![video_id, url, author, status_code, filter_mode, now_epoch()],
        )
        .map_err(|e| format!("record_pending_favorite: {e}"))?;
        Ok(())
    }

    pub fn list_pending_favorites(&self, limit: usize) -> Vec<PendingFavoriteRecord> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let lim = limit.clamp(1, 100) as i64;
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, video_id, url, author, status_code, filter_mode, created_at, resolved
             FROM pending_favorites WHERE resolved = 0 ORDER BY created_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![lim], |row| {
            Ok(PendingFavoriteRecord {
                id: row.get(0)?,
                video_id: row.get(1)?,
                url: row.get(2)?,
                author: row.get(3)?,
                status_code: row.get(4)?,
                filter_mode: row.get(5)?,
                created_at: row.get(6)?,
                resolved: row.get::<_, i64>(7)? != 0,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn resolve_pending_favorite(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        conn.execute(
            "UPDATE pending_favorites SET resolved = 1 WHERE id = ?1",
            params![id],
        )
        .map_err(|e| format!("resolve_pending: {e}"))?;
        Ok(())
    }

    pub fn summary(&self) -> LibrarySummary {
        self.conn
            .lock()
            .ok()
            .and_then(|conn| summary_on(&conn).ok())
            .unwrap_or_default()
    }
}

fn collect_tiktok_export_links(val: &Value, out: &mut Vec<(String, String)>, depth: usize) {
    if depth > 32 || out.len() >= 100_000 {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(link) = map
                .get("Link")
                .or_else(|| map.get("link"))
                .or_else(|| map.get("Url"))
                .or_else(|| map.get("url"))
                .and_then(|v| v.as_str())
                && crate::win32_native::is_valid_https_tiktok_url(link)
            {
                let date = map
                    .get("Date")
                    .or_else(|| map.get("date"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(40)
                    .collect();
                out.push((link.to_string(), date));
            }
            for child in map.values() {
                collect_tiktok_export_links(child, out, depth + 1);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_tiktok_export_links(item, out, depth + 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, LibraryDb) {
        let root = std::env::temp_dir().join(format!(
            "tokforge_{name}_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = LibraryDb::open(&root.join("library.db")).unwrap();
        (root, db)
    }

    #[test]
    fn export_uses_full_snapshot_independent_of_ui_limits() {
        let (tmp, db) = fixture("export");
        {
            let conn = db.conn.lock().unwrap();
            conn.execute_batch(
                "WITH RECURSIVE ids(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM ids WHERE i<301)
                 INSERT INTO videos(video_id,url,notes,first_seen,last_seen)
                 SELECT CAST(i AS TEXT),'https://www.tiktok.com/@sample/video/'||i,'',i,i FROM ids;
                 INSERT INTO watch_queue(video_id,url,added_at)
                 SELECT video_id,url,1 FROM videos LIMIT 103;
                 INSERT INTO watchlist(author,updated_at) SELECT '@creator'||video_id,0 FROM videos LIMIT 104;",
            ).unwrap();
        }
        db.set_notes("301", "ação, \"cena\"\nnova").unwrap();
        for name in ["coleção 1", "coleção 2"] {
            db.add_to_collection(db.create_collection(name).unwrap(), "301")
                .unwrap();
        }
        assert_eq!(db.search("", false, usize::MAX).len(), 250);
        assert_eq!(db.list_watch_queue(usize::MAX).len(), 100);
        assert_eq!(db.list_watchlist().len(), 100);
        let json = db.export_library_at(&tmp, "json", 123).unwrap();
        let raw = fs::read_to_string(&json).unwrap();
        let doc: Value = serde_json::from_str(&raw).unwrap();
        for (key, total, count) in [
            ("videos", 301, "total_videos"),
            ("watch_queue", 103, "watch_queue_count"),
            ("watchlist", 104, "watchlist_count"),
            ("collections", 2, "collections_count"),
        ] {
            assert_eq!(doc[key].as_array().unwrap().len(), total);
            assert_eq!(doc["summary"][count].as_u64(), Some(total as u64));
        }
        assert_eq!(doc["videos"][0]["notes"], "ação, \"cena\"\nnova");
        let links = doc["collection_items"].as_array().unwrap();
        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|row| row["video_id"] == "301"));
        assert_ne!(links[0]["collection_id"], links[1]["collection_id"]);
        let csv = fs::read_to_string(db.export_library(&tmp, "csv").unwrap()).unwrap();
        assert_eq!(csv.lines().count(), 302);
        assert!(csv.contains("\"ação, \"\"cena\"\" nova\""));
        db.set_notes("301", "mudou").unwrap();
        let second = db.export_library_at(&tmp, "json", 123).unwrap();
        assert_ne!(json, second);
        assert_eq!(fs::read_to_string(json).unwrap(), raw);
        drop(db);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn failed_export_does_not_publish_partial_file_or_clobber_another_export() {
        let (tmp, db) = fixture("export_io");
        let dest = tmp.join("exports");
        let one = db.clone();
        let out1 = dest.clone();
        let a = std::thread::spawn(move || one.export_library_at(&out1, "json", 99));
        let b = db.export_library_at(&dest, "json", 99).unwrap();
        let a = a.join().unwrap().unwrap();
        assert_ne!(a, b);
        let existing = fs::read(&a).unwrap();
        db.conn.lock().unwrap().execute(
            "INSERT INTO videos (video_id,url,watched_count,first_seen,last_seen) VALUES ('bad','url','not an integer',0,0)",
            [],
        ).unwrap();
        assert!(db.export_library_at(&dest, "json", 99).is_err());
        assert_eq!(fs::read(a).unwrap(), existing);
        assert_eq!(fs::read(b).unwrap(), existing);
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 2);
        drop(db);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn failed_import_rolls_back_and_reimport_only_counts_changes() {
        let (tmp, db) = fixture("import");
        let json = tmp.join("favorites.json");
        fs::write(&json,r#"[{"Link":"https://www.tiktok.com/@demo/video/11"},{"Link":"https://www.tiktok.com/@demo/video/22"},{"Link":"https://www.tiktok.com/@demo/video/11"}]"#).unwrap();
        db.upsert_watched(
            "11",
            "https://www.tiktok.com/@demo/video/11",
            "@demo",
            "local",
            "video",
        )
        .unwrap();
        db.set_notes("11", "minha nota").unwrap();
        db.conn.lock().unwrap().execute_batch("CREATE TRIGGER block_item BEFORE INSERT ON videos WHEN NEW.video_id='22' BEGIN SELECT RAISE(ABORT,'test import failure'); END;").unwrap();
        assert!(
            db.import_tiktok_official_json(&json)
                .unwrap_err()
                .contains("test import failure")
        );
        assert_eq!(db.summary().total_videos, 1);
        assert_eq!(db.summary().local_favorites, 0);
        db.conn
            .lock()
            .unwrap()
            .execute_batch("DROP TRIGGER block_item")
            .unwrap();
        assert_eq!(db.import_tiktok_official_json(&json).unwrap(), 2);
        assert_eq!(db.import_tiktok_official_json(&json).unwrap(), 0);
        assert_eq!(db.summary().local_favorites, 2);
        assert_eq!(db.search("minha nota", true, 5)[0].notes, "minha nota");
        drop(db);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn sqlite_library_v2_supports_collections_queue_watchlist_export_and_import() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!("ttrl_lib_v2_{stamp}"));
        let db_path = tmp.join("library.db");
        let db = LibraryDb::open(&db_path).expect("open db");

        db.upsert_watched(
            "7400001",
            "https://www.tiktok.com/@creator_demo/video/7400001",
            "@creator_demo",
            "Edit motion test",
            "video",
        )
        .unwrap();
        assert!(
            db.toggle_local_favorite(
                "7400001",
                "https://www.tiktok.com/@creator_demo/video/7400001",
                "@creator_demo",
                "Edit motion test",
            )
            .unwrap()
        );
        db.set_tags("7400001", "edicao, motion").unwrap();
        db.set_notes("7400001", "Corte no beat 0:12").unwrap();

        let cid = db.create_collection("Edits").unwrap();
        db.add_to_collection(cid, "7400001").unwrap();
        let cols = db.list_collections();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].item_count, 1);

        let col_vids = db.search_with_collection("", false, Some(cid), 20);
        assert_eq!(col_vids.len(), 1);
        assert_eq!(col_vids[0].notes, "Corte no beat 0:12");

        // Watch Queue
        db.enqueue_watch(
            "7400009",
            "https://www.tiktok.com/@user/video/7400009",
            "@user",
            "Assistir depois",
        )
        .unwrap();
        assert_eq!(db.list_watch_queue(10).len(), 1);
        let popped = db.pop_watch_queue().expect("popped");
        assert_eq!(popped.video_id, "7400009");
        assert!(db.list_watch_queue(10).is_empty());

        // Watchlist
        db.upsert_watchlist("@editorpro", "VFX semanal").unwrap();
        db.mark_watchlist_seen("@editorpro", "7400099").unwrap();
        let wl = db.list_watchlist();
        assert_eq!(wl.len(), 1);
        assert_eq!(wl[0].last_seen_video_id, "7400099");

        // Import official TikTok JSON
        let official_json = tmp.join("user_data_tiktok.json");
        fs::write(
            &official_json,
            r#"{"Activity":{"Favorite Videos":{"FavoriteVideoList":[{"Date":"2026-10-01","Link":"https://www.tiktok.com/@alpha/video/7500123456"}]}}}"#,
        )
        .unwrap();
        let n = db.import_tiktok_official_json(&official_json).unwrap();
        assert_eq!(n, 1);
        assert_eq!(db.search("alpha", true, 10).len(), 1);

        // Exports
        let json_out = db.export_library(&tmp, "json").unwrap();
        let csv_out = db.export_library(&tmp, "csv").unwrap();
        let base_out = db.export_library(&tmp, "obsidian_base").unwrap();
        assert!(json_out.is_file() && csv_out.is_file() && base_out.is_file());

        // CSV formula injection defense
        assert_eq!(csv_escape("=cmd|' /C calc'!A0"), "\"'=cmd|' /C calc'!A0\"");
        assert_eq!(csv_escape("+SUM(1,2)"), "\"'+SUM(1,2)\"");
        assert_eq!(csv_escape("-1+1"), "\"'-1+1\"");
        assert_eq!(csv_escape("@creator_demo"), "\"'@creator_demo\"");
        assert_eq!(csv_escape("normal text"), "normal text");

        // Official JSON import rejects spoofed hosts & non-JSON files
        let bad_ext = tmp.join("evil.txt");
        fs::write(&bad_ext, "{}").unwrap();
        assert!(db.import_tiktok_official_json(&bad_ext).is_err());

        let spoof_json = tmp.join("spoof.json");
        fs::write(
            &spoof_json,
            r#"{"Activity":[{"Link":"https://evil.com/tiktok.com/video/123"}]}"#,
        )
        .unwrap();
        assert!(db.import_tiktok_official_json(&spoof_json).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }
}

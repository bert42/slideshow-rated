use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImageInfo {
    pub id: i64,
    pub path: String,
    pub vote: i32,
    pub times_shown: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Stats {
    pub total: i32,
    pub voted: i32,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Opens or creates the database at the specified path
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Database {
            conn: Mutex::new(conn),
        };
        db.init()?;
        Ok(db)
    }

    /// Initialize the database schema
    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "CREATE TABLE IF NOT EXISTS images (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                vote INTEGER DEFAULT 0,
                times_shown INTEGER DEFAULT 0,
                last_shown DATETIME,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_images_path ON images(path)",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;
        Ok(())
    }

    /// Get a setting value
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    /// Set a setting value
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    /// Insert or update an image path
    pub fn upsert_image(&self, path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO images (path) VALUES (?1)",
            params![path],
        )?;
        Ok(())
    }

    /// Get image info by path
    pub fn get_image(&self, path: &str) -> Result<Option<ImageInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, path, vote, times_shown FROM images WHERE path = ?1"
        )?;
        let mut rows = stmt.query(params![path])?;

        if let Some(row) = rows.next()? {
            Ok(Some(ImageInfo {
                id: row.get(0)?,
                path: row.get(1)?,
                vote: row.get(2)?,
                times_shown: row.get(3)?,
            }))
        } else {
            Ok(None)
        }
    }

    /// Get all images with their weights for random selection
    pub fn get_all_images(&self) -> Result<Vec<ImageInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, path, vote, times_shown FROM images ORDER BY path"
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ImageInfo {
                id: row.get(0)?,
                path: row.get(1)?,
                vote: row.get(2)?,
                times_shown: row.get(3)?,
            })
        })?;

        let mut images = Vec::new();
        for row in rows {
            images.push(row?);
        }
        Ok(images)
    }

    /// Vote for an image
    pub fn vote_image(&self, path: &str, vote: i32) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE images SET vote = ?1 WHERE path = ?2",
            params![vote, path],
        )?;
        Ok(())
    }

    /// Mark an image as shown
    pub fn mark_shown(&self, path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE images SET times_shown = times_shown + 1, last_shown = CURRENT_TIMESTAMP WHERE path = ?1",
            params![path],
        )?;
        Ok(())
    }

    /// Get statistics
    pub fn get_stats(&self) -> Result<Stats> {
        let conn = self.conn.lock().unwrap();
        let total: i32 = conn.query_row(
            "SELECT COUNT(*) FROM images",
            [],
            |row| row.get(0),
        )?;
        let voted: i32 = conn.query_row(
            "SELECT COUNT(*) FROM images WHERE vote > 0",
            [],
            |row| row.get(0),
        )?;
        Ok(Stats { total, voted })
    }

    /// Delete an image from the database
    pub fn delete_image(&self, path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM images WHERE path = ?1", params![path])?;
        Ok(())
    }

    /// Remove images that no longer exist on disk
    pub fn cleanup_missing(&self, existing_paths: &[String]) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let all_paths: Vec<String> = {
            let mut stmt = conn.prepare("SELECT path FROM images")?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };

        let mut removed = 0;
        for path in all_paths {
            if !existing_paths.contains(&path) {
                conn.execute("DELETE FROM images WHERE path = ?1", params![path])?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

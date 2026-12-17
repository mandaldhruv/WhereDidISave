use crate::model::{History, IndexedFile, Settings};
use rusqlite::{params, Connection, OptionalExtension};
use std::{path::Path, time::Duration};

pub type Result<T> = std::result::Result<T, String>;
pub fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    db.busy_timeout(Duration::from_secs(15))
        .map_err(|e| e.to_string())?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY CHECK(id=1), json TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, name TEXT NOT NULL, size INTEGER NOT NULL, source TEXT NOT NULL, category TEXT NOT NULL, source_url TEXT, modified INTEGER NOT NULL);
        CREATE VIRTUAL TABLE IF NOT EXISTS file_search USING fts5(path, name, source, category, source_url);
        CREATE TRIGGER IF NOT EXISTS files_ai AFTER INSERT ON files BEGIN INSERT INTO file_search(rowid,path,name,source,category,source_url) VALUES(new.rowid,new.path,new.name,new.source,new.category,new.source_url); END;
        CREATE TRIGGER IF NOT EXISTS files_ad AFTER DELETE ON files BEGIN DELETE FROM file_search WHERE rowid=old.rowid; END;
        CREATE TRIGGER IF NOT EXISTS files_au AFTER UPDATE ON files BEGIN DELETE FROM file_search WHERE rowid=old.rowid; INSERT INTO file_search(rowid,path,name,source,category,source_url) VALUES(new.rowid,new.path,new.name,new.source,new.category,new.source_url); END;
        CREATE TABLE IF NOT EXISTS plans(id TEXT PRIMARY KEY, root TEXT NOT NULL, options TEXT NOT NULL, summary TEXT, created TEXT DEFAULT CURRENT_TIMESTAMP);
        CREATE TABLE IF NOT EXISTS planned(id INTEGER PRIMARY KEY, plan_id TEXT NOT NULL REFERENCES plans(id) ON DELETE CASCADE, source TEXT NOT NULL, destination TEXT NOT NULL, category TEXT NOT NULL, size INTEGER NOT NULL, modified INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS planned_plan ON planned(plan_id,category,id);
        CREATE TABLE IF NOT EXISTS runs(id TEXT PRIMARY KEY, folder TEXT NOT NULL, status TEXT NOT NULL, created TEXT DEFAULT CURRENT_TIMESTAMP);
        CREATE TABLE IF NOT EXISTS moves(id INTEGER PRIMARY KEY, run_id TEXT NOT NULL REFERENCES runs(id), src TEXT NOT NULL, dst TEXT NOT NULL, size INTEGER NOT NULL, fingerprint TEXT NOT NULL, status TEXT NOT NULL, undo_path TEXT, error TEXT);
        CREATE INDEX IF NOT EXISTS moves_run ON moves(run_id,id);
        CREATE TABLE IF NOT EXISTS organized(path TEXT PRIMARY KEY);").map_err(|e| e.to_string())?;
    Ok(db)
}

pub fn settings(db: &Connection) -> Result<Settings> {
    let json: Option<String> = db
        .query_row("SELECT json FROM settings WHERE id=1", [], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    json.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(Settings::default()))
}
pub fn save_settings(db: &Connection, settings: &Settings) -> Result<()> {
    db.execute(
        "INSERT INTO settings VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
        [serde_json::to_string(settings).map_err(|e| e.to_string())?],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn index(db: &Connection, path: &Path, size: u64, modified: i64) -> Result<(String, String)> {
    let string = path.to_string_lossy();
    let existing: Option<(String, String)> = db
        .query_row(
            "SELECT source,category FROM files WHERE path=?1",
            [string.as_ref()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some((source, category)) = existing {
        db.execute(
            "UPDATE files SET size=?1,modified=?2 WHERE path=?3",
            params![size, modified, string.as_ref()],
        )
        .map_err(|e| e.to_string())?;
        return Ok((source, category));
    }
    let (source, url) = crate::classify::source(path);
    let category = crate::classify::category(path);
    db.execute(
        "INSERT INTO files VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            string.as_ref(),
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
            size,
            source,
            category,
            url,
            modified
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok((source, category))
}

pub fn relocate(db: &Connection, from: &str, to: &str) -> Result<()> {
    db.execute(
        "DELETE FROM files WHERE path=?1 AND path<>?2",
        params![to, from],
    )
    .map_err(|e| e.to_string())?;
    db.execute(
        "UPDATE files SET path=?1,name=?2 WHERE path=?3",
        params![
            to,
            Path::new(to)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
            from
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn history(db: &Connection) -> Result<Vec<History>> {
    let mut statement = db.prepare("SELECT r.id,r.folder,r.created,r.status,COUNT(CASE WHEN m.status IN ('moved','undone','undo_pending') THEN 1 END),COUNT(CASE WHEN m.status='undone' THEN 1 END),COALESCE(SUM(CASE WHEN m.status IN ('moved','undone','undo_pending') THEN m.size ELSE 0 END),0) FROM runs r LEFT JOIN moves m ON r.id=m.run_id GROUP BY r.id ORDER BY r.rowid DESC").map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            Ok(History {
                id: r.get(0)?,
                folder: r.get(1)?,
                created: r.get(2)?,
                status: r.get(3)?,
                moved: r.get(4)?,
                reverted: r.get(5)?,
                bytes: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

pub fn search(db: &Connection, query: &str) -> Result<Vec<IndexedFile>> {
    let terms = query
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{}\"*", s.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ");
    let sql = if terms.is_empty() {
        "SELECT path,name,size,source,category,source_url FROM files WHERE ?1='' ORDER BY modified DESC LIMIT 200"
    } else {
        "SELECT f.path,f.name,f.size,f.source,f.category,f.source_url FROM file_search JOIN files f ON f.rowid=file_search.rowid WHERE file_search MATCH ?1 ORDER BY rank LIMIT 200"
    };
    let mut statement = db.prepare(sql).map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([terms], |r| {
            Ok(IndexedFile {
                path: r.get(0)?,
                name: r.get(1)?,
                size: r.get(2)?,
                source: r.get(3)?,
                category: r.get(4)?,
                source_url: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

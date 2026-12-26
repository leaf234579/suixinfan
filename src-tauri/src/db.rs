use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranslationRecord {
    pub id: String,
    pub source_text: String,
    pub translated_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub engine: String,
    pub screenshot_path: Option<String>,
    pub ocr_confidence: f64,
    pub timestamp: i64,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub error_message: Option<String>,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("打开数据库失败: {e}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS translations (
                id TEXT PRIMARY KEY,
                source_text TEXT NOT NULL DEFAULT '',
                translated_text TEXT NOT NULL DEFAULT '',
                source_lang TEXT NOT NULL DEFAULT '',
                target_lang TEXT NOT NULL DEFAULT '',
                engine TEXT NOT NULL DEFAULT 'google',
                screenshot_path TEXT,
                ocr_confidence REAL NOT NULL DEFAULT 0,
                timestamp INTEGER NOT NULL,
                window_x INTEGER,
                window_y INTEGER,
                error_message TEXT
            );",
        )
        .map_err(|e| format!("初始化数据库失败: {e}"))?;
        let has_error_column: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('translations') WHERE name = 'error_message')",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("检查历史数据库失败: {e}"))?;
        if !has_error_column {
            conn.execute("ALTER TABLE translations ADD COLUMN error_message TEXT", [])
                .map_err(|e| format!("更新历史数据库失败: {e}"))?;
        }
        Ok(Self { conn })
    }

    pub fn insert(&self, r: &TranslationRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO translations
                 (id, source_text, translated_text, source_lang, target_lang, engine,
                  screenshot_path, ocr_confidence, timestamp, window_x, window_y, error_message)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                rusqlite::params![
                    r.id,
                    r.source_text,
                    r.translated_text,
                    r.source_lang,
                    r.target_lang,
                    r.engine,
                    r.screenshot_path,
                    r.ocr_confidence,
                    r.timestamp,
                    r.window_x,
                    r.window_y,
                    r.error_message,
                ],
            )
            .map_err(|e| format!("写入记录失败: {e}"))?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Option<TranslationRecord>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, source_text, translated_text, source_lang, target_lang, engine,
                      screenshot_path, ocr_confidence, timestamp, window_x, window_y, error_message
                      FROM translations WHERE id = ?1")
            .map_err(|e| format!("查询失败: {e}"))?;
        let mut rows = stmt
            .query_map([id], row_to_record)
            .map_err(|e| format!("查询失败: {e}"))?;
        match rows.next() {
            Some(Ok(r)) => Ok(Some(r)),
            Some(Err(e)) => Err(format!("读取记录失败: {e}")),
            None => Ok(None),
        }
    }

    pub fn list(&self, limit: i64, offset: i64, query: &str) -> Result<Vec<TranslationRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source_text, translated_text, source_lang, target_lang, engine,
                 screenshot_path, ocr_confidence, timestamp, window_x, window_y, error_message
                 FROM translations
                 WHERE (?1 = '' OR instr(lower(source_text), lower(?1)) > 0
                    OR instr(lower(translated_text), lower(?1)) > 0)
                 ORDER BY timestamp DESC LIMIT ?2 OFFSET ?3",
            )
            .map_err(|e| format!("查询失败: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![query, limit, offset], row_to_record)
            .map_err(|e| format!("查询失败: {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("读取记录失败: {e}"))
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM translations WHERE id = ?1", [id])
            .map_err(|e| format!("删除失败: {e}"))?;
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM translations", [])
            .map_err(|e| format!("清空失败: {e}"))?;
        Ok(())
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<TranslationRecord> {
    Ok(TranslationRecord {
        id: row.get(0)?,
        source_text: row.get(1)?,
        translated_text: row.get(2)?,
        source_lang: row.get(3)?,
        target_lang: row.get(4)?,
        engine: row.get(5)?,
        screenshot_path: row.get(6)?,
        ocr_confidence: row.get(7)?,
        timestamp: row.get(8)?,
        window_x: row.get(9)?,
        window_y: row.get(10)?,
        error_message: row.get(11)?,
    })
}

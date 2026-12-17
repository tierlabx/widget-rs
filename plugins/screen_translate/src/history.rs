use crate::types::HistoryItem;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn history_db_path() -> PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("history.db")
}

fn open_db() -> anyhow::Result<Connection> {
    let path = history_db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS lookup_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            word TEXT NOT NULL,
            phonetic TEXT,
            dict_summary TEXT,
            ai_summary TEXT,
            context_line TEXT,
            source_app TEXT,
            starred INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_history_created ON lookup_history(created_at DESC);
        CREATE INDEX IF NOT EXISTS idx_history_starred ON lookup_history(starred, created_at DESC);",
    )?;
    Ok(conn)
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 写入或更新一条查词记录
pub fn record_lookup(
    word: &str,
    phonetic: Option<&str>,
    dict_summary: &str,
    ai_summary: &str,
    context_line: &str,
    source_app: &str,
) -> anyhow::Result<i64> {
    let conn = open_db()?;
    let now = now_epoch_secs();
    conn.execute(
        "INSERT INTO lookup_history (word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
        params![
            word,
            phonetic,
            dict_summary,
            ai_summary,
            context_line,
            source_app,
            now
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 更新最新匹配单词的 AI 语境摘要
pub fn update_ai_summary(word: &str, ai_summary: &str) -> anyhow::Result<()> {
    let conn = open_db()?;
    conn.execute(
        "UPDATE lookup_history SET ai_summary = ?1
         WHERE id = (SELECT id FROM lookup_history WHERE word = ?2 ORDER BY created_at DESC LIMIT 1)",
        params![ai_summary, word],
    )?;
    Ok(())
}

/// 切换某条记录的生词星标状态
pub fn toggle_starred(id: i64) -> anyhow::Result<bool> {
    let conn = open_db()?;
    conn.execute(
        "UPDATE lookup_history SET starred = CASE WHEN starred = 0 THEN 1 ELSE 0 END WHERE id = ?1",
        params![id],
    )?;
    let starred: i64 = conn.query_row(
        "SELECT starred FROM lookup_history WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    Ok(starred != 0)
}

/// 按单词切换最新记录的星标状态（供浮层快捷收藏）
pub fn toggle_starred_by_word(word: &str) -> anyhow::Result<bool> {
    let conn = open_db()?;
    let id: i64 = conn.query_row(
        "SELECT id FROM lookup_history WHERE word = ?1 ORDER BY created_at DESC LIMIT 1",
        params![word],
        |row| row.get(0),
    )?;
    drop(conn);
    toggle_starred(id)
}

/// 读取最近查词历史或生词本
pub fn load_recent_history(limit: usize, starred_only: bool) -> anyhow::Result<Vec<HistoryItem>> {
    let conn = open_db()?;
    let sql = if starred_only {
        "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at
         FROM lookup_history WHERE starred = 1 ORDER BY created_at DESC LIMIT ?1"
    } else {
        "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at
         FROM lookup_history ORDER BY created_at DESC LIMIT ?1"
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![limit as i64], |row| {
        Ok(HistoryItem {
            id: row.get(0)?,
            word: row.get(1)?,
            phonetic: row.get(2)?,
            dict_summary: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            ai_summary: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            context_line: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            source_app: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            starred: row.get::<_, i64>(7)? != 0,
            created_at: row.get(8)?,
        })
    })?;

    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

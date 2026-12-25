use crate::capture::CapturedRegion;
use crate::types::HistoryItem;
use image::{ImageBuffer, Rgb};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use widget_core::Rect;

pub fn history_db_path() -> PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("history.db")
}

pub fn crops_dir() -> PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("crops")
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
            created_at INTEGER NOT NULL,
            screenshot_path TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_history_created ON lookup_history(created_at DESC);
        CREATE INDEX IF NOT EXISTS idx_history_starred ON lookup_history(starred, created_at DESC);",
    )?;
    ensure_screenshot_column(&conn)?;
    Ok(conn)
}

fn ensure_screenshot_column(conn: &Connection) -> anyhow::Result<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(lookup_history)")?;
    let has_col = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|name| name == "screenshot_path");
    if !has_col {
        conn.execute(
            "ALTER TABLE lookup_history ADD COLUMN screenshot_path TEXT",
            [],
        )?;
    }
    Ok(())
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 将命中词周边上下文裁切并保存为 PNG 截图（用于历史复习与 Anki 卡片附图）
pub fn save_context_crop(region: &CapturedRegion, hit_rect: Rect) -> Option<String> {
    let dir = crops_dir();
    std::fs::create_dir_all(&dir).ok()?;

    let pad_x = (140.0 * region.scale.max(1.0)).round() as i32;
    let pad_y = (42.0 * region.scale.max(1.0)).round() as i32;
    let local_l = (hit_rect.left - region.screen_rect.left - pad_x).clamp(0, region.width - 1);
    let local_t = (hit_rect.top - region.screen_rect.top - pad_y).clamp(0, region.height - 1);
    let local_r =
        (hit_rect.right - region.screen_rect.left + pad_x).clamp(local_l + 1, region.width);
    let local_b =
        (hit_rect.bottom - region.screen_rect.top + pad_y).clamp(local_t + 1, region.height);

    let cw = (local_r - local_l).max(1) as u32;
    let ch = (local_b - local_t).max(1) as u32;
    let stride = region.width.max(1) as usize;
    let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(cw, ch);

    for dy in 0..ch {
        let sy = local_t as usize + dy as usize;
        for dx in 0..cw {
            let sx = local_l as usize + dx as usize;
            let idx = (sy * stride + sx) * 4;
            if idx + 2 < region.bgra.len() {
                img.put_pixel(
                    dx,
                    dy,
                    Rgb([region.bgra[idx + 2], region.bgra[idx + 1], region.bgra[idx]]),
                );
            }
        }
    }

    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("crop_{millis}.png"));
    img.save_with_format(&path, image::ImageFormat::Png).ok()?;
    Some(path.to_string_lossy().to_string())
}

/// 写入一条查词记录（含可选上下文截图路径）
pub fn record_lookup(
    word: &str,
    phonetic: Option<&str>,
    dict_summary: &str,
    ai_summary: &str,
    context_line: &str,
    source_app: &str,
    screenshot_path: Option<&str>,
) -> anyhow::Result<i64> {
    let conn = open_db()?;
    let now = now_epoch_secs();
    conn.execute(
        "INSERT INTO lookup_history (word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at, screenshot_path)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8)",
        params![
            word,
            phonetic,
            dict_summary,
            ai_summary,
            context_line,
            source_app,
            now,
            screenshot_path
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

fn map_history_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryItem> {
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
        screenshot_path: row.get(9).ok().flatten(),
    })
}

/// 按关键词与星标过滤加载历史记录
pub fn load_filtered_history(
    limit: usize,
    starred_only: bool,
    keyword: &str,
) -> anyhow::Result<Vec<HistoryItem>> {
    let conn = open_db()?;
    let kw = keyword.trim();
    let mut out = Vec::new();

    if kw.is_empty() {
        let sql = if starred_only {
            "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at, screenshot_path
             FROM lookup_history WHERE starred = 1 ORDER BY created_at DESC LIMIT ?1"
        } else {
            "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at, screenshot_path
             FROM lookup_history ORDER BY created_at DESC LIMIT ?1"
        };
        let mut stmt = conn.prepare(sql)?;
        for item in stmt.query_map(params![limit as i64], map_history_row)? {
            out.push(item?);
        }
    } else {
        let like = format!("%{kw}%");
        let sql = if starred_only {
            "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at, screenshot_path
             FROM lookup_history WHERE starred = 1 AND (word LIKE ?1 OR dict_summary LIKE ?1 OR ai_summary LIKE ?1 OR source_app LIKE ?1)
             ORDER BY created_at DESC LIMIT ?2"
        } else {
            "SELECT id, word, phonetic, dict_summary, ai_summary, context_line, source_app, starred, created_at, screenshot_path
             FROM lookup_history WHERE (word LIKE ?1 OR dict_summary LIKE ?1 OR ai_summary LIKE ?1 OR source_app LIKE ?1)
             ORDER BY created_at DESC LIMIT ?2"
        };
        let mut stmt = conn.prepare(sql)?;
        for item in stmt.query_map(params![like, limit as i64], map_history_row)? {
            out.push(item?);
        }
    }
    Ok(out)
}

/// 读取全部历史或全部生词本（用于导出）
pub fn load_all_history(starred_only: bool) -> anyhow::Result<Vec<HistoryItem>> {
    load_filtered_history(5000, starred_only, "")
}

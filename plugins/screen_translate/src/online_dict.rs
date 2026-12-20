use crate::ocr::is_cjk_char;
use crate::types::DictEntry;
use rusqlite::{params, Connection};
use serde_json::Value;
use widget_core::http::{http_get_text, HttpTimeouts};

fn cache_db_path() -> std::path::PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("online_cache.db")
}

fn open_cache_db() -> anyhow::Result<Connection> {
    let path = cache_db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS online_cache (
            query TEXT PRIMARY KEY,
            phonetic TEXT,
            translation TEXT NOT NULL,
            definition TEXT
        );",
    )?;
    Ok(conn)
}

/// 优先从本地持久化缓存读取在线快译结果（< 2ms）
pub fn lookup_cached(word: &str) -> Option<DictEntry> {
    let key = word.trim().to_ascii_lowercase();
    let conn = open_cache_db().ok()?;
    let mut stmt = conn
        .prepare("SELECT phonetic, translation, definition FROM online_cache WHERE query = ?1")
        .ok()?;
    stmt.query_row(params![key], |row| {
        Ok(DictEntry {
            word: word.trim().to_string(),
            phonetic: row.get(0)?,
            translation: row.get(1)?,
            definition: row.get(2)?,
        })
    })
    .ok()
}

fn save_cache(word: &str, entry: &DictEntry) {
    let key = word.trim().to_ascii_lowercase();
    if let Ok(conn) = open_cache_db() {
        let _ = conn.execute(
            "INSERT OR REPLACE INTO online_cache (query, phonetic, translation, definition) VALUES (?1, ?2, ?3, ?4)",
            params![key, entry.phonetic, entry.translation, entry.definition],
        );
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 开箱即用的免费在线双语快译（自动识别中→英 / 外→中），并写入本地 SQLite 缓存
pub fn lookup_online(word: &str) -> anyhow::Result<DictEntry> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        anyhow::bail!("查询词为空");
    }
    if let Some(hit) = lookup_cached(trimmed) {
        return Ok(hit);
    }

    let cjk_count = trimmed.chars().filter(|&c| is_cjk_char(c)).count();
    let total_chars = trimmed.chars().count().max(1);
    let is_cjk_query = cjk_count * 2 >= total_chars;
    let target_lang = if is_cjk_query { "en" } else { "zh-CN" };

    // 1. 优先请求 Google GTX（已通过 WinHTTP AUTOMATIC_PROXY 自动继承系统代理）
    let gtx_url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={target_lang}&dt=t&dt=bd&dt=rm&q={}",
        url_encode(trimmed)
    );
    let gtx_err = match http_get_text(
        &gtx_url,
        &[("User-Agent", "Mozilla/5.0")],
        HttpTimeouts::from_secs(3, 6),
    )
    .and_then(|raw| parse_google_gtx_response(trimmed, &raw))
    {
        Ok(entry) => {
            save_cache(trimmed, &entry);
            return Ok(entry);
        }
        Err(e) => e.to_string(),
    };

    // 2. 自动回退到国内/全球均可直连的 MyMemory 免费翻译接口，避免断连 12029
    let langpair = if is_cjk_query { "zh-CN|en" } else { "en|zh-CN" };
    let mm_url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair={}",
        url_encode(trimmed),
        url_encode(langpair)
    );
    match http_get_text(
        &mm_url,
        &[("User-Agent", "Mozilla/5.0")],
        HttpTimeouts::from_secs(4, 7),
    )
    .and_then(|raw| parse_mymemory_response(trimmed, &raw))
    {
        Ok(entry) => {
            save_cache(trimmed, &entry);
            Ok(entry)
        }
        Err(mm_err) => {
            anyhow::bail!("在线查词失败（主源: {gtx_err}；备用源: {mm_err}）");
        }
    }
}

fn parse_mymemory_response(word: &str, raw: &str) -> anyhow::Result<DictEntry> {
    let val: Value = serde_json::from_str(raw)?;
    let text = val
        .pointer("/responseData/translatedText")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("备用翻译源未返回译文"))?;
    Ok(DictEntry {
        word: word.to_string(),
        phonetic: None,
        translation: text.to_string(),
        definition: None,
    })
}

fn parse_google_gtx_response(word: &str, raw: &str) -> anyhow::Result<DictEntry> {
    let val: Value = serde_json::from_str(raw)?;
    let mut primary = String::new();
    let mut phonetic: Option<String> = None;

    if let Some(sentences) = val.get(0).and_then(|v| v.as_array()) {
        for seg in sentences {
            if let Some(t) = seg.get(0).and_then(|v| v.as_str()) {
                primary.push_str(t);
            }
            if phonetic.is_none() {
                if let Some(p) = seg.get(3).and_then(|v| v.as_str()) {
                    let pt = p.trim();
                    if !pt.is_empty() && pt != word {
                        phonetic = Some(pt.to_string());
                    }
                }
            }
        }
    }

    // 补充词性释义行（如 n. ... / adj. ...）
    let mut extra_lines = Vec::new();
    if let Some(dict_arr) = val.get(1).and_then(|v| v.as_array()) {
        for item in dict_arr.iter().take(3) {
            let pos = item.get(0).and_then(|v| v.as_str()).unwrap_or("");
            if let Some(terms) = item.get(1).and_then(|v| v.as_array()) {
                let joined: Vec<&str> = terms.iter().filter_map(|t| t.as_str()).take(4).collect();
                if !joined.is_empty() {
                    if pos.is_empty() {
                        extra_lines.push(joined.join("；"));
                    } else {
                        extra_lines.push(format!("{pos}. {}", joined.join("；")));
                    }
                }
            }
        }
    }

    let primary_trimmed = primary.trim();
    let translation = if extra_lines.is_empty() {
        if primary_trimmed.is_empty() {
            anyhow::bail!("在线翻译未返回有效释义");
        }
        primary_trimmed.to_string()
    } else if primary_trimmed.is_empty() {
        extra_lines.join("\n")
    } else {
        format!("{primary_trimmed}\n{}", extra_lines.join("\n"))
    };

    Ok(DictEntry {
        word: word.to_string(),
        phonetic,
        translation,
        definition: None,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_google_gtx_response;

    #[test]
    fn test_parse_gtx_response_with_dict_terms() {
        let sample = r#"[[["短暂的","ephemeral",null,null,10],[null,null,null,"ɪˈfemərəl"]],[["adjective",["短暂的","瞬息的","朝生暮死的"]]]]"#;
        let entry = parse_google_gtx_response("ephemeral", sample).unwrap();
        assert_eq!(entry.phonetic.as_deref(), Some("ɪˈfemərəl"));
        assert!(entry.translation.contains("短暂的"));
        assert!(entry.translation.contains("adjective."));
    }
}

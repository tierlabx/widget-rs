use crate::types::DictEntry;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// 常见英语不规则词形映射表
const IRREGULAR_LEMMAS: &[(&str, &str)] = &[
    ("went", "go"),
    ("gone", "go"),
    ("better", "good"),
    ("best", "good"),
    ("worse", "bad"),
    ("worst", "bad"),
    ("children", "child"),
    ("mice", "mouse"),
    ("feet", "foot"),
    ("teeth", "tooth"),
    ("men", "man"),
    ("women", "woman"),
    ("bought", "buy"),
    ("brought", "bring"),
    ("caught", "catch"),
    ("taught", "teach"),
    ("thought", "think"),
    ("fought", "fight"),
    ("sought", "seek"),
    ("took", "take"),
    ("taken", "take"),
    ("wrote", "write"),
    ("written", "write"),
    ("spoke", "speak"),
    ("spoken", "speak"),
    ("broke", "break"),
    ("broken", "break"),
    ("chose", "choose"),
    ("chosen", "choose"),
    ("drove", "drive"),
    ("driven", "drive"),
    ("fell", "fall"),
    ("fallen", "fall"),
    ("flew", "fly"),
    ("flown", "fly"),
    ("grew", "grow"),
    ("grown", "grow"),
    ("knew", "know"),
    ("known", "know"),
    ("ran", "run"),
    ("saw", "see"),
    ("seen", "see"),
    ("sent", "send"),
    ("built", "build"),
    ("held", "hold"),
    ("kept", "keep"),
    ("left", "leave"),
    ("lost", "lose"),
    ("made", "make"),
    ("paid", "pay"),
    ("said", "say"),
    ("sold", "sell"),
    ("told", "tell"),
    ("understood", "understand"),
    ("won", "win"),
];

/// 解析本地离线词库路径（优先使用用户配置路径，否则回退数据目录下 `dict.db`）
pub fn resolve_dict_path(configured: &str) -> PathBuf {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        return PathBuf::from(trimmed);
    }
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("dict.db")
}

/// 生成英语词形回退候选词（不规则词形 + 规则变化去 `s/es/ed/ing/er/est`）
pub fn stem_candidates(word: &str) -> Vec<String> {
    let lower = word.trim().to_ascii_lowercase();
    let mut out = vec![lower.clone()];
    let mut push_unique = |s: String| {
        if s.len() >= 2 && !out.contains(&s) {
            out.push(s);
        }
    };

    for &(inflected, base) in IRREGULAR_LEMMAS {
        if lower == inflected {
            push_unique(base.to_string());
        }
    }

    if let Some(stem) = lower.strip_suffix("ies") {
        push_unique(format!("{stem}y"));
    }
    if let Some(stem) = lower.strip_suffix("ves") {
        push_unique(format!("{stem}f"));
        push_unique(format!("{stem}fe"));
    }
    if let Some(stem) = lower.strip_suffix("es") {
        push_unique(stem.to_string());
    }
    if let Some(stem) = lower.strip_suffix('s') {
        push_unique(stem.to_string());
    }
    if let Some(stem) = lower.strip_suffix("ied") {
        push_unique(format!("{stem}y"));
    }
    if let Some(stem) = lower.strip_suffix("ed") {
        push_unique(stem.to_string());
        push_unique(format!("{stem}e"));
        if stem.len() >= 2 && stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2] {
            push_unique(stem[..stem.len() - 1].to_string());
        }
    }
    if let Some(stem) = lower.strip_suffix("ing") {
        push_unique(stem.to_string());
        push_unique(format!("{stem}e"));
        if stem.len() >= 2 && stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2] {
            push_unique(stem[..stem.len() - 1].to_string());
        }
    }
    if let Some(stem) = lower.strip_suffix("ier") {
        push_unique(format!("{stem}y"));
    }
    if let Some(stem) = lower.strip_suffix("iest") {
        push_unique(format!("{stem}y"));
    }
    out
}

/// 只读查询本地 ECDICT 兼容 SQLite 词库（`stardict` 表）
pub fn lookup_local_dict(path: &Path, word: &str) -> anyhow::Result<Option<DictEntry>> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let mut stmt = conn.prepare(
        "SELECT word, phonetic, translation, definition FROM stardict WHERE word = ?1 COLLATE NOCASE LIMIT 1",
    )?;

    for candidate in stem_candidates(trimmed) {
        let mut rows = stmt.query([candidate.as_str()])?;
        if let Some(row) = rows.next()? {
            let found_word: String = row.get(0)?;
            let phonetic: Option<String> = row.get(1).ok();
            let translation: Option<String> = row.get(2).ok();
            let definition: Option<String> = row.get(3).ok();
            let trans = translation.unwrap_or_default().trim().to_string();
            let def = definition
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if !trans.is_empty() || def.is_some() {
                return Ok(Some(DictEntry {
                    word: found_word,
                    phonetic: phonetic
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                    translation: trans,
                    definition: def,
                }));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::stem_candidates;

    #[test]
    fn test_stem_candidates_irregular_and_doubled_consonants() {
        assert!(stem_candidates("Running").contains(&"run".to_string()));
        assert!(stem_candidates("stopped").contains(&"stop".to_string()));
        assert!(stem_candidates("went").contains(&"go".to_string()));
        assert!(stem_candidates("studies").contains(&"study".to_string()));
        assert!(stem_candidates("created").contains(&"create".to_string()));
    }
}

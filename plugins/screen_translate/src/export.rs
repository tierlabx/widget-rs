use crate::types::HistoryItem;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[derive(Serialize)]
struct ExportRecord<'a> {
    word: &'a str,
    phonetic: &'a str,
    dict_summary: &'a str,
    ai_summary: &'a str,
    context_line: &'a str,
    source_app: &'a str,
    starred: bool,
    created_at: i64,
    screenshot_path: Option<&'a str>,
}

/// 计算默认导出路径（优先系统下载目录，否则回退至插件数据目录 `exports/`）
pub fn default_export_path(ext: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_name = format!("widget-rs-vocab-{ts}.{ext}");
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = PathBuf::from(profile).join("Downloads");
        if dl.is_dir() {
            return dl.join(file_name);
        }
    }
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("exports")
        .join(file_name)
}

/// 在 Windows 资源管理器中定位并选中刚导出的文件
pub fn reveal_file_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// 导出带 UTF-8 BOM 的标准 CSV 文件（兼容 Excel 直接双击打开）
pub fn export_csv(items: &[HistoryItem], path: &Path) -> anyhow::Result<usize> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::from(
        "\u{feff}Word,Phonetic,Meaning,AiContext,ContextLine,SourceApp,Starred,CreatedAt\n",
    );
    for item in items {
        let cols = [
            csv_escape(&item.word),
            csv_escape(item.phonetic.as_deref().unwrap_or("")),
            csv_escape(&item.dict_summary),
            csv_escape(&item.ai_summary),
            csv_escape(&item.context_line),
            csv_escape(&item.source_app),
            if item.starred { "1" } else { "0" }.to_string(),
            item.created_at.to_string(),
        ];
        out.push_str(&cols.join(","));
        out.push('\n');
    }
    fs::write(path, out)?;
    Ok(items.len())
}

/// 导出美化 JSON 文件
pub fn export_json(items: &[HistoryItem], path: &Path) -> anyhow::Result<usize> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let records: Vec<ExportRecord<'_>> = items
        .iter()
        .map(|it| ExportRecord {
            word: &it.word,
            phonetic: it.phonetic.as_deref().unwrap_or(""),
            dict_summary: &it.dict_summary,
            ai_summary: &it.ai_summary,
            context_line: &it.context_line,
            source_app: &it.source_app,
            starred: it.starred,
            created_at: it.created_at,
            screenshot_path: it.screenshot_path.as_deref(),
        })
        .collect();
    let json = serde_json::to_string_pretty(&records)?;
    fs::write(path, json)?;
    Ok(items.len())
}

/// 导出原生 Anki `.apkg` 牌组包（含 `collection.anki2`、`media` JSON 与上下文截图 PNG）
pub fn export_anki_apkg(items: &[HistoryItem], path: &Path) -> anyhow::Result<usize> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1_700_000_000);
    let tmp_db = path.with_extension("anki2.tmp");
    let _ = fs::remove_file(&tmp_db);

    let (media_map, media_files) = build_anki_sqlite(&tmp_db, items, now_s)?;

    let write_res = (|| -> anyhow::Result<()> {
        let file = File::create(path)?;
        let mut zip = ZipWriter::new(file);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let db_bytes = fs::read(&tmp_db)?;
        zip.start_file("collection.anki2", opts)?;
        zip.write_all(&db_bytes)?;

        let media_json = serde_json::to_string(&media_map)?;
        zip.start_file("media", opts)?;
        zip.write_all(media_json.as_bytes())?;

        for (idx_key, src_path) in media_files {
            if let Ok(bytes) = fs::read(&src_path) {
                zip.start_file(idx_key, opts)?;
                zip.write_all(&bytes)?;
            }
        }
        zip.finish()?;
        Ok(())
    })();

    let _ = fs::remove_file(&tmp_db);
    write_res?;
    Ok(items.len())
}

fn build_anki_sqlite(
    db_path: &Path,
    items: &[HistoryItem],
    now_s: i64,
) -> anyhow::Result<(HashMap<String, String>, Vec<(String, PathBuf)>)> {
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "CREATE TABLE col (
            id integer primary key, crt integer not null, mod integer not null, scm integer not null,
            ver integer not null, dty integer not null, usn integer not null, ls integer not null,
            conf text not null, models text not null, decks text not null, dconf text not null, tags text not null
        );
        CREATE TABLE notes (
            id integer primary key, guid text not null, mid integer not null, mod integer not null,
            usn integer not null, tags text not null, flds text not null, sfld integer not null,
            csum integer not null, flags integer not null, data text not null
        );
        CREATE TABLE cards (
            id integer primary key, nid integer not null, did integer not null, ord integer not null,
            mod integer not null, usn integer not null, type integer not null, queue integer not null,
            due integer not null, ivl integer not null, factor integer not null, reps integer not null,
            lapses integer not null, left integer not null, odue integer not null, odid integer not null,
            flags integer not null, data text not null
        );
        CREATE TABLE revlog (
            id integer primary key, cid integer not null, usn integer not null, ease integer not null,
            ivl integer not null, lastIvl integer not null, factor integer not null, time integer not null, type integer not null
        );
        CREATE TABLE graves (usn integer not null, oid integer not null, type integer not null);",
    )?;

    let deck_id: i64 = 1_700_000_001_001;
    let model_id: i64 = 1_700_000_002_001;
    let models = serde_json::json!({
        model_id.to_string(): {
            "id": model_id, "name": "widget-rs 屏幕查词", "type": 0, "mod": now_s, "usn": -1,
            "sortf": 0, "did": deck_id,
            "tmpls": [{
                "name": "Card 1", "ord": 0,
                "qfmt": "<div style='font-size:24px;font-weight:bold'>{{Word}}</div><div style='color:#666'>{{Phonetic}}</div><div>{{Screenshot}}</div>",
                "afmt": "{{FrontSide}}<hr id=answer><div style='font-size:18px'>{{Meaning}}</div><div style='margin-top:8px;color:#555'>{{Context}}</div><div style='margin-top:6px;font-size:12px;color:#888'>{{SourceApp}}</div>",
                "bqfmt": "", "bafmt": "", "did": null, "bfont": "", "bsize": 0
            }],
            "flds": [
                {"name":"Word","ord":0,"sticky":false,"rtl":false,"font":"Arial","size":20,"media":[]},
                {"name":"Phonetic","ord":1,"sticky":false,"rtl":false,"font":"Arial","size":14,"media":[]},
                {"name":"Meaning","ord":2,"sticky":false,"rtl":false,"font":"Arial","size":18,"media":[]},
                {"name":"Context","ord":3,"sticky":false,"rtl":false,"font":"Arial","size":14,"media":[]},
                {"name":"SourceApp","ord":4,"sticky":false,"rtl":false,"font":"Arial","size":12,"media":[]},
                {"name":"Screenshot","ord":5,"sticky":false,"rtl":false,"font":"Arial","size":12,"media":[]}
            ],
            "css": ".card { font-family: Arial, sans-serif; text-align: left; }",
            "latexPre": "", "latexPost": "", "tags": [], "vers": []
        }
    });
    let decks = serde_json::json!({
        "1": {"id": 1, "name": "Default", "mod": now_s, "usn": 0, "lrnToday":[0,0], "revToday":[0,0], "newToday":[0,0], "timeToday":[0,0], "collapsed": false, "desc": "", "dyn": 0, "conf": 1, "extendNew": 10, "extendRev": 50},
        deck_id.to_string(): {"id": deck_id, "name": "widget-rs 屏幕查词", "mod": now_s, "usn": -1, "lrnToday":[0,0], "revToday":[0,0], "newToday":[0,0], "timeToday":[0,0], "collapsed": false, "desc": "由 widget-rs 屏幕查词导出", "dyn": 0, "conf": 1, "extendNew": 10, "extendRev": 50}
    });
    let conf = serde_json::json!({"activeDecks":[deck_id],"curDeck":deck_id,"curModel":model_id.to_string(),"nextPos":1,"sortBackwards":false,"sortType":"noteFld","timeLim":0,"newSpread":0,"estTimes":true,"collapseTime":1200,"dueCounts":true,"addToCur":true});
    let dconf = serde_json::json!({"1":{"id":1,"name":"Default","mod":0,"usn":0,"maxTaken":60,"autoplay":true,"timer":0,"replayq":true,"new":{"bury":false,"delays":[1,10],"initialFactor":2500,"ints":[1,4,0],"order":1,"perDay":20},"rev":{"bury":false,"ease4":1.3,"fuzz":0.05,"ivlFct":1,"maxIvl":36500,"perDay":200,"minSpace":1},"lapse":{"delays":[10],"leechAction":1,"leechFails":8,"minInt":1,"mult":0}}});

    conn.execute(
        "INSERT INTO col VALUES (1,?1,?1,?1,11,0,0,0,?2,?3,?4,?5,'{}')",
        params![
            now_s,
            conf.to_string(),
            models.to_string(),
            decks.to_string(),
            dconf.to_string()
        ],
    )?;

    let mut media_map = HashMap::new();
    let mut media_files = Vec::new();
    let mut media_idx = 0usize;

    for (i, item) in items.iter().enumerate() {
        let note_id = now_s * 1000 + i as i64 + 1;
        let card_id = note_id + 100_000;
        let meaning = if !item.ai_summary.is_empty() && !item.dict_summary.is_empty() {
            format!("{} | {}", item.ai_summary, item.dict_summary)
        } else if !item.ai_summary.is_empty() {
            item.ai_summary.clone()
        } else {
            item.dict_summary.clone()
        };

        let mut img_html = String::new();
        if let Some(sp) = &item.screenshot_path {
            let p = PathBuf::from(sp);
            if p.is_file() {
                let key = media_idx.to_string();
                let fname = format!("crop_{media_idx}.png");
                img_html = format!("<img src=\"{fname}\">");
                media_map.insert(key.clone(), fname);
                media_files.push((key, p));
                media_idx += 1;
            }
        }

        let fields = [
            item.word.as_str(),
            item.phonetic.as_deref().unwrap_or(""),
            meaning.as_str(),
            item.context_line.as_str(),
            item.source_app.as_str(),
            img_html.as_str(),
        ]
        .join("\x1f");
        let guid = format!("wrs_{note_id}_{}", item.id);
        let csum: i64 = item
            .word
            .bytes()
            .fold(0i64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as i64))
            .abs();
        let tags = if item.starred { " starred " } else { "" };

        conn.execute(
            "INSERT INTO notes VALUES (?1,?2,?3,?4,-1,?5,?6,?7,?8,0,'')",
            params![note_id, guid, model_id, now_s, tags, fields, &item.word, csum],
        )?;
        conn.execute(
            "INSERT INTO cards VALUES (?1,?2,?3,0,?4,-1,0,0,?5,0,0,0,0,0,0,0,0,'')",
            params![card_id, note_id, deck_id, now_s, i as i64 + 1],
        )?;
    }

    Ok((media_map, media_files))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<HistoryItem> {
        vec![HistoryItem {
            id: 1,
            word: "ephemeral".to_string(),
            phonetic: Some("ɪˈfemərəl".to_string()),
            dict_summary: "adj. 短暂的, 瞬息的".to_string(),
            ai_summary: "转瞬即逝的".to_string(),
            context_line: "An ephemeral, bright idea.".to_string(),
            source_app: "Chrome".to_string(),
            starred: true,
            created_at: 1_700_000_100,
            screenshot_path: None,
        }]
    }

    #[test]
    fn test_export_csv_and_json() {
        let dir = std::env::temp_dir().join("widget_rs_export_test");
        let csv_path = dir.join("vocab.csv");
        let json_path = dir.join("vocab.json");
        let items = sample_items();

        assert_eq!(export_csv(&items, &csv_path).unwrap(), 1);
        let csv_text = fs::read_to_string(&csv_path).unwrap();
        assert!(csv_text.starts_with('\u{feff}'));
        assert!(csv_text.contains("\"adj. 短暂的, 瞬息的\""));

        assert_eq!(export_json(&items, &json_path).unwrap(), 1);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&json_path).unwrap()).unwrap();
        assert_eq!(val[0]["word"], "ephemeral");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_export_anki_apkg_contains_valid_sqlite() {
        let dir = std::env::temp_dir().join("widget_rs_anki_test");
        let apkg_path = dir.join("vocab.apkg");
        let items = sample_items();

        assert_eq!(export_anki_apkg(&items, &apkg_path).unwrap(), 1);
        let file = File::open(&apkg_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut db_out = dir.join("extracted.anki2");
        {
            let mut entry = archive.by_name("collection.anki2").unwrap();
            let mut f = File::create(&db_out).unwrap();
            std::io::copy(&mut entry, &mut f).unwrap();
        }
        let conn = Connection::open(&db_out).unwrap();
        let note_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))
            .unwrap();
        let card_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM cards", [], |r| r.get(0))
            .unwrap();
        assert_eq!(note_count, 1);
        assert_eq!(card_count, 1);
        drop(conn);
        let _ = fs::remove_file(&mut db_out);
        let _ = fs::remove_dir_all(&dir);
    }
}

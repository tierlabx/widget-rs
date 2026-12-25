use gpui::{App, AsyncApp};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use widget_core::http::{http_get_stream, HttpTimeouts};

const ECDICT_URLS: &[&str] = &[
    "https://github.com/skywind3000/ECDICT/releases/download/1.0.28/ecdict-sqlite-28.zip",
    "https://gh-proxy.com/https://github.com/skywind3000/ECDICT/releases/download/1.0.28/ecdict-sqlite-28.zip",
];

/// ECDICT 离线词典下载状态
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DictDownloadStatus {
    #[default]
    Idle,
    Downloading {
        stage: String,
        percent: u8,
    },
    Done,
    Error(String),
}

fn status_slot() -> &'static Mutex<DictDownloadStatus> {
    static SLOT: OnceLock<Mutex<DictDownloadStatus>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(DictDownloadStatus::Idle))
}

pub fn get_dict_download_status() -> DictDownloadStatus {
    status_slot()
        .lock()
        .map(|s| s.clone())
        .unwrap_or(DictDownloadStatus::Idle)
}

fn set_status(status: DictDownloadStatus) {
    if let Ok(mut s) = status_slot().lock() {
        *s = status;
    }
}

pub fn is_dict_downloading() -> bool {
    matches!(
        get_dict_download_status(),
        DictDownloadStatus::Downloading { .. }
    )
}

/// 返回默认内置离线词库路径（`%LOCALAPPDATA%/tierlabx/widget-rs/screen_translate/dict.db`）
pub fn default_dict_db_path() -> PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("dict.db")
}

/// 删除默认目录下的离线词库文件
pub fn delete_default_dict() -> anyhow::Result<()> {
    let p = default_dict_db_path();
    if p.is_file() {
        fs::remove_file(p)?;
    }
    set_status(DictDownloadStatus::Idle);
    Ok(())
}

/// 在后台异步下载并解压官方 MIT 开源 ECDICT SQLite 词典（支持镜像回退）
pub fn start_dict_download_async(cx: &mut App) {
    if is_dict_downloading() {
        return;
    }
    set_status(DictDownloadStatus::Downloading {
        stage: "准备下载 ECDICT...".to_string(),
        percent: 0,
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move { download_and_install_ecdict() })
            .await;
        match res {
            Ok(()) => set_status(DictDownloadStatus::Done),
            Err(e) => set_status(DictDownloadStatus::Error(e.to_string())),
        }
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

fn download_and_install_ecdict() -> anyhow::Result<()> {
    let target = default_dict_db_path();
    let dir = target
        .parent()
        .ok_or_else(|| anyhow::anyhow!("无效的词典目录"))?;
    fs::create_dir_all(dir)?;

    let zip_part = dir.join("ecdict-sqlite-28.zip.part");
    let mut last_err = None;
    let mut ok = false;

    for url in ECDICT_URLS {
        match download_zip(url, &zip_part) {
            Ok(()) => {
                ok = true;
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    if !ok {
        let _ = fs::remove_file(&zip_part);
        return Err(last_err.unwrap_or_else(|| anyhow::anyhow!("ECDICT 词典下载失败")));
    }

    set_status(DictDownloadStatus::Downloading {
        stage: "正在解压 dict.db...".to_string(),
        percent: 90,
    });
    let extract_res = extract_sqlite_from_zip(&zip_part, &target);
    let _ = fs::remove_file(&zip_part);
    extract_res?;
    Ok(())
}

fn download_zip(url: &str, dest: &Path) -> anyhow::Result<()> {
    let mut file = File::create(dest)?;
    let mut received: u64 = 0;

    let res = http_get_stream(
        url,
        &[("User-Agent", "widget-rs-screen-translate")],
        HttpTimeouts::from_secs(15, 300),
        |chunk, total| {
            file.write_all(chunk)?;
            received += chunk.len() as u64;
            let pct = match total {
                Some(t) if t > 0 => ((received as f64 / t as f64) * 85.0).clamp(0.0, 85.0) as u8,
                _ => 42,
            };
            set_status(DictDownloadStatus::Downloading {
                stage: format!(
                    "下载 ECDICT 离线词典 ({:.1} MB)",
                    received as f64 / (1024.0 * 1024.0)
                ),
                percent: pct,
            });
            Ok(())
        },
    );
    drop(file);
    if let Err(e) = res {
        let _ = fs::remove_file(dest);
        return Err(e);
    }
    if received < 1024 * 100 {
        let _ = fs::remove_file(dest);
        anyhow::bail!("ECDICT 压缩包体积异常（仅 {received} 字节）");
    }
    Ok(())
}

fn extract_sqlite_from_zip(zip_path: &Path, dest: &Path) -> anyhow::Result<()> {
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut matched_idx = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let Ok(name) = entry.name() else {
            continue;
        };
        if name.contains("..") {
            continue;
        }
        if name.to_ascii_lowercase().ends_with(".db") {
            matched_idx = Some(i);
            break;
        }
    }
    let idx = matched_idx.ok_or_else(|| anyhow::anyhow!("压缩包中未找到 .db 词典文件"))?;
    let mut entry = archive.by_index(idx)?;
    let part = dest.with_extension("db.part");
    let mut out = File::create(&part)?;
    std::io::copy(&mut entry, &mut out)?;
    drop(out);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest)?;
    Ok(())
}

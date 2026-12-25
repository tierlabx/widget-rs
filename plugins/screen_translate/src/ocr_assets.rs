use gpui::{App, AsyncApp};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use widget_core::http::{http_get_stream, HttpTimeouts};

pub const ORT_DLL_NAME: &str = "onnxruntime.dll";
pub const DET_MODEL_NAME: &str = "ppocrv6_tiny_det.onnx";
pub const REC_MODEL_NAME: &str = "ppocrv6_tiny_rec.onnx";
pub const REC_YML_NAME: &str = "ppocrv6_tiny_rec.yml";

const ORT_NUPKG_URL: &str = "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.31.1/microsoft.ml.onnxruntime.1.31.1.nupkg";
const ORT_NUPKG_ENTRY: &str = "runtimes/win-x64/native/onnxruntime.dll";

const DET_URLS: &[&str] = &[
    "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx/resolve/main/inference.onnx",
    "https://hf-mirror.com/PaddlePaddle/PP-OCRv6_tiny_det_onnx/resolve/main/inference.onnx",
];
const REC_URLS: &[&str] = &[
    "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.onnx",
    "https://hf-mirror.com/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.onnx",
];
const REC_YML_URLS: &[&str] = &[
    "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.yml",
    "https://hf-mirror.com/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.yml",
];

/// PaddleOCR 运行时与模型下载状态
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PaddleDownloadStatus {
    #[default]
    Idle,
    Downloading {
        stage: String,
        percent: u8,
    },
    Done,
    Error(String),
}

fn status_slot() -> &'static Mutex<PaddleDownloadStatus> {
    static SLOT: OnceLock<Mutex<PaddleDownloadStatus>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(PaddleDownloadStatus::Idle))
}

pub fn get_paddle_download_status() -> PaddleDownloadStatus {
    status_slot()
        .lock()
        .map(|s| s.clone())
        .unwrap_or(PaddleDownloadStatus::Idle)
}

fn set_status(status: PaddleDownloadStatus) {
    if let Ok(mut s) = status_slot().lock() {
        *s = status;
    }
}

pub fn is_paddle_downloading() -> bool {
    matches!(
        get_paddle_download_status(),
        PaddleDownloadStatus::Downloading { .. }
    )
}

/// 返回 PaddleOCR 模型与 ONNX Runtime DLL 的本地存放目录
pub fn models_dir() -> PathBuf {
    widget_core::get_data_dir()
        .join("screen_translate")
        .join("models")
}

pub fn ort_dll_path() -> PathBuf {
    models_dir().join(ORT_DLL_NAME)
}

pub fn det_model_path() -> PathBuf {
    models_dir().join(DET_MODEL_NAME)
}

pub fn rec_model_path() -> PathBuf {
    models_dir().join(REC_MODEL_NAME)
}

pub fn rec_yml_path() -> PathBuf {
    models_dir().join(REC_YML_NAME)
}

/// 判断 PaddleOCR 全部 4 个本地资源是否均已就绪
pub fn paddle_assets_ready() -> bool {
    ort_dll_path().is_file()
        && det_model_path().is_file()
        && rec_model_path().is_file()
        && rec_yml_path().is_file()
}

/// 生成供设置页展示的资源体积与就绪状态摘要
pub fn paddle_assets_summary() -> String {
    let files = [
        ort_dll_path(),
        det_model_path(),
        rec_model_path(),
        rec_yml_path(),
    ];
    let present = files.iter().filter(|p| p.is_file()).count();
    if present == files.len() {
        let total_bytes: u64 = files
            .iter()
            .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
            .sum();
        let mb = total_bytes as f64 / (1024.0 * 1024.0);
        format!("已就绪（4/4 文件，约 {mb:.1} MB）")
    } else {
        format!("未就绪（{present}/4 文件，约需下载 25 MB，按需加载）")
    }
}

/// 清理全部本地 PaddleOCR 模型与 ONNX Runtime 动态库
pub fn delete_paddle_assets() -> anyhow::Result<()> {
    crate::ocr_paddle::release_paddle_sessions();
    let dir = models_dir();
    if dir.is_dir() {
        for name in [ORT_DLL_NAME, DET_MODEL_NAME, REC_MODEL_NAME, REC_YML_NAME] {
            let p = dir.join(name);
            if p.is_file() {
                let _ = fs::remove_file(p);
            }
        }
    }
    set_status(PaddleDownloadStatus::Idle);
    Ok(())
}

/// 在后台异步下载 ONNX Runtime DLL 与 PP-OCRv6 Tiny 模型（支持 hf-mirror 自动回退）
pub fn start_paddle_download_async(cx: &mut App) {
    if is_paddle_downloading() {
        return;
    }
    set_status(PaddleDownloadStatus::Downloading {
        stage: "准备下载...".to_string(),
        percent: 0,
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move { download_all_assets() })
            .await;
        match res {
            Ok(()) => set_status(PaddleDownloadStatus::Done),
            Err(e) => set_status(PaddleDownloadStatus::Error(e.to_string())),
        }
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

fn download_all_assets() -> anyhow::Result<()> {
    let dir = models_dir();
    fs::create_dir_all(&dir)?;

    if !ort_dll_path().is_file() {
        let nupkg_path = dir.join("onnxruntime.nupkg");
        download_single_url(ORT_NUPKG_URL, &nupkg_path, "下载 ONNX Runtime (1/4)", 0, 40)?;
        set_status(PaddleDownloadStatus::Downloading {
            stage: "解压 onnxruntime.dll...".to_string(),
            percent: 42,
        });
        extract_zip_entry(&nupkg_path, ORT_NUPKG_ENTRY, &ort_dll_path())?;
        let _ = fs::remove_file(&nupkg_path);
    }

    if !det_model_path().is_file() {
        download_with_fallback(
            DET_URLS,
            &det_model_path(),
            "下载检测模型 PP-OCRv6 Det (2/4)",
            45,
            70,
        )?;
    }
    if !rec_model_path().is_file() {
        download_with_fallback(
            REC_URLS,
            &rec_model_path(),
            "下载识别模型 PP-OCRv6 Rec (3/4)",
            70,
            95,
        )?;
    }
    if !rec_yml_path().is_file() {
        download_with_fallback(REC_YML_URLS, &rec_yml_path(), "下载字符字典 (4/4)", 95, 99)?;
    }
    Ok(())
}

fn download_with_fallback(
    urls: &[&str],
    dest: &Path,
    stage: &str,
    pct_start: u8,
    pct_end: u8,
) -> anyhow::Result<()> {
    let mut last_err = None;
    for url in urls {
        match download_single_url(url, dest, stage, pct_start, pct_end) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("{stage} 失败")))
}

fn download_single_url(
    url: &str,
    dest: &Path,
    stage: &str,
    pct_start: u8,
    pct_end: u8,
) -> anyhow::Result<()> {
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let mut file = File::create(&part)?;
    let mut received: u64 = 0;
    let span = pct_end.saturating_sub(pct_start) as f64;

    let res = http_get_stream(
        url,
        &[("User-Agent", "widget-rs-screen-translate")],
        HttpTimeouts::from_secs(15, 180),
        |chunk, total| {
            file.write_all(chunk)?;
            received += chunk.len() as u64;
            let frac = match total {
                Some(t) if t > 0 => (received as f64 / t as f64).clamp(0.0, 1.0),
                _ => 0.5,
            };
            let pct = (pct_start as f64 + frac * span).round().clamp(0.0, 99.0) as u8;
            set_status(PaddleDownloadStatus::Downloading {
                stage: stage.to_string(),
                percent: pct,
            });
            Ok(())
        },
    );
    drop(file);

    if let Err(e) = res {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    if received < 1024 {
        let _ = fs::remove_file(&part);
        anyhow::bail!("{stage} 下载内容异常（仅 {received} 字节）");
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest)?;
    Ok(())
}

fn extract_zip_entry(zip_path: &Path, entry_name: &str, dest: &Path) -> anyhow::Result<()> {
    if entry_name.contains("..") {
        anyhow::bail!("非法解压路径: {entry_name}");
    }
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut entry = archive.by_name(entry_name)?;
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let mut out = File::create(&part)?;
    std::io::copy(&mut entry, &mut out)?;
    drop(out);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest)?;
    Ok(())
}

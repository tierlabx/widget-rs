use crate::capture::CapturedRegion;
use crate::ocr::{OcrResult, OcrWordBox};
use crate::ocr_assets;
use crate::ocr_paddle_post::{
    ctc_decode_word_boxes, extract_db_boxes, parse_character_dict_from_yml, DetBox,
};
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use std::sync::{Mutex, OnceLock};

const DET_MAX_SIDE: f32 = 960.0;
const REC_TARGET_H: usize = 48;
const REC_MIN_W: usize = 16;
const REC_MAX_W: usize = 1280;

const DET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const DET_STD: [f32; 3] = [0.229, 0.224, 0.225];

struct PaddleRuntime {
    det_session: Session,
    rec_session: Session,
    charset: Vec<String>,
}

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

fn runtime_slot() -> &'static Mutex<Option<PaddleRuntime>> {
    static SLOT: OnceLock<Mutex<Option<PaddleRuntime>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// 释放常驻 PaddleOCR ONNX 会话并回收工作集内存
pub fn release_paddle_sessions() {
    if let Ok(mut slot) = runtime_slot().lock() {
        *slot = None;
    }
    widget_core::trim_process_memory();
}

fn ensure_ort_env() -> anyhow::Result<&'static Environment> {
    let dll_path = ocr_assets::ort_dll_path();
    let res = ORT_ENV.get_or_init(|| {
        ort::init_from(&dll_path)
            .map_err(|e| format!("加载 ONNX Runtime 动态库失败: {e}"))?
            .build()
            .map_err(|e| format!("初始化 ONNX Runtime 环境失败: {e}"))
    });
    match res {
        Ok(env) => Ok(env),
        Err(msg) => anyhow::bail!("{msg}"),
    }
}

fn ensure_runtime_loaded() -> anyhow::Result<()> {
    if !ocr_assets::paddle_assets_ready() {
        anyhow::bail!("PaddleOCR 模型未下载，请在屏幕查词设置中点击「一键下载」");
    }
    let env = ensure_ort_env()?;

    let mut slot = runtime_slot()
        .lock()
        .map_err(|_| anyhow::anyhow!("PaddleOCR 运行时锁异常"))?;
    if slot.is_some() {
        return Ok(());
    }

    let yml_text = std::fs::read_to_string(ocr_assets::rec_yml_path())?;
    let charset = parse_character_dict_from_yml(&yml_text);
    if charset.len() <= 2 {
        anyhow::bail!("PP-OCRv6 字符字典解析失败");
    }

    let det_session = Session::builder(env)
        .map_err(|e| anyhow::anyhow!("创建 Det SessionBuilder 失败: {e}"))?
        .with_intra_threads(2)
        .map_err(|e| anyhow::anyhow!("设置 Det 线程数失败: {e}"))?
        .commit_from_file(ocr_assets::det_model_path())
        .map_err(|e| anyhow::anyhow!("加载 Det 模型失败: {e}"))?;
    let rec_session = Session::builder(env)
        .map_err(|e| anyhow::anyhow!("创建 Rec SessionBuilder 失败: {e}"))?
        .with_intra_threads(2)
        .map_err(|e| anyhow::anyhow!("设置 Rec 线程数失败: {e}"))?
        .commit_from_file(ocr_assets::rec_model_path())
        .map_err(|e| anyhow::anyhow!("加载 Rec 模型失败: {e}"))?;

    *slot = Some(PaddleRuntime {
        det_session,
        rec_session,
        charset,
    });
    Ok(())
}

/// 使用本地 PaddleOCR PP-OCRv6 (ONNX Runtime 动态加载) 识别局部截屏区域
pub fn recognize_with_paddle(
    region: &CapturedRegion,
    _language_tag: &str,
) -> anyhow::Result<OcrResult> {
    ensure_runtime_loaded()?;

    let mut slot = runtime_slot()
        .lock()
        .map_err(|_| anyhow::anyhow!("PaddleOCR 运行时锁异常"))?;
    let rt = slot
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("PaddleOCR 运行时未就绪"))?;

    let (det_w, det_h, det_input) = prepare_det_tensor(region);
    let det_tensor = Tensor::from_array(([1usize, 3, det_h, det_w], det_input))?;
    let det_outputs = rt.det_session.run(ort::inputs![det_tensor])?;
    let (det_shape, det_data) = det_outputs[0].try_extract_tensor::<f32>()?;
    let (map_h, map_w) = infer_hw_from_shape(det_shape);
    let det_boxes = extract_db_boxes(
        det_data,
        map_w,
        map_h,
        region.width as f32,
        region.height as f32,
    );
    drop(det_outputs);

    let mut lines = Vec::new();
    let mut words: Vec<OcrWordBox> = Vec::new();

    for det_box in &det_boxes {
        let line_idx = lines.len();
        let (rec_w, rec_input) = prepare_rec_tensor(region, det_box);
        let rec_tensor = Tensor::from_array(([1usize, 3, REC_TARGET_H, rec_w], rec_input))?;
        let rec_outputs = rt.rec_session.run(ort::inputs![rec_tensor])?;
        let (rec_shape, rec_data) = rec_outputs[0].try_extract_tensor::<f32>()?;
        let (steps, num_classes) = infer_tc_from_shape(rec_shape);
        let (line_text, line_words) =
            ctc_decode_word_boxes(rec_data, steps, num_classes, &rt.charset, det_box, line_idx);
        if !line_text.is_empty() {
            lines.push(line_text);
            words.extend(line_words);
        }
    }

    Ok(OcrResult { lines, words })
}

fn infer_hw_from_shape(shape: &[i64]) -> (usize, usize) {
    match shape.len() {
        4 => (shape[2].max(0) as usize, shape[3].max(0) as usize),
        3 => (shape[1].max(0) as usize, shape[2].max(0) as usize),
        2 => (shape[0].max(0) as usize, shape[1].max(0) as usize),
        _ => (0, 0),
    }
}

fn infer_tc_from_shape(shape: &[i64]) -> (usize, usize) {
    match shape.len() {
        3 => (shape[1].max(0) as usize, shape[2].max(0) as usize),
        2 => (shape[0].max(0) as usize, shape[1].max(0) as usize),
        _ => (0, 0),
    }
}

fn sample_rgb_bilinear(region: &CapturedRegion, sx_f: f32, sy_f: f32) -> [f32; 3] {
    let sw = region.width.max(1) as usize;
    let sh = region.height.max(1) as usize;
    let x0 = sx_f.floor().clamp(0.0, (sw - 1) as f32) as usize;
    let y0 = sy_f.floor().clamp(0.0, (sh - 1) as f32) as usize;
    let x1 = (x0 + 1).min(sw - 1);
    let y1 = (y0 + 1).min(sh - 1);
    let fx = (sx_f - x0 as f32).clamp(0.0, 1.0);
    let fy = (sy_f - y0 as f32).clamp(0.0, 1.0);

    let px = |x: usize, y: usize| -> [f32; 3] {
        let i = (y * sw + x) * 4;
        [
            region.bgra[i + 2] as f32,
            region.bgra[i + 1] as f32,
            region.bgra[i] as f32,
        ]
    };
    let p00 = px(x0, y0);
    let p10 = px(x1, y0);
    let p01 = px(x0, y1);
    let p11 = px(x1, y1);

    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let top = p00[c] * (1.0 - fx) + p10[c] * fx;
        let bot = p01[c] * (1.0 - fx) + p11[c] * fx;
        out[c] = top * (1.0 - fy) + bot * fy;
    }
    out
}

fn align_to_32(v: f32) -> usize {
    (((v / 32.0).round() as usize).max(1)) * 32
}

fn prepare_det_tensor(region: &CapturedRegion) -> (usize, usize, Vec<f32>) {
    let sw = region.width.max(1) as f32;
    let sh = region.height.max(1) as f32;
    let ratio = if sw.max(sh) > DET_MAX_SIDE {
        DET_MAX_SIDE / sw.max(sh)
    } else {
        1.0
    };
    let dst_w = align_to_32(sw * ratio);
    let dst_h = align_to_32(sh * ratio);
    let plane = dst_w * dst_h;
    let mut data = vec![0.0f32; 3 * plane];

    for dy in 0..dst_h {
        let sy = (dy as f32 + 0.5) * (sh / dst_h as f32) - 0.5;
        for dx in 0..dst_w {
            let sx = (dx as f32 + 0.5) * (sw / dst_w as f32) - 0.5;
            let rgb = sample_rgb_bilinear(region, sx, sy);
            let idx = dy * dst_w + dx;
            data[idx] = (rgb[0] / 255.0 - DET_MEAN[0]) / DET_STD[0];
            data[plane + idx] = (rgb[1] / 255.0 - DET_MEAN[1]) / DET_STD[1];
            data[2 * plane + idx] = (rgb[2] / 255.0 - DET_MEAN[2]) / DET_STD[2];
        }
    }
    (dst_w, dst_h, data)
}

fn prepare_rec_tensor(region: &CapturedRegion, det: &DetBox) -> (usize, Vec<f32>) {
    let aspect = (det.w / det.h.max(1.0)).max(0.5);
    let dst_w = ((REC_TARGET_H as f32 * aspect).ceil() as usize).clamp(REC_MIN_W, REC_MAX_W);
    let plane = dst_w * REC_TARGET_H;
    let mut data = vec![0.0f32; 3 * plane];

    for dy in 0..REC_TARGET_H {
        let sy = det.y + (dy as f32 + 0.5) * (det.h / REC_TARGET_H as f32) - 0.5;
        for dx in 0..dst_w {
            let sx = det.x + (dx as f32 + 0.5) * (det.w / dst_w as f32) - 0.5;
            let rgb = sample_rgb_bilinear(region, sx, sy);
            let idx = dy * dst_w + dx;
            data[idx] = (rgb[0] / 255.0 - 0.5) / 0.5;
            data[plane + idx] = (rgb[1] / 255.0 - 0.5) / 0.5;
            data[2 * plane + idx] = (rgb[2] / 255.0 - 0.5) / 0.5;
        }
    }
    (dst_w, data)
}

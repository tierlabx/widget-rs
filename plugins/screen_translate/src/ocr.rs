use crate::capture::{preprocess_for_ocr, CapturedRegion};
use crate::config::ScreenTranslateConfig;
use crate::term_candidates::{build_multiline_context, build_term_candidates};
use crate::types::{ContextExplain, TermCandidate};
use widget_core::Rect;

/// OCR 识别出的单个词及行内边界框（相对原始裁切图物理坐标）
#[derive(Clone, Debug, PartialEq)]
pub struct OcrWordBox {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub line_index: usize,
}

/// OCR 识别结果（包含所有词框与行文本）
#[derive(Clone, Debug, Default)]
pub struct OcrResult {
    pub lines: Vec<String>,
    pub words: Vec<OcrWordBox>,
}

/// 光标命中的目标词、所在行上下文、多行段落及可切换候选词
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitWord {
    pub word: String,
    pub context_line: String,
    pub context_paragraph: String,
    pub screen_rect: Rect,
    pub candidates: Vec<TermCandidate>,
    pub engine_badge: String,
}

/// 统一查词识别调度结果
pub enum OcrDispatchResult {
    /// 来自 UIA / WinRT / PaddleOCR 的精确命中词框
    Hit(HitWord),
    /// 来自多模态 AI 视觉的直出结果
    VisionDirect {
        word: String,
        phonetic: Option<String>,
        context_line: String,
        explain: ContextExplain,
        screen_rect: Rect,
    },
}

/// 可扩展 OCR 后端接口
pub trait OcrBackend: Send + Sync {
    fn recognize(&self, region: &CapturedRegion, language_tag: &str) -> anyhow::Result<OcrResult>;
}

/// 统一识别光标处目标词（支持 UIA 优先 + WinRT / PaddleOCR / AI 视觉引擎切换）
pub fn recognize_cursor_target(
    region: &CapturedRegion,
    cursor: (i32, i32),
    cfg: &ScreenTranslateConfig,
) -> anyhow::Result<Option<OcrDispatchResult>> {
    // 1. 可选 UI Automation 快速通道（浏览器/编辑器等原生控件零 OCR 误差）
    if cfg.uia_first {
        if let Some(hit) = crate::ocr_uia::try_extract_hit(cursor) {
            return Ok(Some(OcrDispatchResult::Hit(hit)));
        }
    }

    // 2. 按设置页选定的 OCR 引擎分发
    match cfg.ocr_engine.as_str() {
        "ai_vision" => {
            let out = crate::ai_vision::recognize_and_explain(region, cfg)?;
            Ok(Some(OcrDispatchResult::VisionDirect {
                word: out.word,
                phonetic: out.phonetic,
                context_line: out.context_line,
                explain: out.explain,
                screen_rect: out.screen_rect,
            }))
        }
        "paddle_onnx" => {
            let ocr_res = crate::ocr_paddle::recognize_with_paddle(region, &cfg.ocr_language)?;
            let hit = hit_test_word(
                &ocr_res,
                region.local_cursor,
                (region.screen_rect.left, region.screen_rect.top),
                region.scale,
            )
            .map(|mut h| {
                h.engine_badge = "PaddleOCR".to_string();
                h
            });
            Ok(hit.map(OcrDispatchResult::Hit))
        }
        _ => {
            let ocr_res = WinRtOcrEngine.recognize(region, &cfg.ocr_language)?;
            let hit = hit_test_word(
                &ocr_res,
                region.local_cursor,
                (region.screen_rect.left, region.screen_rect.top),
                region.scale,
            )
            .map(|mut h| {
                h.engine_badge = "WinRT".to_string();
                h
            });
            Ok(hit.map(OcrDispatchResult::Hit))
        }
    }
}

/// 枚举 Windows 当前已安装的 OCR 语言标签
pub fn available_ocr_languages() -> Vec<String> {
    use windows::Media::Ocr::OcrEngine;
    let Ok(langs) = OcrEngine::AvailableRecognizerLanguages() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Ok(size) = langs.Size() {
        for i in 0..size {
            if let Ok(lang) = langs.GetAt(i) {
                if let Ok(tag) = lang.LanguageTag() {
                    out.push(tag.to_string_lossy());
                }
            }
        }
    }
    out
}

/// 判断字符是否属于中日韩表意/假名字符
pub fn is_cjk_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
    )
}

/// 剥离首尾标点，保留内部连字符和撇号（例如 `state-of-the-art`、`don't`）
pub fn clean_word(raw: &str) -> String {
    let is_trim = |c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '.' | ','
                    | '!'
                    | '?'
                    | ';'
                    | ':'
                    | '"'
                    | '\''
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '<'
                    | '>'
                    | '。'
                    | '，'
                    | '！'
                    | '？'
                    | '；'
                    | '：'
                    | '“'
                    | '”'
                    | '‘'
                    | '’'
                    | '（'
                    | '）'
                    | '【'
                    | '】'
                    | '`'
                    | '/'
                    | '\\'
                    | '|'
                    | '_'
                    | '-'
                    | '—'
            )
    };
    raw.trim_matches(is_trim).to_string()
}

fn point_to_rect_distance(px: f32, py: f32, w: &OcrWordBox) -> f32 {
    let rx1 = w.x;
    let ry1 = w.y;
    let rx2 = w.x + w.width;
    let ry2 = w.y + w.height;
    let dx = (rx1 - px).max(0.0).max(px - rx2);
    let dy = (ry1 - py).max(0.0).max(py - ry2);
    (dx * dx + dy * dy).sqrt()
}

/// 当命中单字 CJK 词框时，向左右合并紧密相邻的 CJK 字符（最多合并为 4 字短语）
fn merge_adjacent_cjk(
    words: &[OcrWordBox],
    picked_idx: usize,
    scale: f32,
) -> (String, f32, f32, f32, f32) {
    let picked = &words[picked_idx];
    let cleaned = clean_word(&picked.text);
    let is_single_cjk = cleaned.chars().count() == 1 && cleaned.chars().all(is_cjk_char);
    if !is_single_cjk {
        return (
            cleaned,
            picked.x,
            picked.y,
            picked.x + picked.width,
            picked.y + picked.height,
        );
    }

    let max_gap = 8.0 * scale.max(1.0);
    let mut left_idx = picked_idx;
    let mut right_idx = picked_idx;

    while left_idx > 0 && (right_idx - left_idx) < 3 {
        let prev = &words[left_idx - 1];
        let curr = &words[left_idx];
        let prev_clean = clean_word(&prev.text);
        if prev.line_index != picked.line_index
            || prev_clean.is_empty()
            || !prev_clean.chars().all(is_cjk_char)
        {
            break;
        }
        let gap = curr.x - (prev.x + prev.width);
        if gap > max_gap || gap < -max_gap {
            break;
        }
        left_idx -= 1;
    }

    while right_idx + 1 < words.len() && (right_idx - left_idx) < 3 {
        let next = &words[right_idx + 1];
        let curr = &words[right_idx];
        let next_clean = clean_word(&next.text);
        if next.line_index != picked.line_index
            || next_clean.is_empty()
            || !next_clean.chars().all(is_cjk_char)
        {
            break;
        }
        let gap = next.x - (curr.x + curr.width);
        if gap > max_gap || gap < -max_gap {
            break;
        }
        right_idx += 1;
    }

    let mut merged = String::new();
    let mut x1 = f32::MAX;
    let mut y1 = f32::MAX;
    let mut x2 = f32::MIN;
    let mut y2 = f32::MIN;
    for w in &words[left_idx..=right_idx] {
        merged.push_str(&clean_word(&w.text));
        x1 = x1.min(w.x);
        y1 = y1.min(w.y);
        x2 = x2.max(w.x + w.width);
        y2 = y2.max(w.y + w.height);
    }
    (merged, x1, y1, x2, y2)
}

/// 根据光标在裁切图内的局部坐标命中目标单词、所在行、多行上下文与候选短语
pub fn hit_test_word(
    result: &OcrResult,
    local_cursor: (i32, i32),
    origin: (i32, i32),
    scale: f32,
) -> Option<HitWord> {
    let px = local_cursor.0 as f32;
    let py = local_cursor.1 as f32;
    let pad = 2.5 * scale.max(1.0);
    let max_dist = 26.0 * scale.max(1.0);

    let mut exact: Option<usize> = None;
    let mut best: Option<(usize, f32)> = None;

    for (idx, w) in result.words.iter().enumerate() {
        if clean_word(&w.text).is_empty() {
            continue;
        }
        let inside = px >= w.x - pad
            && px <= w.x + w.width + pad
            && py >= w.y - pad
            && py <= w.y + w.height + pad;
        if inside {
            exact = Some(idx);
            break;
        }
        let d = point_to_rect_distance(px, py, w);
        if d <= max_dist && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((idx, d));
        }
    }

    let picked_idx = exact.or_else(|| best.map(|(i, _)| i))?;
    let picked = &result.words[picked_idx];
    let (word, x1, y1, x2, y2) = merge_adjacent_cjk(&result.words, picked_idx, scale);
    if word.is_empty() {
        return None;
    }

    let context_line = result
        .lines
        .get(picked.line_index)
        .cloned()
        .unwrap_or_else(|| word.clone());
    let context_paragraph = {
        let multi = build_multiline_context(&result.lines, picked.line_index);
        if multi.is_empty() {
            context_line.clone()
        } else {
            multi
        }
    };

    let screen_rect = Rect {
        left: origin.0 + x1.round() as i32,
        top: origin.1 + y1.round() as i32,
        right: origin.0 + x2.round() as i32,
        bottom: origin.1 + y2.round() as i32,
    };

    let candidates = build_term_candidates(result, picked_idx, &word, screen_rect, origin);

    Some(HitWord {
        word,
        context_line,
        context_paragraph,
        screen_rect,
        candidates,
        engine_badge: "WinRT".to_string(),
    })
}

/// Windows 原生 WinRT OCR 后端
#[derive(Default)]
pub struct WinRtOcrEngine;

impl WinRtOcrEngine {
    fn create_engine(language_tag: &str) -> anyhow::Result<windows::Media::Ocr::OcrEngine> {
        use windows::core::HSTRING;
        use windows::Globalization::Language;
        use windows::Media::Ocr::OcrEngine;

        let trimmed = language_tag.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            let lang = Language::CreateLanguage(&HSTRING::from(trimmed))?;
            if let Ok(engine) = OcrEngine::TryCreateFromLanguage(&lang) {
                return Ok(engine);
            }
        }
        OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|e| anyhow::anyhow!("无法初始化 Windows OCR 引擎（请检查系统语言包）: {e}"))
    }
}

impl OcrBackend for WinRtOcrEngine {
    fn recognize(&self, region: &CapturedRegion, language_tag: &str) -> anyhow::Result<OcrResult> {
        use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
        use windows::Storage::Streams::DataWriter;

        let engine = Self::create_engine(language_tag)?;
        let prep = preprocess_for_ocr(region);
        let inv = 1.0 / prep.upscale_factor;

        let writer = DataWriter::new()?;
        writer.WriteBytes(&prep.bgra)?;
        let buffer = writer.DetachBuffer()?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            prep.width,
            prep.height,
            BitmapAlphaMode::Ignore,
        )?;

        let ocr_result = engine.RecognizeAsync(&bitmap)?.get()?;
        let lines_iv = ocr_result.Lines()?;
        let line_count = lines_iv.Size()?;

        let mut lines = Vec::with_capacity(line_count as usize);
        let mut words = Vec::new();
        for li in 0..line_count {
            let line = lines_iv.GetAt(li)?;
            lines.push(line.Text()?.to_string_lossy());
            let words_iv = line.Words()?;
            let word_count = words_iv.Size()?;
            for wi in 0..word_count {
                let w = words_iv.GetAt(wi)?;
                let rect = w.BoundingRect()?;
                words.push(OcrWordBox {
                    text: w.Text()?.to_string_lossy(),
                    x: rect.X * inv,
                    y: rect.Y * inv,
                    width: rect.Width * inv,
                    height: rect.Height * inv,
                    line_index: li as usize,
                });
            }
        }

        Ok(OcrResult { lines, words })
    }
}

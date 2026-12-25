use crate::capture;
use crate::config::ScreenTranslateConfig;
use crate::history;
use crate::lookup_pipeline::{
    dispatch_ai_explain, present_vision_result, run_lookup_pipeline, LookupRequest,
};
use crate::ocr::{self, OcrDispatchResult};
use crate::overlay::LookupOverlaySnapshot;
use crate::types::LoadState;
use gpui::{App, AsyncApp};
use std::sync::atomic::{AtomicU64, Ordering};
use widget_core::Rect;

pub(crate) static LOOKUP_SEQ: AtomicU64 = AtomicU64::new(0);

/// 触发手动输入查词（来自桌面卡片输入框）
pub fn trigger_manual_lookup(word: String, cx: &mut App) {
    let seq = LOOKUP_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    let (cursor, _) = capture::capture_cursor_context();
    let anchor = Rect {
        left: cursor.0,
        top: cursor.1,
        right: cursor.0 + 40,
        bottom: cursor.1 + 24,
    };
    run_lookup_pipeline(
        cx,
        seq,
        LookupRequest {
            word: word.clone(),
            context_line: word.clone(),
            context_paragraph: word,
            source_app: "手动查词".to_string(),
            engine_badge: "手动".to_string(),
            anchor,
            highlight_target: false,
            candidates: Vec::new(),
            active_idx: 0,
            screenshot_path: None,
            screenshot_b64: None,
            reuse_overlay_window: false,
        },
    );
}

/// 在当前查词浮层内切换候选词/短语并移动荧光高亮框
pub fn select_candidate(idx: usize, cx: &mut App) {
    let Some(snap) = cx.try_global::<LookupOverlaySnapshot>().cloned() else {
        return;
    };
    let Some(cand) = snap.candidates.get(idx).cloned() else {
        return;
    };
    let seq = LOOKUP_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    crate::overlay_host::update_highlight_only(cx, cand.screen_rect, cand.text.clone());

    run_lookup_pipeline(
        cx,
        seq,
        LookupRequest {
            word: cand.text,
            context_line: snap.context_line,
            context_paragraph: snap.context_paragraph,
            source_app: snap.source_app,
            engine_badge: snap.engine_badge,
            anchor: cand.screen_rect,
            highlight_target: true,
            candidates: snap.candidates,
            active_idx: idx,
            screenshot_path: None,
            screenshot_b64: None,
            reuse_overlay_window: true,
        },
    );
}

/// 触发全局热键指词 OCR / UIA / AI 视觉查词
pub fn trigger_screen_lookup(cx: &mut App) {
    let seq = LOOKUP_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let (cursor, source_app) = capture::capture_cursor_context();
    let anchor = Rect {
        left: cursor.0,
        top: cursor.1,
        right: cursor.0 + 24,
        bottom: cursor.1 + 24,
    };
    let notice = if cfg.ocr_engine == "ai_vision" {
        "正在使用 AI 视觉识别光标处文字..."
    } else if cfg.ocr_engine == "paddle_onnx" {
        "正在使用 PaddleOCR 识别..."
    } else {
        "正在识别光标处文字..."
    };
    crate::overlay_host::open_or_refresh_overlay(
        cx,
        LookupOverlaySnapshot {
            seq,
            visible: true,
            status_notice: Some(notice.to_string()),
            anchor_phys_rect: Some(anchor),
            max_width: 260.0,
            ..Default::default()
        },
    );

    let logical_size = cfg.capture_logical_size();
    let cfg_bg = cfg.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move {
                let region = capture::capture_around_cursor(cursor, logical_size)?;
                let target = ocr::recognize_cursor_target(&region, cursor, &cfg_bg)?;
                let (shot_path, shot_b64) = match &target {
                    Some(OcrDispatchResult::Hit(hit)) => {
                        let sp = if cfg_bg.save_screenshots {
                            history::save_context_crop(&region, hit.screen_rect)
                        } else {
                            None
                        };
                        let b64 = if cfg_bg.ai_enabled && cfg_bg.ai_include_screenshot {
                            crate::ai_vision::encode_region_png_base64(&region, true).ok()
                        } else {
                            None
                        };
                        (sp, b64)
                    }
                    Some(OcrDispatchResult::VisionDirect { screen_rect, .. }) => {
                        let sp = if cfg_bg.save_screenshots {
                            history::save_context_crop(&region, *screen_rect)
                        } else {
                            None
                        };
                        (sp, None)
                    }
                    None => (None, None),
                };
                Ok::<_, anyhow::Error>((target, shot_path, shot_b64))
            })
            .await;
        if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
            return;
        }
        cx.update(|cx| match res {
            Ok((Some(OcrDispatchResult::Hit(hit)), shot_path, shot_b64)) => run_lookup_pipeline(
                cx,
                seq,
                LookupRequest {
                    word: hit.word,
                    context_line: hit.context_line,
                    context_paragraph: hit.context_paragraph,
                    source_app,
                    engine_badge: hit.engine_badge,
                    anchor: hit.screen_rect,
                    highlight_target: true,
                    candidates: hit.candidates,
                    active_idx: 0,
                    screenshot_path: shot_path,
                    screenshot_b64: shot_b64,
                    reuse_overlay_window: false,
                },
            ),
            Ok((
                Some(OcrDispatchResult::VisionDirect {
                    word,
                    phonetic,
                    context_line,
                    explain,
                    screen_rect,
                }),
                shot_path,
                _,
            )) => present_vision_result(
                cx,
                seq,
                cfg,
                word,
                phonetic,
                context_line,
                source_app,
                explain,
                screen_rect,
                shot_path,
            ),
            Ok((None, _, _)) => crate::overlay_host::open_or_refresh_overlay(
                cx,
                LookupOverlaySnapshot {
                    seq,
                    visible: true,
                    status_notice: Some("光标处未识别到文字（独占全屏请切无边框窗口）".to_string()),
                    anchor_phys_rect: Some(anchor),
                    max_width: 310.0,
                    ..Default::default()
                },
            ),
            Err(e) => crate::overlay_host::open_or_refresh_overlay(
                cx,
                LookupOverlaySnapshot {
                    seq,
                    visible: true,
                    status_notice: Some(format!("识别失败：{e}")),
                    anchor_phys_rect: Some(anchor),
                    max_width: 340.0,
                    ..Default::default()
                },
            ),
        });
    })
    .detach();
}

/// 重新发起当前浮层词条的 AI 语境解释
pub fn retry_ai_lookup(cx: &mut App) {
    let Some(mut snap) = cx.try_global::<LookupOverlaySnapshot>().cloned() else {
        return;
    };
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    snap.ai_state = LoadState::Loading;
    let (seq, word, ctx) = (snap.seq, snap.word.clone(), snap.context_paragraph.clone());
    cx.set_global(snap);
    cx.refresh_windows();
    dispatch_ai_explain(cx, seq, cfg, word, ctx, None);
}

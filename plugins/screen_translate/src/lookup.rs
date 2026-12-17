use crate::ai_client;
use crate::capture;
use crate::config::ScreenTranslateConfig;
use crate::dict;
use crate::history;
use crate::ocr::{self, OcrBackend, WinRtOcrEngine};
use crate::online_dict;
use crate::overlay::LookupOverlaySnapshot;
use crate::types::LoadState;
use gpui::{App, AsyncApp};
use std::sync::atomic::{AtomicU64, Ordering};
use widget_core::Rect;

static LOOKUP_SEQ: AtomicU64 = AtomicU64::new(0);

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
        word.clone(),
        word,
        "手动查词".to_string(),
        anchor,
        false,
    );
}

/// 触发全局热键指词 OCR 查词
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
    crate::open_or_refresh_overlay(
        cx,
        LookupOverlaySnapshot {
            seq,
            visible: true,
            status_notice: Some("正在识别光标处文字...".to_string()),
            anchor_phys_rect: Some(anchor),
            max_width: 240.0,
            ..Default::default()
        },
    );

    let logical_size = cfg.capture_logical_size();
    let ocr_lang = cfg.ocr_language.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move {
                let region = capture::capture_around_cursor(cursor, logical_size)?;
                let ocr_res = WinRtOcrEngine.recognize(&region, &ocr_lang)?;
                Ok::<_, anyhow::Error>(ocr::hit_test_word(
                    &ocr_res,
                    region.local_cursor,
                    (region.screen_rect.left, region.screen_rect.top),
                    region.scale,
                ))
            })
            .await;
        if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
            return;
        }
        let _ = cx.update(|cx| match res {
            Ok(Some(hit)) => run_lookup_pipeline(
                cx,
                seq,
                hit.word,
                hit.context_line,
                source_app,
                hit.screen_rect,
                true,
            ),
            Ok(None) => crate::open_or_refresh_overlay(
                cx,
                LookupOverlaySnapshot {
                    seq,
                    visible: true,
                    status_notice: Some("光标处未识别到文字（独占全屏请切无边框窗口）".to_string()),
                    anchor_phys_rect: Some(anchor),
                    max_width: 300.0,
                    ..Default::default()
                },
            ),
            Err(e) => crate::open_or_refresh_overlay(
                cx,
                LookupOverlaySnapshot {
                    seq,
                    visible: true,
                    status_notice: Some(format!("OCR 失败：{e}")),
                    anchor_phys_rect: Some(anchor),
                    max_width: 300.0,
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
    let (seq, word, ctx) = (snap.seq, snap.word.clone(), snap.context_line.clone());
    cx.set_global(snap);
    cx.refresh_windows();
    dispatch_ai_explain(cx, seq, cfg, word, ctx);
}

fn run_lookup_pipeline(
    cx: &mut App,
    seq: u64,
    word: String,
    context_line: String,
    source_app: String,
    anchor: Rect,
    highlight_target: bool,
) {
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let dict_path = dict::resolve_dict_path(&cfg.dict_db_path);
    let local_hit = dict::lookup_local_dict(&dict_path, &word).ok().flatten();
    let cached_hit = if local_hit.is_none() {
        online_dict::lookup_cached(&word)
    } else {
        None
    };

    let (dict_state, badge, need_online) = match (local_hit, cached_hit) {
        (Some(e), _) => (LoadState::Ready(e), "离线词典".to_string(), false),
        (None, Some(e)) => (LoadState::Ready(e), "缓存快译".to_string(), false),
        (None, None) => (LoadState::Loading, "在线快译".to_string(), true),
    };
    let (dict_summary, phonetic) = match &dict_state {
        LoadState::Ready(e) => (e.translation.clone(), e.phonetic.clone()),
        _ => (String::new(), None),
    };
    let _ = history::record_lookup(
        &word,
        phonetic.as_deref(),
        &dict_summary,
        "",
        &context_line,
        &source_app,
    );
    crate::bump_history_revision(cx);

    let ai_enabled = cfg.ai_enabled;
    crate::open_or_refresh_overlay(
        cx,
        LookupOverlaySnapshot {
            seq,
            visible: true,
            pinned: false,
            starred: false,
            word: word.clone(),
            context_line: context_line.clone(),
            source_badge: badge,
            status_notice: None,
            dict_state,
            ai_state: if ai_enabled {
                LoadState::Loading
            } else {
                LoadState::Idle
            },
            anchor_phys_rect: Some(anchor),
            highlight_target,
            max_width: cfg.overlay_max_width,
        },
    );

    if need_online {
        let w = word.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { online_dict::lookup_online(&w) })
                .await;
            if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
                return;
            }
            let _ = cx.update(|cx| {
                if let Some(mut s) = cx.try_global::<LookupOverlaySnapshot>().cloned() {
                    if s.seq == seq {
                        match res {
                            Ok(entry) => {
                                let _ = history::record_lookup(
                                    &s.word,
                                    entry.phonetic.as_deref(),
                                    &entry.translation,
                                    "",
                                    &s.context_line,
                                    &source_app,
                                );
                                s.dict_state = LoadState::Ready(entry);
                                s.source_badge = "在线快译".to_string();
                                crate::bump_history_revision(cx);
                            }
                            Err(e) => s.dict_state = LoadState::Error(e.to_string()),
                        }
                        cx.set_global(s);
                        cx.refresh_windows();
                    }
                }
            });
        })
        .detach();
    }

    if ai_enabled {
        dispatch_ai_explain(cx, seq, cfg, word, context_line);
    }
}

fn dispatch_ai_explain(
    cx: &mut App,
    seq: u64,
    cfg: ScreenTranslateConfig,
    word: String,
    context_line: String,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move { ai_client::request_context_explain(&cfg, &word, &context_line) })
            .await;
        if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
            return;
        }
        let _ = cx.update(|cx| {
            if let Some(mut s) = cx.try_global::<LookupOverlaySnapshot>().cloned() {
                if s.seq == seq {
                    match res {
                        Ok(explain) => {
                            let _ =
                                history::update_ai_summary(&s.word, &explain.meaning_in_context);
                            s.ai_state = LoadState::Ready(explain);
                            crate::bump_history_revision(cx);
                        }
                        Err(e) => s.ai_state = LoadState::Error(e.to_string()),
                    }
                    cx.set_global(s);
                    cx.refresh_windows();
                }
            }
        });
    })
    .detach();
}

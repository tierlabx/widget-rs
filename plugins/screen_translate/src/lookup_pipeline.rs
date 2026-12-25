use crate::ai_client;
use crate::config::ScreenTranslateConfig;
use crate::dict;
use crate::history;
use crate::lookup::LOOKUP_SEQ;
use crate::online_dict;
use crate::overlay::LookupOverlaySnapshot;
use crate::types::{ContextExplain, DictEntry, LoadState, TermCandidate};
use gpui::{App, AsyncApp};
use std::sync::atomic::Ordering;
use widget_core::Rect;

pub(crate) struct LookupRequest {
    pub word: String,
    pub context_line: String,
    pub context_paragraph: String,
    pub source_app: String,
    pub engine_badge: String,
    pub anchor: Rect,
    pub highlight_target: bool,
    pub candidates: Vec<TermCandidate>,
    pub active_idx: usize,
    pub screenshot_path: Option<String>,
    pub screenshot_b64: Option<String>,
    pub reuse_overlay_window: bool,
}

pub(crate) fn present_vision_result(
    cx: &mut App,
    seq: u64,
    cfg: ScreenTranslateConfig,
    word: String,
    phonetic: Option<String>,
    context_line: String,
    source_app: String,
    explain: ContextExplain,
    anchor: Rect,
    screenshot_path: Option<String>,
) {
    let _ = history::record_lookup(
        &word,
        phonetic.as_deref(),
        &explain.meaning_in_context,
        &explain.meaning_in_context,
        &context_line,
        &source_app,
        screenshot_path.as_deref(),
    );
    crate::bump_history_revision(cx);

    let dict_entry = DictEntry {
        word: word.clone(),
        phonetic,
        translation: explain.meaning_in_context.clone(),
        definition: None,
    };
    crate::overlay_host::open_or_refresh_overlay(
        cx,
        LookupOverlaySnapshot {
            seq,
            visible: true,
            word,
            context_line: context_line.clone(),
            context_paragraph: context_line,
            source_app,
            source_badge: "多模态直译".to_string(),
            engine_badge: "AI视觉".to_string(),
            dict_state: LoadState::Ready(dict_entry),
            ai_state: LoadState::Ready(explain),
            anchor_phys_rect: Some(anchor),
            highlight_target: true,
            max_width: cfg.overlay_max_width,
            ..Default::default()
        },
    );
}

pub(crate) fn run_lookup_pipeline(cx: &mut App, seq: u64, req: LookupRequest) {
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let dict_path = dict::resolve_dict_path(&cfg.dict_db_path);
    let local_hit = dict::lookup_local_dict(&dict_path, &req.word)
        .ok()
        .flatten();
    let cached_hit = if local_hit.is_none() {
        online_dict::lookup_cached(&req.word)
    } else {
        None
    };

    let (dict_state, badge, need_online) = match (local_hit, cached_hit) {
        (Some(e), _) => (LoadState::Ready(e), "离线词典".to_string(), false),
        (None, Some(e)) => (LoadState::Ready(e), "缓存快译".to_string(), false),
        (None, None) => (LoadState::Loading, "在线快译".to_string(), true),
    };
    if let LoadState::Ready(e) = &dict_state {
        let _ = history::record_lookup(
            &req.word,
            e.phonetic.as_deref(),
            &e.translation,
            "",
            &req.context_line,
            &req.source_app,
            req.screenshot_path.as_deref(),
        );
        crate::bump_history_revision(cx);
    }

    let snap = LookupOverlaySnapshot {
        seq,
        visible: true,
        pinned: cx
            .try_global::<LookupOverlaySnapshot>()
            .map(|s| req.reuse_overlay_window && s.pinned)
            .unwrap_or(false),
        starred: false,
        word: req.word.clone(),
        context_line: req.context_line.clone(),
        context_paragraph: req.context_paragraph.clone(),
        source_app: req.source_app.clone(),
        source_badge: badge,
        engine_badge: req.engine_badge,
        status_notice: None,
        dict_state,
        ai_state: if cfg.ai_enabled {
            LoadState::Loading
        } else {
            LoadState::Idle
        },
        anchor_phys_rect: Some(req.anchor),
        highlight_target: req.highlight_target,
        max_width: cfg.overlay_max_width,
        font_scale: cfg.popup_font_scale(),
        candidates: req.candidates,
        active_candidate_idx: req.active_idx,
        ..Default::default()
    };

    if req.reuse_overlay_window {
        cx.set_global(snap);
        crate::overlay_host::refresh_overlay_bounds(cx);
    } else {
        crate::overlay_host::open_or_refresh_overlay(cx, snap);
    }

    if need_online {
        let w = req.word.clone();
        let src_app = req.source_app.clone();
        let shot = req.screenshot_path.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { online_dict::lookup_online(&w) })
                .await;
            if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
                return;
            }
            cx.update(|cx| {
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
                                    &src_app,
                                    shot.as_deref(),
                                );
                                s.dict_state = LoadState::Ready(entry);
                                s.source_badge = "在线快译".to_string();
                                crate::bump_history_revision(cx);
                            }
                            Err(e) => s.dict_state = LoadState::Error(e.to_string()),
                        }
                        cx.set_global(s);
                        crate::overlay_host::refresh_overlay_bounds(cx);
                    }
                }
            });
        })
        .detach();
    }

    if cfg.ai_enabled {
        dispatch_ai_explain(
            cx,
            seq,
            cfg,
            req.word,
            req.context_paragraph,
            req.screenshot_b64,
        );
    }
}

pub(crate) fn dispatch_ai_explain(
    cx: &mut App,
    seq: u64,
    cfg: ScreenTranslateConfig,
    word: String,
    context_paragraph: String,
    screenshot_b64: Option<String>,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = cx
            .background_executor()
            .spawn(async move {
                ai_client::request_context_explain(
                    &cfg,
                    &word,
                    &context_paragraph,
                    screenshot_b64.as_deref(),
                )
            })
            .await;
        if LOOKUP_SEQ.load(Ordering::Acquire) != seq {
            return;
        }
        cx.update(|cx| {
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
                    crate::overlay_host::refresh_overlay_bounds(cx);
                }
            }
        });
    })
    .detach();
}

use crate::config::ScreenTranslateConfig;
use crate::highlight::HighlightOverlay;
use crate::overlay::{LookupOverlay, LookupOverlaySnapshot};
use crate::overlay_guard::OverlayDismissGuard;
use crate::overlay_layout::{compute_overlay_placement, estimate_overlay_height};
use gpui::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use widget_core::Rect;

pub(crate) struct ActiveOverlayHandle(pub Option<AnyWindowHandle>);
impl Global for ActiveOverlayHandle {}

pub(crate) struct ActiveHighlightHandle(pub Option<AnyWindowHandle>);
impl Global for ActiveHighlightHandle {}

fn dismiss_guard_slot() -> &'static Mutex<Option<OverlayDismissGuard>> {
    static SLOT: OnceLock<Mutex<Option<OverlayDismissGuard>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

pub(crate) fn overlay_pin_flag() -> &'static Arc<AtomicBool> {
    static FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    FLAG.get_or_init(|| Arc::new(AtomicBool::new(false)))
}

fn find_monitor_work_and_scale(anchor: Rect) -> (Rect, f32) {
    let monitors = widget_core::enumerate_monitors();
    let mon = monitors
        .iter()
        .find(|m| {
            anchor.left >= m.rc_monitor.left
                && anchor.left < m.rc_monitor.right
                && anchor.top >= m.rc_monitor.top
                && anchor.top < m.rc_monitor.bottom
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first());
    match mon {
        Some(m) => (m.rc_work, m.scale_factor.max(1.0)),
        None => (
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            1.0,
        ),
    }
}

fn restart_dismiss_guard(cx: &mut App, phys_rect: Rect, cfg: &ScreenTranslateConfig) {
    let tx = crate::ensure_event_loop(cx);
    let guard = OverlayDismissGuard::start(
        phys_rect,
        Arc::clone(overlay_pin_flag()),
        cfg.auto_close_on_leave,
        cfg.auto_close_delay_ms,
        move || {
            let _ = tx.send(crate::BgEvent::DismissOverlay);
        },
    );
    if let Ok(mut g) = dismiss_guard_slot().lock() {
        *g = Some(guard);
    }
}

pub fn close_active_overlay(cx: &mut App) {
    if let Ok(mut g) = dismiss_guard_slot().lock() {
        let _ = g.take();
    }
    overlay_pin_flag().store(false, Ordering::Release);
    if let Some(mut s) = cx.try_global::<LookupOverlaySnapshot>().cloned() {
        s.visible = false;
        cx.set_global(s);
    }
    if let Some(handle) = cx.try_global::<ActiveOverlayHandle>().and_then(|h| h.0) {
        let _ = handle.update(cx, |_, win, _| win.remove_window());
    }
    cx.set_global(ActiveOverlayHandle(None));
    if let Some(hl) = cx.try_global::<ActiveHighlightHandle>().and_then(|h| h.0) {
        let _ = hl.update(cx, |_, win, _| win.remove_window());
    }
    cx.set_global(ActiveHighlightHandle(None));
    cx.defer(|_| widget_core::trim_process_memory());
}

fn open_target_highlight(cx: &mut App, anchor: Rect, scale: f32, word: String, bg_color: Rgba) {
    let pad_x = (4.0 * scale).round() as i32;
    let pad_y = (3.0 * scale).round() as i32;
    let x = anchor.left - pad_x;
    let y = anchor.top - pad_y;
    let w = (anchor.right - anchor.left + pad_x * 2).max((20.0 * scale).round() as i32);
    let h = (anchor.bottom - anchor.top + pad_y * 2).max((18.0 * scale).round() as i32);
    let logical_w = w as f32 / scale;
    let logical_h = h as f32 / scale;
    let font_size =
        (((anchor.bottom - anchor.top).max(12) as f32) / scale * 0.70).clamp(10.5, 24.0);
    let options = WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        focus: false,
        show: true,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(px(x as f32 / scale), px(y as f32 / scale)),
            size(px(logical_w), px(logical_h)),
        ))),
        ..Default::default()
    };
    if let Ok(win) = cx.open_window(options, |window, cx| {
        let view = cx.new(|_| {
            HighlightOverlay::new(
                (x, y, w, h),
                (logical_w, logical_h),
                word,
                bg_color,
                font_size,
            )
        });
        cx.new(|cx| gpui_component::Root::new(view, window, cx))
    }) {
        cx.set_global(ActiveHighlightHandle(Some(win.into())));
    }
}

/// 切换候选短语时仅重建高亮层到新目标框，不关闭主查词浮层以免闪烁
pub(crate) fn update_highlight_only(cx: &mut App, anchor: Rect, word: String) {
    if let Some(hl) = cx.try_global::<ActiveHighlightHandle>().and_then(|h| h.0) {
        let _ = hl.update(cx, |_, win, _| win.remove_window());
    }
    cx.set_global(ActiveHighlightHandle(None));
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let (_, scale) = find_monitor_work_and_scale(anchor);
    open_target_highlight(cx, anchor, scale, word, cfg.highlight_rgba());
}

/// 异步词典或 AI 返回后重新估算高度并原地平滑调整浮层坐标
pub(crate) fn refresh_overlay_bounds(cx: &mut App) {
    let Some(mut snap) = cx.try_global::<LookupOverlaySnapshot>().cloned() else {
        return;
    };
    if !snap.visible {
        return;
    }
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let anchor = snap.anchor_phys_rect.unwrap_or(Rect {
        left: 600,
        top: 400,
        right: 680,
        bottom: 424,
    });
    let (work_area, scale) = find_monitor_work_and_scale(anchor);
    let max_w = snap.max_width.clamp(260.0, 500.0);
    let est_h = estimate_overlay_height(&snap);
    let phys_w = (max_w * scale).round() as i32;
    let phys_h = (est_h * scale).round() as i32;
    let placement = compute_overlay_placement(
        anchor,
        phys_w,
        phys_h,
        work_area,
        scale,
        &cfg.popup_position,
    );

    snap.placed_above = placement.placed_above;
    snap.pointer_offset_x = placement.pointer_offset_x;
    snap.desired_phys_rect = Some((placement.x, placement.y, phys_w, phys_h));
    snap.desired_logical_size = Some((max_w, est_h));
    cx.set_global(snap);

    restart_dismiss_guard(
        cx,
        Rect {
            left: placement.x,
            top: placement.y,
            right: placement.x + phys_w,
            bottom: placement.y + phys_h,
        },
        &cfg,
    );
    cx.refresh_windows();
}

pub(crate) fn open_or_refresh_overlay(cx: &mut App, mut snapshot: LookupOverlaySnapshot) {
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let max_w = snapshot.max_width.clamp(260.0, 500.0);
    snapshot.max_width = max_w;
    snapshot.font_scale = cfg.popup_font_scale();
    let est_h = estimate_overlay_height(&snapshot);
    let anchor = snapshot.anchor_phys_rect.unwrap_or(Rect {
        left: 600,
        top: 400,
        right: 680,
        bottom: 424,
    });
    let (work_area, scale) = find_monitor_work_and_scale(anchor);
    let phys_w = (max_w * scale).round() as i32;
    let phys_h = (est_h * scale).round() as i32;
    let placement = compute_overlay_placement(
        anchor,
        phys_w,
        phys_h,
        work_area,
        scale,
        &cfg.popup_position,
    );

    snapshot.placed_above = placement.placed_above;
    snapshot.pointer_offset_x = placement.pointer_offset_x;
    snapshot.desired_phys_rect = Some((placement.x, placement.y, phys_w, phys_h));
    snapshot.desired_logical_size = Some((max_w, est_h));

    close_active_overlay(cx);
    let show_highlight = snapshot.highlight_target && snapshot.status_notice.is_none();
    let highlight_bg = cfg.highlight_rgba();
    let highlight_word = snapshot.word.clone();
    overlay_pin_flag().store(snapshot.pinned, Ordering::Release);
    cx.set_global(snapshot);

    if show_highlight {
        open_target_highlight(cx, anchor, scale, highlight_word, highlight_bg);
    }

    let options = WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        focus: false,
        show: true,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(
                px(placement.x as f32 / scale),
                px(placement.y as f32 / scale),
            ),
            size(px(max_w), px(est_h)),
        ))),
        ..Default::default()
    };

    if let Ok(win) = cx.open_window(options, |window, cx| {
        let overlay =
            cx.new(|cx| LookupOverlay::new((placement.x, placement.y, phys_w, phys_h), cx));
        cx.new(|cx| gpui_component::Root::new(overlay, window, cx))
    }) {
        cx.set_global(ActiveOverlayHandle(Some(win.into())));
        restart_dismiss_guard(
            cx,
            Rect {
                left: placement.x,
                top: placement.y,
                right: placement.x + phys_w,
                bottom: placement.y + phys_h,
            },
            &cfg,
        );
    }
}

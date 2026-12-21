mod ai_client;
mod capture;
mod config;
mod dict;
mod highlight;
mod history;
mod hotkey;
mod lookup;
mod ocr;
#[cfg(test)]
mod ocr_tests;
mod online_dict;
mod overlay;
mod overlay_body;
mod overlay_guard;
mod overlay_layout;
mod overlay_win32;
mod settings_view;
mod settings_view_widgets;
mod tts;
mod types;
mod view;
mod view_item;

use config::{ScreenTranslateConfig, PLUGIN_ID};
use gpui::*;
use highlight::HighlightOverlay;
use hotkey::HotkeyHandle;
pub use lookup::{retry_ai_lookup, trigger_manual_lookup};
use overlay::{LookupOverlay, LookupOverlaySnapshot};
use overlay_guard::OverlayDismissGuard;
use overlay_layout::compute_overlay_position;
use settings_view::TranslateSettingsView;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use view::{HistoryRevision, TranslateWidget};
use widget_core::{Plugin, Rect};

static PLUGIN_LOADED: AtomicBool = AtomicBool::new(false);
static WIDGET_VISIBLE: AtomicBool = AtomicBool::new(false);

enum BgEvent {
    Hotkey,
    DismissOverlay,
    WidgetDropped,
}

fn event_tx_slot() -> &'static Mutex<Option<mpsc::Sender<BgEvent>>> {
    static SLOT: OnceLock<Mutex<Option<mpsc::Sender<BgEvent>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn hotkey_slot() -> &'static Mutex<Option<HotkeyHandle>> {
    static SLOT: OnceLock<Mutex<Option<HotkeyHandle>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn dismiss_guard_slot() -> &'static Mutex<Option<OverlayDismissGuard>> {
    static SLOT: OnceLock<Mutex<Option<OverlayDismissGuard>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn overlay_pin_flag() -> &'static Arc<AtomicBool> {
    static FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    FLAG.get_or_init(|| Arc::new(AtomicBool::new(false)))
}

struct ActiveOverlayHandle(Option<AnyWindowHandle>);
impl Global for ActiveOverlayHandle {}

struct ActiveHighlightHandle(Option<AnyWindowHandle>);
impl Global for ActiveHighlightHandle {}

pub fn bump_history_revision(cx: &mut App) {
    let next = cx.try_global::<HistoryRevision>().map(|r| r.0).unwrap_or(0) + 1;
    cx.set_global(HistoryRevision(next));
}

pub fn set_widget_visible(visible: bool, cx: &mut App) {
    WIDGET_VISIBLE.store(visible, Ordering::Release);
    reload_hotkey(cx);
}

pub fn notify_widget_dropped() {
    WIDGET_VISIBLE.store(false, Ordering::Release);
    if let Ok(slot) = event_tx_slot().lock() {
        if let Some(tx) = slot.as_ref() {
            let _ = tx.send(BgEvent::WidgetDropped);
        }
    }
}

pub fn toggle_overlay_pinned(cx: &mut App) {
    let next = !overlay_pin_flag().load(Ordering::Acquire);
    overlay_pin_flag().store(next, Ordering::Release);
    if let Some(mut s) = cx.try_global::<LookupOverlaySnapshot>().cloned() {
        s.pinned = next;
        cx.set_global(s);
        cx.refresh_windows();
    }
}

fn ensure_event_loop(cx: &mut App) -> mpsc::Sender<BgEvent> {
    if let Ok(slot) = event_tx_slot().lock() {
        if let Some(tx) = slot.as_ref() {
            return tx.clone();
        }
    }
    let (tx, mut rx) = mpsc::channel::<BgEvent>();
    if let Ok(mut slot) = event_tx_slot().lock() {
        *slot = Some(tx.clone());
    }
    cx.spawn(async move |cx: &mut AsyncApp| loop {
        let (rx_back, ev) = cx
            .background_executor()
            .spawn(async move {
                let ev = rx.recv().ok();
                (rx, ev)
            })
            .await;
        rx = rx_back;
        let Some(ev) = ev else {
            break;
        };
        cx.update(|cx| match ev {
            BgEvent::Hotkey if PLUGIN_LOADED.load(Ordering::Acquire) => {
                lookup::trigger_screen_lookup(cx)
            }
            BgEvent::Hotkey => {}
            BgEvent::DismissOverlay => close_active_overlay(cx),
            BgEvent::WidgetDropped => reload_hotkey(cx),
        });
    })
    .detach();
    tx
}

pub fn reload_hotkey(cx: &mut App) {
    if let Ok(mut slot) = hotkey_slot().lock() {
        if let Some(h) = slot.take() {
            h.stop();
        }
    }
    if !PLUGIN_LOADED.load(Ordering::Acquire) {
        return;
    }
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let visible = WIDGET_VISIBLE.load(Ordering::Acquire);
    if !cfg.hotkey_enabled || (!visible && !cfg.keep_hotkey_when_hidden) {
        return;
    }
    let tx = ensure_event_loop(cx);
    let (mods, vk) = cfg.parse_win32_hotkey();
    match HotkeyHandle::spawn(mods, vk, move || {
        let _ = tx.send(BgEvent::Hotkey);
    }) {
        Ok(handle) => {
            if let Ok(mut slot) = hotkey_slot().lock() {
                *slot = Some(handle);
            }
        }
        Err(e) => eprintln!("[screen_translate] {e}"),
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

fn open_target_highlight(cx: &mut App, anchor: Rect, scale: f32) {
    let pad = (3.0 * scale).round() as i32;
    let x = anchor.left - pad;
    let y = anchor.top - pad;
    let w = (anchor.right - anchor.left + pad * 2).max(16);
    let h = (anchor.bottom - anchor.top + pad * 2).max(14);
    let options = WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        focus: false,
        show: true,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(px(x as f32 / scale), px(y as f32 / scale)),
            size(px(w as f32 / scale), px(h as f32 / scale)),
        ))),
        ..Default::default()
    };
    if let Ok(win) = cx.open_window(options, |window, cx| {
        let view = cx.new(|_| HighlightOverlay::new((x, y, w, h)));
        cx.new(|cx| gpui_component::Root::new(view, window, cx))
    }) {
        cx.set_global(ActiveHighlightHandle(Some(win.into())));
    }
}

pub(crate) fn open_or_refresh_overlay(cx: &mut App, snapshot: LookupOverlaySnapshot) {
    let cfg = ScreenTranslateConfig::load_from_app(cx);
    let max_w = snapshot.max_width.clamp(260.0, 480.0);
    let est_h = if snapshot.status_notice.is_some() {
        54.0_f32
    } else {
        196.0_f32
    };
    let anchor = snapshot.anchor_phys_rect.unwrap_or(Rect {
        left: 600,
        top: 400,
        right: 680,
        bottom: 424,
    });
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
    let (work_area, scale) = match mon {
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
    };
    let phys_w = (max_w * scale).round() as i32;
    let phys_h = (est_h * scale).round() as i32;
    let (px_x, px_y) = compute_overlay_position(anchor, phys_w, phys_h, work_area, scale);

    close_active_overlay(cx);
    let show_highlight = snapshot.highlight_target && snapshot.status_notice.is_none();
    overlay_pin_flag().store(snapshot.pinned, Ordering::Release);
    cx.set_global(snapshot);

    if show_highlight {
        open_target_highlight(cx, anchor, scale);
    }

    let options = WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        focus: false,
        show: true,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(px(px_x as f32 / scale), px(px_y as f32 / scale)),
            size(px(max_w), px(est_h)),
        ))),
        ..Default::default()
    };

    if let Ok(win) = cx.open_window(options, |window, cx| {
        let overlay = cx.new(|cx| LookupOverlay::new((px_x, px_y, phys_w, phys_h), cx));
        cx.new(|cx| gpui_component::Root::new(overlay, window, cx))
    }) {
        cx.set_global(ActiveOverlayHandle(Some(win.into())));
        let tx = ensure_event_loop(cx);
        let guard = OverlayDismissGuard::start(
            Rect {
                left: px_x,
                top: px_y,
                right: px_x + phys_w,
                bottom: px_y + phys_h,
            },
            Arc::clone(overlay_pin_flag()),
            cfg.auto_close_on_leave,
            cfg.auto_close_delay_ms,
            move || {
                let _ = tx.send(BgEvent::DismissOverlay);
            },
        );
        if let Ok(mut g) = dismiss_guard_slot().lock() {
            *g = Some(guard);
        }
    }
}

pub struct ScreenTranslatePlugin;

impl Plugin for ScreenTranslatePlugin {
    fn id(&self) -> &'static str {
        PLUGIN_ID
    }
    fn name(&self) -> &'static str {
        "屏幕查词"
    }
    fn description(&self) -> &'static str {
        "全局热键触发光标 2x 高清 OCR 与离线/在线/AI 语境查词，支持发音与生词收藏。"
    }
    fn icon(&self) -> gpui_component::IconName {
        gpui_component::IconName::Search
    }
    fn estimated_memory(&self) -> usize {
        2 * 1024 * 1024
    }
    fn on_load(&self, cx: &mut App) {
        PLUGIN_LOADED.store(true, Ordering::Release);
        cx.set_global(LookupOverlaySnapshot::default());
        cx.set_global(HistoryRevision(0));
        cx.set_global(ActiveOverlayHandle(None));
        cx.set_global(ActiveHighlightHandle(None));
        reload_hotkey(cx);
    }
    fn spawn_window(&self, cx: &mut App) -> AnyWindowHandle {
        let options = widget_core::default_widget_window_options_blurred(
            cx,
            PLUGIN_ID,
            (1180.0, 260.0, 300.0, 240.0),
        );
        cx.open_window(options, |window, cx| {
            let content = cx.new(|cx| TranslateWidget::new(window, cx));
            let widget_window = cx.new(|_| widget_core::WidgetWindow::new(content));
            cx.new(|cx| gpui_component::Root::new(widget_window, window, cx))
        })
        .unwrap()
        .into()
    }
    fn on_unload(&self, cx: &mut App) {
        PLUGIN_LOADED.store(false, Ordering::Release);
        WIDGET_VISIBLE.store(false, Ordering::Release);
        if let Ok(mut slot) = hotkey_slot().lock() {
            if let Some(h) = slot.take() {
                h.stop();
            }
        }
        if let Ok(mut slot) = event_tx_slot().lock() {
            let _ = slot.take();
        }
        close_active_overlay(cx);
        cx.set_global(LookupOverlaySnapshot::default());
        widget_core::trim_process_memory();
    }
    fn build_settings_window(&self, cx: &mut App) {
        let options = widget_core::default_settings_window_options(cx, (460.0, 660.0));
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| TranslateSettingsView::new(window, cx));
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        })
        .unwrap();
    }
    fn has_settings(&self) -> bool {
        true
    }
}

pub fn create_plugin() -> std::sync::Arc<dyn Plugin> {
    std::sync::Arc::new(ScreenTranslatePlugin)
}

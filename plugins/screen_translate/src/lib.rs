mod ai_client;
mod ai_vision;
mod capture;
mod config;
mod dict;
mod dict_installer;
mod export;
mod highlight;
mod history;
mod hotkey;
mod lookup;
mod lookup_pipeline;
mod ocr;
mod ocr_assets;
mod ocr_paddle;
mod ocr_paddle_post;
#[cfg(test)]
mod ocr_tests;
mod ocr_uia;
mod online_dict;
mod overlay;
mod overlay_body;
mod overlay_guard;
mod overlay_header;
mod overlay_host;
mod overlay_layout;
mod overlay_win32;
mod settings_data_section;
mod settings_ocr_section;
mod settings_view;
mod settings_view_actions;
mod settings_view_widgets;
mod term_candidates;
mod tts;
mod types;
mod view;
mod view_item;

use config::{ScreenTranslateConfig, PLUGIN_ID};
use gpui::*;
use hotkey::HotkeyHandle;
pub use lookup::{retry_ai_lookup, trigger_manual_lookup};
use overlay::LookupOverlaySnapshot;
pub use overlay_host::close_active_overlay;
use overlay_host::{overlay_pin_flag, ActiveHighlightHandle, ActiveOverlayHandle};
use settings_view::TranslateSettingsView;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use view::{HistoryRevision, TranslateWidget};
use widget_core::Plugin;

static PLUGIN_LOADED: AtomicBool = AtomicBool::new(false);
static WIDGET_VISIBLE: AtomicBool = AtomicBool::new(false);

pub(crate) enum BgEvent {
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

pub(crate) fn ensure_event_loop(cx: &mut App) -> mpsc::Sender<BgEvent> {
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

pub struct ScreenTranslatePlugin;

impl Plugin for ScreenTranslatePlugin {
    fn id(&self) -> &'static str {
        PLUGIN_ID
    }
    fn name(&self) -> &'static str {
        "屏幕查词"
    }
    fn description(&self) -> &'static str {
        "全局热键指词查词：支持 WinRT / PaddleOCR / AI 视觉多引擎切换、UIA 优先取词、离线词典与 Anki 导出。"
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
        ocr_paddle::release_paddle_sessions();
        close_active_overlay(cx);
        cx.set_global(LookupOverlaySnapshot::default());
        widget_core::trim_process_memory();
    }
    fn build_settings_view(&self, window: &mut Window, cx: &mut App) -> Option<AnyView> {
        let view = cx.new(|cx| TranslateSettingsView::new(window, cx));
        Some(view.into())
    }
    fn has_settings(&self) -> bool {
        true
    }
}

pub fn create_plugin() -> std::sync::Arc<dyn Plugin> {
    std::sync::Arc::new(ScreenTranslatePlugin)
}

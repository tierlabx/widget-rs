mod signal;

pub use signal::wake_tray_loop;

use crate::config::store::Store;
use crate::plugin::manager::PluginManager;
use crate::window::manager::WindowManager;
use gpui::*;
use signal::{get_or_init_tray_signal, WaitSignalOrTimer};
use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use tray_icon::menu::MenuEvent;
use tray_icon::TrayIconEvent;

pub fn spawn_hwnd_polling_task(cx: &mut App, store: Arc<Store>) {
    let store_for_hwnd = store;
    cx.spawn(async move |cx| {
        let mut id_hwnd: Vec<(String, isize)> = Vec::new();
        let mut captured_main_hwnd = 0isize;
        let need_main_hwnd = cx.update(|cx| {
            cx.try_global::<WindowManager>()
                .is_some_and(|wm| wm.main_window.is_some())
        });

        for attempt in 0..120 {
            if attempt > 0 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(30))
                    .await;
            }

            // 1. 仅当启动阶段创建了主窗口且 HWND 尚未记录时才提取
            if need_main_hwnd && captured_main_hwnd == 0 {
                captured_main_hwnd = cx.update(|cx| {
                    let wm_hwnd = cx
                        .try_global::<WindowManager>()
                        .map(|wm| wm.main_hwnd)
                        .unwrap_or(0);
                    if wm_hwnd != 0 {
                        return wm_hwnd;
                    }
                    let main_handle = cx
                        .try_global::<WindowManager>()
                        .and_then(|wm| wm.main_window);
                    if let Some(h) = main_handle {
                        let extracted = h
                            .update(cx, |_, win, _| {
                                use raw_window_handle::HasWindowHandle;
                                if let Ok(wh) = win.window_handle() {
                                    if let raw_window_handle::RawWindowHandle::Win32(h) =
                                        wh.as_raw()
                                    {
                                        return h.hwnd.get();
                                    }
                                }
                                0isize
                            })
                            .unwrap_or(0);
                        if extracted != 0 {
                            println!("[main] 主窗口 HWND = {}", extracted);
                            cx.update_global::<WindowManager, _>(|wm, _| {
                                wm.main_hwnd = extracted;
                            });
                        }
                        extracted
                    } else {
                        0isize
                    }
                });
            }

            // 2. 尝试提取所有尚未绑定 HWND 的插件窗口句柄
            let plugin_handles: Vec<(String, AnyWindowHandle)> = cx
                .update_global::<WindowManager, _>(|wm, _| {
                    wm.widget_windows
                        .iter()
                        .filter(|(_, (_, hwnd, _))| *hwnd == 0)
                        .map(|(id, (h, _, _))| (id.to_string(), *h))
                        .collect::<Vec<_>>()
                });

            let mut all_ready = !need_main_hwnd || captured_main_hwnd != 0;
            id_hwnd.clear();

            for (id, h) in &plugin_handles {
                let hwnd = cx.update(|cx| {
                    h.update(cx, |_, win, _| {
                        use raw_window_handle::HasWindowHandle;
                        if let Ok(wh) = win.window_handle() {
                            if let raw_window_handle::RawWindowHandle::Win32(h) = wh.as_raw() {
                                return h.hwnd.get();
                            }
                        }
                        0isize
                    })
                    .unwrap_or(0)
                });
                if hwnd == 0 {
                    all_ready = false;
                } else {
                    id_hwnd.push((id.clone(), hwnd));
                }
            }

            if all_ready {
                break;
            }
        }

        for (id, hwnd) in &id_hwnd {
            println!("[main] 插件 {} HWND = {}", id, hwnd);
        }

        cx.update_global::<WindowManager, _>(|wm, cx| {
            let config = cx.try_global::<widget_core::AppConfig>().cloned();
            for (id, hwnd) in &id_hwnd {
                let Some(e) = wm.widget_windows.get_mut(id.as_str()) else {
                    continue;
                };
                if e.1 != 0 {
                    continue;
                }
                e.1 = *hwnd;
                widget_core::register_plugin_hwnd(id, *hwnd);
                let owner_hwnd = crate::window::platform::windows::apply_plugin_window_styles(
                    *hwnd,
                    id.as_str(),
                    config.as_ref(),
                );
                if let Some(ref cfg) = config {
                    let skins = widget_core::theme::all_skins();
                    let ov = cfg
                        .plugins
                        .get(id.as_str())
                        .and_then(|p| p.theme_override.as_ref());
                    let surface =
                        widget_core::theme::resolve_plugin_surface_mode(&cfg.theme, &skins, ov);
                    widget_core::theme::apply_window_surface_mode(
                        *hwnd,
                        surface,
                        cfg.theme.blur_enabled,
                    );
                }
                if let Some(e) = wm.widget_windows.get_mut(id.as_str()) {
                    e.2 = owner_hwnd;
                }

                if let Some((px, py, pw, ph)) =
                    widget_core::get_saved_physical_bounds(cx, id.as_str())
                {
                    let curr_pos = crate::window::platform::windows::get_hwnd_physical_rect(*hwnd);
                    let need_fix = if let Some((cx_, cy_, cw_, ch_)) = curr_pos {
                        let is_exact = cx_ == px && cy_ == py && cw_ == pw && ch_ == ph;
                        println!(
                            "[main] {} 初始位置 ({},{}) {}x{} → 目标 ({},{}) {}x{}{}",
                            id,
                            cx_,
                            cy_,
                            cw_,
                            ch_,
                            px,
                            py,
                            pw,
                            ph,
                            if is_exact {
                                " [无需修正]"
                            } else {
                                " [修正中]"
                            }
                        );
                        !is_exact
                    } else {
                        true
                    };

                    if need_fix {
                        unsafe {
                            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                                *hwnd as _,
                                std::ptr::null_mut(),
                                px,
                                py,
                                pw,
                                ph,
                                windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                                    | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                            );
                        }
                    }
                }

                if let Some(cfg) = &config {
                    if let Some(p_cfg) = cfg.plugins.get(id.as_str()) {
                        if !p_cfg.enabled {
                            crate::window::platform::windows::show_plugin_window(*hwnd, false);
                        }
                    }
                }
            }
        });

        let _ = store_for_hwnd;

        // 所有初始窗口就绪后等待稳态，主动释放启动峰值阶段缓存的闲置堆内存页
        cx.background_executor()
            .timer(std::time::Duration::from_millis(1500))
            .await;
        widget_core::trim_process_memory();
    })
    .detach();
}

pub fn spawn_tray_polling_task(
    cx: &mut App,
    tray_handles: Option<crate::tray::TrayHandles>,
    store: Arc<Store>,
) {
    let Some(tray_handles) = tray_handles else {
        eprintln!("[tray] 未初始化托盘或托盘不可用，跳过托盘事件轮询");
        return;
    };
    let store_for_tray = store;
    let signal = get_or_init_tray_signal();
    let menu_queue: Arc<Mutex<VecDeque<MenuEvent>>> = Arc::new(Mutex::new(VecDeque::new()));
    let tray_queue: Arc<Mutex<VecDeque<TrayIconEvent>>> = Arc::new(Mutex::new(VecDeque::new()));

    {
        let q = Arc::clone(&menu_queue);
        let sig = Arc::clone(&signal);
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            if let Ok(mut guard) = q.lock() {
                guard.push_back(event);
            }
            sig.notify();
        })));
    }
    {
        let q = Arc::clone(&tray_queue);
        let sig = Arc::clone(&signal);
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let Ok(mut guard) = q.lock() {
                guard.push_back(event);
            }
            sig.notify();
        }));
    }

    cx.spawn(async move |cx| {
        let _tray = tray_handles.tray_icon;
        let toggle_item = tray_handles.toggle_item;
        let toggle_id = tray_handles.toggle_id;
        let quit_id = tray_handles.quit_id;

        let initial_visible = cx.update(|cx| {
            cx.try_global::<WindowManager>()
                .is_some_and(|wm| wm.is_visible)
        });

        let mut last_click_time = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_secs(10))
            .unwrap_or_else(std::time::Instant::now);
        let mut last_visible = initial_visible;
        let mut last_idle_trim = std::time::Instant::now();

        loop {
            // 1. 处理右键菜单事件（由 event handler 瞬时唤醒）
            while let Some(event) = menu_queue.lock().ok().and_then(|mut q| q.pop_front()) {
                if event.id == toggle_id {
                    let next_visible = toggle_main_panel(cx);
                    last_visible = next_visible;
                    toggle_item.set_text(if next_visible {
                        "隐藏控制面板"
                    } else {
                        "显示控制面板"
                    });
                } else if event.id == quit_id {
                    MenuEvent::set_event_handler(None);
                    TrayIconEvent::set_event_handler::<fn(TrayIconEvent)>(None);
                    let store_quit = Arc::clone(&store_for_tray);
                    cx.update_global::<WindowManager, _>(|wm, cx| {
                        wm.save_all_plugin_bounds(cx, &store_quit);
                    });
                    cx.update(|cx| {
                        if let Some(pm) = cx.try_global::<PluginManager>() {
                            let plugins = pm.get_plugins().to_vec();
                            for plugin in plugins {
                                plugin.on_unload(cx);
                            }
                        }
                    });
                    drop(_tray);
                    cx.update(|cx| cx.quit());
                    return;
                }
            }

            // 2. 处理托盘图标点击事件（支持左键单击/双击切换）
            while let Some(tray_event) = tray_queue.lock().ok().and_then(|mut q| q.pop_front()) {
                if let TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } = tray_event
                {
                    let now = std::time::Instant::now();
                    if now.duration_since(last_click_time) > std::time::Duration::from_millis(250) {
                        last_click_time = now;
                        let next_visible = toggle_main_panel(cx);
                        last_visible = next_visible;
                        toggle_item.set_text(if next_visible {
                            "隐藏控制面板"
                        } else {
                            "显示控制面板"
                        });
                    }
                }
            }

            // 3. 低频兜底检测主窗口实际状态并同步菜单文字与全局状态（含外部销毁兜底）
            let (main_hwnd, is_wm_visible) =
                cx.update_global::<WindowManager, _>(|wm, _| (wm.main_hwnd, wm.is_visible));

            if main_hwnd != 0 {
                let is_valid = unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(main_hwnd as _) != 0
                };
                if !is_valid {
                    cx.update_global::<WindowManager, _>(|wm, _| {
                        wm.main_window = None;
                        wm.main_hwnd = 0;
                        wm.is_visible = false;
                    });
                    cx.update_global::<widget_core::UIState, _>(|s, _| {
                        s.is_visible = false;
                    });
                    cx.update(widget_ui::release_idle_ui_caches);
                    last_visible = false;
                    toggle_item.set_text("显示控制面板");
                    widget_core::trim_process_memory();
                    last_idle_trim = std::time::Instant::now();
                } else {
                    let actual_visible = unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(main_hwnd as _)
                            != 0
                            && windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(main_hwnd as _)
                                == 0
                    };
                    if actual_visible != last_visible || actual_visible != is_wm_visible {
                        last_visible = actual_visible;
                        cx.update_global::<widget_core::UIState, _>(|s, _| {
                            s.is_visible = actual_visible;
                        });
                        cx.update_global::<WindowManager, _>(|wm, _| {
                            wm.is_visible = actual_visible;
                        });
                        toggle_item.set_text(if actual_visible {
                            "隐藏控制面板"
                        } else {
                            "显示控制面板"
                        });
                    }
                }
            } else if last_visible || is_wm_visible {
                last_visible = false;
                cx.update_global::<WindowManager, _>(|wm, _| {
                    wm.is_visible = false;
                });
                cx.update_global::<widget_core::UIState, _>(|s, _| {
                    s.is_visible = false;
                });
                toggle_item.set_text("显示控制面板");
            }

            // 4. 检测显示器配置变更（WM_DISPLAYCHANGE），触发自愈归位
            if widget_core::DISPLAY_CHANGED.swap(false, std::sync::atomic::Ordering::AcqRel) {
                println!("[lifecycle] 检测到 WM_DISPLAYCHANGE，触发插件位置自愈检查...");
                cx.update_global::<WindowManager, _>(|wm, cx| {
                    wm.reposition_all_to_valid_screens(cx);
                });
                cx.update(|cx| cx.refresh_windows());
            }

            // 5. 日常无主窗口常驻时，低频定期做一次轻量堆页回收
            if main_hwnd == 0 && last_idle_trim.elapsed() >= std::time::Duration::from_secs(60) {
                widget_core::trim_process_memory();
                last_idle_trim = std::time::Instant::now();
            }

            // 事件驱动瞬时唤醒 + 自适应空闲兜底（主窗打开 1500ms / 日常托盘常驻 15000ms）
            let fallback_ms = if main_hwnd != 0 { 1500 } else { 15_000 };
            let mut timer = cx
                .background_executor()
                .timer(std::time::Duration::from_millis(fallback_ms));
            WaitSignalOrTimer {
                signal: &signal,
                timer: Pin::new(&mut timer),
            }
            .await;
        }
    })
    .detach();
}

/// 辅助函数：切换主控制面板窗口显示/隐藏状态（按需创建，关闭即真销毁）
fn toggle_main_panel(cx: &AsyncApp) -> bool {
    let next_visible = cx.update(WindowManager::toggle_main_window);
    cx.update(|cx| cx.refresh_windows());
    next_visible
}

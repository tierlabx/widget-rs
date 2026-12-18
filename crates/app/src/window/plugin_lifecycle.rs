use crate::plugin::manager::PluginManager;
use crate::window::manager::WindowManager;
use gpui::*;
use std::sync::Arc;

/// 延迟触发进程堆内存归还（等待 GPUI 窗口与 D3D11 资源彻底释放）
fn schedule_memory_trim(cx: &App, delay_ms: u64) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(delay_ms))
            .await;
        let _ = cx;
        widget_core::trim_process_memory();
    })
    .detach();
}

/// 按需创建插件窗口、绑定 Win32 桌面宿主并恢复已保存的物理位置
pub fn spawn_plugin_window_and_bind(cx: &mut App, plugin: Arc<dyn widget_core::Plugin>) {
    let plugin_id = plugin.id().to_string();

    // 若窗口已存在则确保可见，避免重复创建窗口
    let existing_hwnd = cx
        .try_global::<WindowManager>()
        .and_then(|wm| wm.widget_windows.get(&plugin_id))
        .map(|(_, hwnd, _)| *hwnd);
    if let Some(hwnd) = existing_hwnd {
        if hwnd != 0 {
            crate::window::platform::windows::show_plugin_window(hwnd, true);
        }
        return;
    }

    let handle = plugin.spawn_window(cx);
    cx.update_global::<WindowManager, _>(|wm, _| {
        wm.register_widget_window(&plugin_id, handle);
    });

    cx.spawn(async move |cx| {
        let mut hwnd = 0;
        for attempt in 0..120 {
            if attempt > 0 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(30))
                    .await;
            }
            let poll_res = cx.update(|cx| {
                let entry = cx
                    .try_global::<WindowManager>()
                    .and_then(|wm| wm.widget_windows.get(&plugin_id))
                    .copied();
                match entry {
                    Some((h, registered_hwnd, _)) if h == handle => {
                        if registered_hwnd != 0 {
                            // 已被其他任务绑定，当前轮询任务直接退出避免重复绑定
                            None
                        } else {
                            let extracted = h
                                .update(cx, |_, win, _| {
                                    use raw_window_handle::HasWindowHandle;
                                    if let Ok(wh) = win.window_handle() {
                                        if let raw_window_handle::RawWindowHandle::Win32(hw) =
                                            wh.as_raw()
                                        {
                                            return hw.hwnd.get();
                                        }
                                    }
                                    0isize
                                })
                                .unwrap_or(0);
                            Some(extracted)
                        }
                    }
                    // 窗口记录已被移除或已被新实例替换，旧异步任务立即退出
                    _ => None,
                }
            });
            match poll_res {
                None => return,
                Some(h) if h != 0 => {
                    hwnd = h;
                    break;
                }
                _ => {}
            }
        }

        if hwnd != 0 {
            cx.update(|cx| {
                let can_bind = cx
                    .try_global::<WindowManager>()
                    .and_then(|wm| wm.widget_windows.get(&plugin_id))
                    .is_some_and(|&(h, registered_hwnd, _)| h == handle && registered_hwnd == 0);
                if !can_bind {
                    return;
                }

                println!("[PluginLifecycle] 插件 {} HWND = {}", plugin_id, hwnd);
                cx.update_global::<WindowManager, _>(|wm, _| {
                    if let Some(e) = wm.widget_windows.get_mut(&plugin_id) {
                        e.1 = hwnd;
                    }
                });
                widget_core::register_plugin_hwnd(&plugin_id, hwnd);
                let config = cx.try_global::<widget_core::AppConfig>().cloned();
                let owner_hwnd = crate::window::platform::windows::apply_plugin_window_styles(
                    hwnd,
                    &plugin_id,
                    config.as_ref(),
                );
                if let Some(ref cfg) = config {
                    let skins = widget_core::theme::all_skins();
                    let ov = cfg
                        .plugins
                        .get(&plugin_id)
                        .and_then(|p| p.theme_override.as_ref());
                    let surface =
                        widget_core::theme::resolve_plugin_surface_mode(&cfg.theme, &skins, ov);
                    widget_core::theme::apply_window_surface_mode(
                        hwnd,
                        surface,
                        cfg.theme.blur_enabled,
                    );
                }
                cx.update_global::<WindowManager, _>(|wm, _| {
                    if let Some(e) = wm.widget_windows.get_mut(&plugin_id) {
                        e.2 = owner_hwnd;
                    }
                });

                if let Some((px, py, pw, ph)) =
                    widget_core::get_saved_physical_bounds(cx, &plugin_id)
                {
                    unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                            hwnd as _,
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

                schedule_memory_trim(cx, 500);
            });
        }
    })
    .detach();
}

/// 销毁插件窗口以释放 D3D11 表面与内存；隐藏时保留插件加载状态，卸载时再调用 `on_unload`
pub fn destroy_plugin_window(cx: &mut App, plugin_id: &str, unload_plugin: bool) {
    let has_window = cx
        .try_global::<WindowManager>()
        .is_some_and(|wm| wm.widget_windows.contains_key(plugin_id));

    if has_window {
        widget_core::save_bounds_now(cx);

        let (handle_opt, hwnd) = cx.update_global::<WindowManager, _>(|wm, _| {
            let entry = wm.widget_windows.get(plugin_id);
            let h = entry.map(|(handle, _, _)| *handle);
            let hwnd = entry.map(|(_, hwnd, _)| *hwnd).unwrap_or(0);
            wm.remove_widget_window(plugin_id);
            (h, hwnd)
        });

        if hwnd != 0 {
            crate::window::platform::windows::cleanup_plugin_window_styles(hwnd);
        }
        widget_core::unregister_plugin_hwnd(plugin_id);

        if let Some(handle) = handle_opt {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
        cx.refresh_windows();
    } else {
        widget_core::unregister_plugin_hwnd(plugin_id);
    }

    if unload_plugin {
        if let Some(plugin) = cx.try_global::<PluginManager>().and_then(|pm| {
            pm.get_plugins()
                .iter()
                .find(|p| p.id() == plugin_id)
                .cloned()
        }) {
            plugin.on_unload(cx);
        }
    }

    if has_window {
        schedule_memory_trim(cx, 200);
    }
}

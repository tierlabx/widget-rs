use gpui::App;
use std::collections::HashMap;

/// 显示器拓扑变化（接入/拔出外接屏、分辨率或 DPI 变更）时的自愈重排：
/// 1. 若当前显示器拓扑已有独立保存的布局快照（`monitor_layouts[topo_key]`），直接按该拓扑精准恢复；
/// 2. 否则基于已保存快照做跨 DPI 尺寸折算与工作区安全约束，避免外接屏移除后窗口变形或离屏；
/// 3. 仅更新当前拓扑快照，绝不破坏其他显示器组合（如双屏模式）的已保存布局。
pub fn reposition_all_to_valid_screens(
    widget_windows: &HashMap<String, (gpui::AnyWindowHandle, isize, isize)>,
    cx: &mut App,
) {
    let monitors = widget_core::enumerate_monitors();
    if monitors.is_empty() {
        return;
    }

    let topo_key = widget_core::monitor_topology_key(&monitors);
    let mut config = cx
        .try_global::<widget_core::AppConfig>()
        .cloned()
        .unwrap_or_default();
    let mut any_moved = false;

    for (id, (_, hwnd, _)) in widget_windows {
        if *hwnd == 0 {
            continue;
        }

        let Some((curr_x, curr_y, curr_w, curr_h)) =
            crate::window::platform::windows::get_hwnd_physical_rect(*hwnd)
        else {
            continue;
        };

        // 1. 优先查当前显示器拓扑的专属历史快照；没有则回退全局插件配置并做跨 DPI 尺寸纠偏
        let (target_monitor, nx, ny, nw, nh) = if let Some(saved_snap) = config
            .monitor_layouts
            .get(&topo_key)
            .and_then(|m| m.get(id.as_str()))
            .cloned()
        {
            let Some(m) = widget_core::find_best_monitor(
                &monitors,
                saved_snap.phys_x,
                saved_snap.phys_y,
                saved_snap.phys_w,
                saved_snap.phys_h,
            ) else {
                continue;
            };
            let (x, y, w, h) = if saved_snap.phys_w > 0 && saved_snap.phys_h > 0 {
                widget_core::clamp_to_work_area(
                    m,
                    saved_snap.phys_x,
                    saved_snap.phys_y,
                    saved_snap.phys_w,
                    saved_snap.phys_h,
                )
            } else {
                widget_core::adapt_bounds_for_monitor(&saved_snap, m)
            };
            (m, x, y, w, h)
        } else if let Some(p) = config.plugins.get(id.as_str()) {
            let snap = widget_core::WidgetBoundsSnapshot::from(p);
            let Some(m) = widget_core::find_best_monitor(
                &monitors,
                if snap.phys_w > 0 { snap.phys_x } else { curr_x },
                if snap.phys_h > 0 { snap.phys_y } else { curr_y },
                if snap.phys_w > 0 { snap.phys_w } else { curr_w },
                if snap.phys_h > 0 { snap.phys_h } else { curr_h },
            ) else {
                continue;
            };
            let (x, y, w, h) = widget_core::adapt_bounds_for_monitor(&snap, m);
            (m, x, y, w, h)
        } else {
            let Some(m) = widget_core::find_best_monitor(&monitors, curr_x, curr_y, curr_w, curr_h)
            else {
                continue;
            };
            let (x, y, w, h) = widget_core::clamp_to_work_area(m, curr_x, curr_y, curr_w, curr_h);
            (m, x, y, w, h)
        };

        if nx == curr_x && ny == curr_y && nw == curr_w && nh == curr_h {
            continue;
        }

        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                *hwnd as _,
                std::ptr::null_mut(),
                nx,
                ny,
                nw,
                nh,
                windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
            );
        }

        let scale = if target_monitor.scale_factor > 0.1 {
            target_monitor.scale_factor
        } else {
            1.0
        };
        let snap = widget_core::WidgetBoundsSnapshot {
            x: nx as f32 / scale,
            y: ny as f32 / scale,
            width: nw as f32 / scale,
            height: nh as f32 / scale,
            scale,
            phys_x: nx,
            phys_y: ny,
            phys_w: nw,
            phys_h: nh,
        };
        config
            .monitor_layouts
            .entry(topo_key.clone())
            .or_default()
            .insert(id.to_string(), snap);

        any_moved = true;
        println!(
            "[WindowManager] 显示器拓扑变更({})：插件 {} 已恢复/归位至 ({}, {}) {}x{} (scale={})",
            topo_key, id, nx, ny, nw, nh, scale
        );
    }

    if any_moved {
        cx.set_global(config);
        widget_core::save_config_now(cx);
    }
}

use gpui::{App, DisplayId};

use super::types::{MonitorInfo, Rect, ResolvedPluginBounds};
use super::win32::enumerate_monitors;
use crate::{AppConfig, WidgetBoundsSnapshot};

/// 生成当前显示器拓扑的稳定指纹（数量 + 排序后的位置/分辨率/DPI/主屏标记）
///
/// 用于按显示器组合（如「仅笔记本内屏」vs「笔记本 + 外接屏」）隔离保存与还原布局。
pub fn monitor_topology_key(monitors: &[MonitorInfo]) -> String {
    let mut parts: Vec<(i32, i32, i32, i32, i32, bool)> = monitors
        .iter()
        .map(|m| {
            (
                m.rc_monitor.left,
                m.rc_monitor.top,
                m.rc_monitor.width(),
                m.rc_monitor.height(),
                (m.scale_factor * 100.0).round() as i32,
                m.is_primary,
            )
        })
        .collect();
    parts.sort_unstable();

    let joined: Vec<String> = parts
        .into_iter()
        .map(|(l, t, w, h, dpi, primary)| {
            format!(
                "{},{},{}x{}@{}{}",
                l,
                t,
                w,
                h,
                dpi,
                if primary { 'P' } else { 'S' }
            )
        })
        .collect();
    format!("{}:{}", monitors.len(), joined.join("|"))
}

/// 获取主显示器信息（用于 GPUI 全局逻辑坐标基准查询）
pub fn find_primary_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

/// 根据物理矩形或中心点匹配最佳目标显示器（重叠面积最大优先）
pub fn find_best_monitor(
    monitors: &[MonitorInfo],
    px: i32,
    py: i32,
    pw: i32,
    ph: i32,
) -> Option<&MonitorInfo> {
    if monitors.is_empty() {
        return None;
    }

    let win_rect = Rect {
        left: px,
        top: py,
        right: px + pw.max(1),
        bottom: py + ph.max(1),
    };

    let mut best_m: Option<(&MonitorInfo, i64)> = None;
    for m in monitors {
        let area = m.rc_monitor.overlap_area(&win_rect);
        if area > 0 {
            if let Some((_, best_area)) = best_m {
                if area > best_area {
                    best_m = Some((m, area));
                }
            } else {
                best_m = Some((m, area));
            }
        }
    }
    if let Some((m, _)) = best_m {
        return Some(m);
    }

    let cx = px + pw / 2;
    let cy = py + ph / 2;
    if let Some(m) = monitors
        .iter()
        .find(|m| m.rc_monitor.contains_point(cx, cy))
    {
        return Some(m);
    }

    if let Some(m) = monitors
        .iter()
        .find(|m| m.rc_monitor.contains_point(px, py))
    {
        return Some(m);
    }

    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

/// 将窗口物理坐标安全约束在目标显示器的工作区内（防止超屏隐藏或无法操作）
pub fn clamp_to_work_area(
    m: &MonitorInfo,
    mut px: i32,
    mut py: i32,
    mut pw: i32,
    mut ph: i32,
) -> (i32, i32, i32, i32) {
    let max_w = m.rc_work.width();
    let max_h = m.rc_work.height();

    if pw > max_w {
        pw = max_w;
    }
    if ph > max_h {
        ph = max_h;
    }

    let min_x = m.rc_work.left;
    let max_x = (m.rc_work.right - pw).max(min_x);
    if px < min_x {
        px = min_x;
    } else if px > max_x {
        px = max_x;
    }

    let min_y = m.rc_work.top;
    let max_y = (m.rc_work.bottom - ph).max(min_y);
    if py < min_y {
        py = min_y;
    } else if py > max_y {
        py = max_y;
    }

    (px, py, pw, ph)
}

/// 将已保存的布局快照按目标显示器的 DPI 缩放比与工作区边界纠偏：
/// - 若目标屏 DPI 与保存时不同，按逻辑尺寸 × 目标 DPI 重新折算物理宽高，保证视觉大小一致；
/// - 若窗口原本位于已拔除的副屏（与目标屏无重叠），同时按 DPI 比例折算偏移并安全约束至工作区内。
pub fn adapt_bounds_for_monitor(
    snap: &WidgetBoundsSnapshot,
    target: &MonitorInfo,
) -> (i32, i32, i32, i32) {
    let saved_scale = if snap.scale > 0.1 { snap.scale } else { 1.0 };
    let target_scale = if target.scale_factor > 0.1 {
        target.scale_factor
    } else {
        1.0
    };
    let dpi_changed = (saved_scale - target_scale).abs() > 0.01;
    let ratio = target_scale / saved_scale;

    let (base_x, base_y, base_w, base_h) = if snap.phys_w > 0 && snap.phys_h > 0 {
        (snap.phys_x, snap.phys_y, snap.phys_w, snap.phys_h)
    } else {
        (
            (snap.x * saved_scale).round() as i32,
            (snap.y * saved_scale).round() as i32,
            (snap.width * saved_scale).round() as i32,
            (snap.height * saved_scale).round() as i32,
        )
    };

    let (adj_w, adj_h) = if dpi_changed {
        let w = if snap.width > 0.0 {
            (snap.width * target_scale).round() as i32
        } else {
            (base_w as f32 * ratio).round() as i32
        };
        let h = if snap.height > 0.0 {
            (snap.height * target_scale).round() as i32
        } else {
            (base_h as f32 * ratio).round() as i32
        };
        (w.max(60), h.max(60))
    } else {
        (base_w.max(60), base_h.max(60))
    };

    let (adj_x, adj_y) = if dpi_changed {
        (
            (base_x as f32 * ratio).round() as i32,
            (base_y as f32 * ratio).round() as i32,
        )
    } else {
        (base_x, base_y)
    };

    clamp_to_work_area(target, adj_x, adj_y, adj_w, adj_h)
}

fn lookup_bounds_snapshot(
    cfg: &AppConfig,
    monitors: &[MonitorInfo],
    plugin_id: &str,
) -> Option<(WidgetBoundsSnapshot, bool)> {
    let topo_key = monitor_topology_key(monitors);
    if let Some(snap) = cfg
        .monitor_layouts
        .get(&topo_key)
        .and_then(|m| m.get(plugin_id))
    {
        return Some((snap.clone(), true));
    }
    cfg.plugins
        .get(plugin_id)
        .map(|p| (WidgetBoundsSnapshot::from(p), false))
}

/// 在 GPUI 活跃显示器中匹配包含给定逻辑坐标矩形的 DisplayId
pub fn match_display_for_logical_bounds(
    cx: &App,
    log_x: f32,
    log_y: f32,
    log_w: f32,
    log_h: f32,
) -> Option<DisplayId> {
    let displays = cx.displays();
    if displays.is_empty() {
        return None;
    }

    let center_x = log_x + log_w / 2.0;
    let center_y = log_y + log_h / 2.0;

    for d in &displays {
        let b = d.bounds();
        let left: f32 = b.origin.x.into();
        let top: f32 = b.origin.y.into();
        let right: f32 = left + f32::from(b.size.width);
        let bottom: f32 = top + f32::from(b.size.height);

        if center_x >= left && center_x < right && center_y >= top && center_y < bottom {
            return Some(d.id());
        }
    }

    let mut best_overlap: Option<(DisplayId, f32)> = None;
    for d in &displays {
        let b = d.bounds();
        let left: f32 = b.origin.x.into();
        let top: f32 = b.origin.y.into();
        let right: f32 = left + f32::from(b.size.width);
        let bottom: f32 = top + f32::from(b.size.height);

        let inter_w = (log_x + log_w).min(right) - log_x.max(left);
        let inter_h = (log_y + log_h).min(bottom) - log_y.max(top);
        if inter_w > 0.0 && inter_h > 0.0 {
            let area = inter_w * inter_h;
            if let Some((_, best_area)) = best_overlap {
                if area > best_area {
                    best_overlap = Some((d.id(), area));
                }
            } else {
                best_overlap = Some((d.id(), area));
            }
        }
    }

    if let Some((id, _)) = best_overlap {
        return Some(id);
    }

    cx.primary_display()
        .map(|d| d.id())
        .or_else(|| displays.first().map(|d| d.id()))
}

fn snapshot_probe_rect(snap: &WidgetBoundsSnapshot) -> (i32, i32, i32, i32) {
    let s = if snap.scale > 0.1 { snap.scale } else { 1.0 };
    let pick = |phys, log: f32, ok: bool| if ok { phys } else { (log * s).round() as i32 };
    let has_w = snap.phys_w > 0;
    let has_h = snap.phys_h > 0;
    (
        pick(snap.phys_x, snap.x, has_w),
        pick(snap.phys_y, snap.y, has_h),
        pick(snap.phys_w, snap.width, has_w),
        pick(snap.phys_h, snap.height, has_h),
    )
}

/// 解析插件窗口在 GPUI 中的初始逻辑位置与对应的目标 DisplayId
///
/// 优先匹配当前显示器拓扑的专属快照；若为新拓扑（如拔掉外接显示器后重启），
/// 自动按目标屏 DPI 折算尺寸并约束到有效工作区内。
pub fn resolve_plugin_window_bounds(
    cx: &App,
    plugin_id: &str,
    default: (f32, f32, f32, f32),
) -> ResolvedPluginBounds {
    let primary_id = cx.primary_display().map(|d| d.id());
    let default_res = ResolvedPluginBounds {
        x: default.0,
        y: default.1,
        width: default.2,
        height: default.3,
        display_id: primary_id,
    };

    let Some(cfg) = cx.try_global::<AppConfig>() else {
        return default_res;
    };
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        return default_res;
    }

    let Some((snap, exact_topology)) = lookup_bounds_snapshot(cfg, &monitors, plugin_id) else {
        return default_res;
    };

    if snap.width <= 0.0 && snap.phys_w <= 0 {
        return default_res;
    }

    let (probe_x, probe_y, probe_w, probe_h) = snapshot_probe_rect(&snap);
    let Some(m) = find_best_monitor(&monitors, probe_x, probe_y, probe_w, probe_h) else {
        return default_res;
    };

    let (px, py, pw, ph) = if exact_topology && snap.phys_w > 0 && snap.phys_h > 0 {
        clamp_to_work_area(m, snap.phys_x, snap.phys_y, snap.phys_w, snap.phys_h)
    } else {
        adapt_bounds_for_monitor(&snap, m)
    };

    let scale = if m.scale_factor > 0.1 {
        m.scale_factor
    } else {
        1.0
    };
    let log_x = px as f32 / scale;
    let log_y = py as f32 / scale;
    let log_w = pw as f32 / scale;
    let log_h = ph as f32 / scale;
    let display_id = match_display_for_logical_bounds(cx, log_x, log_y, log_w, log_h);
    ResolvedPluginBounds {
        x: log_x,
        y: log_y,
        width: log_w,
        height: log_h,
        display_id,
    }
}

/// 兼容旧版调用，返回 (x, y, width, height) 逻辑边界
pub fn resolve_plugin_bounds(
    cx: &App,
    plugin_id: &str,
    default: (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    let res = resolve_plugin_window_bounds(cx, plugin_id, default);
    (res.x, res.y, res.width, res.height)
}

/// 获取插件在当前显示器拓扑下的目标物理像素坐标（优先拓扑快照，跨 DPI 自动按逻辑尺寸纠偏）
pub fn get_saved_physical_bounds(cx: &App, plugin_id: &str) -> Option<(i32, i32, i32, i32)> {
    let cfg = cx.try_global::<AppConfig>()?;
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        return None;
    }

    let (snap, exact_topology) = lookup_bounds_snapshot(cfg, &monitors, plugin_id)?;
    if snap.phys_w <= 0 && snap.width <= 0.0 {
        return None;
    }

    let (probe_x, probe_y, probe_w, probe_h) = snapshot_probe_rect(&snap);
    let monitor = find_best_monitor(&monitors, probe_x, probe_y, probe_w, probe_h)?;
    if exact_topology && snap.phys_w > 0 && snap.phys_h > 0 {
        Some(clamp_to_work_area(
            monitor,
            snap.phys_x,
            snap.phys_y,
            snap.phys_w,
            snap.phys_h,
        ))
    } else {
        Some(adapt_bounds_for_monitor(&snap, monitor))
    }
}

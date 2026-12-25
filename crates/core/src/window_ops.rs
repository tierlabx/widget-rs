use gpui::Window;

/// 触发窗口拖拽
pub fn start_window_drag(window: &mut Window) {
    use raw_window_handle::HasWindowHandle;
    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() {
            unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    h.hwnd.get() as _,
                    windows_sys::Win32::UI::WindowsAndMessaging::WM_NCLBUTTONDOWN,
                    windows_sys::Win32::UI::WindowsAndMessaging::HTCAPTION as usize,
                    0,
                );
            }
        }
    }
}

/// 更新窗口的编辑模式样式（边框可拖拽调整大小）
pub fn update_window_edit_mode(window: &mut Window, is_edit_mode: bool) {
    use raw_window_handle::HasWindowHandle;
    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() {
            let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
                    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_THICKFRAME,
                };
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                if is_edit_mode {
                    if (style & WS_THICKFRAME as i32) == 0 {
                        SetWindowLongW(hwnd, GWL_STYLE, style | WS_THICKFRAME as i32);
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                        );
                    }
                } else if (style & WS_THICKFRAME as i32) != 0 {
                    SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_THICKFRAME as i32));
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }
}

/// 主动触发进程闲置堆内存归还给操作系统内核
static MEMORY_TRIM_FN: std::sync::RwLock<Option<fn()>> = std::sync::RwLock::new(None);

/// 注册底层内存整理回调函数（由启用 mimalloc 的主程序在启动时挂载）
pub fn register_memory_trim_fn(f: fn()) {
    if let Ok(mut lock) = MEMORY_TRIM_FN.write() {
        *lock = Some(f);
    }
}

/// 主动触发进程闲置堆内存归还给操作系统内核
///
/// 通过主应用注册的 `mi_collect(true)` 将已释放但缓存在内存池中的空闲页安全归还给 OS，
/// 真实减少进程占用的物理工作集，同时避免了 Win32 `EmptyWorkingSet` 导致的剧烈缺页抖动。
pub fn trim_process_memory() {
    if let Ok(lock) = MEMORY_TRIM_FN.read() {
        if let Some(trim_fn) = *lock {
            trim_fn();
        }
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

/// 允许显式 Z 序/置顶变更的全局标记，防止窗口过程中的组联动拦截器误判
pub static ALLOW_EXPLICIT_ZORDER: AtomicBool = AtomicBool::new(false);

/// 显示器配置已变更的全局标记（接入/拔出显示器、分辨率/DPI 变更）
///
/// 由 `plugin_wnd_proc` 在收到 `WM_DISPLAYCHANGE` 时设为 `true`，
/// 由 `spawn_tray_polling_task` 在下次轮询时读取并清零，
/// 触发 `WindowManager::reposition_all_to_valid_screens` 自动将离屏插件归位。
pub static DISPLAY_CHANGED: AtomicBool = AtomicBool::new(false);

/// 查找用于挂载桌面小组件的系统桌面宿主 HWND（优先 `Progman`，兼容 `WorkerW`）。
///
/// 在不同 Windows 版本或启用动态壁纸/幻灯片切换时，包含图标视图 `SHELLDLL_DefView` 的桌面宿主
/// 可能位于 `Progman` 下，也可能迁移至顶层 `WorkerW` 窗口。若找不到 `SHELLDLL_DefView`，
/// 则回退返回 `Progman` 句柄；在非 Windows 平台上返回 `0`。
pub fn find_desktop_owner_hwnd() -> isize {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW};

        let progman = FindWindowW(windows_sys::core::w!("Progman"), std::ptr::null());
        if !progman.is_null()
            && !FindWindowExW(
                progman,
                std::ptr::null_mut(),
                windows_sys::core::w!("SHELLDLL_DefView"),
                std::ptr::null(),
            )
            .is_null()
        {
            return progman as isize;
        }

        let mut worker = std::ptr::null_mut();
        loop {
            worker = FindWindowExW(
                std::ptr::null_mut(),
                worker,
                windows_sys::core::w!("WorkerW"),
                std::ptr::null(),
            );
            if worker.is_null() {
                break;
            }
            if !FindWindowExW(
                worker,
                std::ptr::null_mut(),
                windows_sys::core::w!("SHELLDLL_DefView"),
                std::ptr::null(),
            )
            .is_null()
            {
                return worker as isize;
            }
        }

        progman as isize
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

/// 查找紧贴桌面宿主（`Progman`/`WorkerW`）上方、用于沉降非置顶小组件的非 Topmost 锚点窗口。
///
/// 沿 `GW_HWNDPREV` 向上跳过自身、不可见窗口与 Topmost 窗口，避免误将小组件插到 Topmost 层或回退到
/// `HWND_NOTOPMOST`（会把窗口拉到所有普通软件的最顶层）。若桌面之上没有任何普通窗口，返回 `None`。
#[cfg(target_os = "windows")]
pub fn find_non_topmost_anchor_above_desktop(
    desktop_owner: isize,
    self_hwnd: isize,
) -> Option<isize> {
    if desktop_owner == 0 {
        return None;
    }
    unsafe {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindow, GetWindowLongW, IsIconic, IsWindowVisible, GWL_EXSTYLE, GW_HWNDPREV,
            WS_EX_TOPMOST,
        };

        let mut cursor = GetWindow(desktop_owner as HWND, GW_HWNDPREV);
        let mut steps = 0usize;
        while !cursor.is_null() && steps < 64 {
            steps += 1;
            let c_val = cursor as isize;
            let ex_style = GetWindowLongW(cursor, GWL_EXSTYLE) as u32;
            let is_topmost = (ex_style & WS_EX_TOPMOST) != 0;
            if is_topmost {
                // 已越过非置顶层进入 Topmost 层，停止查找
                break;
            }
            if c_val != self_hwnd && IsWindowVisible(cursor) != 0 && IsIconic(cursor) == 0 {
                return Some(c_val);
            }
            cursor = GetWindow(cursor, GW_HWNDPREV);
        }
        None
    }
}

/// 设置或取消窗口的系统级置顶状态（Always on Top）
///
/// 遵循 Win32 窗口体系规范：
/// - 置顶时：将小组件解绑桌面宿主（GWLP_HWNDPARENT = 0），并赋予 HWND_TOPMOST 成为全局悬浮置顶窗。
///   根因：Win32 规定非置顶窗口（Progman/WorkerW）不能作为置顶窗口的宿主，若不解绑会被锁死在底层桌面而被编辑器等遮挡。
/// - 取消置顶时：使用 HWND_NOTOPMOST 撤销置顶，并重新挂载回桌面宿主窗口以恢复 Win+D 桌面常驻特性。
pub fn set_window_always_on_top(hwnd: isize, always_on_top: bool) {
    if hwnd == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, SetWindowLongPtrW, SetWindowPos, GWLP_HWNDPARENT, HWND_NOTOPMOST,
            HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
            SWP_NOSIZE, SWP_SHOWWINDOW,
        };

        let hwnd_val = hwnd;
        let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;

        // 显式允许本次 Z 序变更，避免窗口过程拦截
        ALLOW_EXPLICIT_ZORDER.store(true, Ordering::SeqCst);

        if always_on_top {
            // 1. 置顶窗口脱离桌面宿主
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);

            // 2. 赋予全局 TOPMOST 状态并刷新显示
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );

            // 3. 立即将窗口提升至顶层，无需用户手动再点击一次
            BringWindowToTop(hwnd);
        } else {
            // 1. 撤销全局 TOPMOST 状态
            SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
            );

            // 2. 重新挂载到桌面宿主窗口（恢复 Win+D 桌面常驻能力）并下沉到普通应用之后
            let desktop_owner = find_desktop_owner_hwnd();
            if desktop_owner != 0 {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, desktop_owner);
                if let Some(insert_after) =
                    find_non_topmost_anchor_above_desktop(desktop_owner, hwnd_val)
                {
                    SetWindowPos(
                        hwnd,
                        insert_after as windows_sys::Win32::Foundation::HWND,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_NOOWNERZORDER
                            | SWP_FRAMECHANGED,
                    );
                }
            }
        }

        ALLOW_EXPLICIT_ZORDER.store(false, Ordering::SeqCst);
    }
}

/// 设置或取消窗口的鼠标点击穿透（WS_EX_TRANSPARENT）
pub fn set_window_mouse_passthrough(hwnd: isize, passthrough: bool) {
    if hwnd == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        };
        let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if passthrough {
            SetWindowLongW(
                hwnd,
                GWL_EXSTYLE,
                style | WS_EX_TRANSPARENT as i32 | WS_EX_LAYERED as i32,
            );
        } else {
            SetWindowLongW(hwnd, GWL_EXSTYLE, style & !(WS_EX_TRANSPARENT as i32));
        }

        // 必须调用 SetWindowPos 并带有 SWP_FRAMECHANGED 才能让窗口样式立即生效
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
        );
    }
}

/// 控制特定窗口的显示与隐藏（基于 HWND）
pub fn show_window_hwnd(hwnd: isize, visible: bool) {
    if hwnd == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOW};
        if visible {
            ShowWindow(hwnd as _, SW_SHOW);
        } else {
            ShowWindow(hwnd as _, SW_HIDE);
        }
    }
}

// ─── 线程安全 HWND 存储 ────────────────────────────────────────────────────────
// 进程级安全存储，支持多线程与 GPUI 异步上下文精准访问

use std::collections::HashMap;
use std::sync::RwLock;

static PLUGIN_HWNDS: RwLock<Option<HashMap<String, isize>>> = RwLock::new(None);
static ALL_PLUGIN_HWND_LIST: RwLock<Vec<isize>> = RwLock::new(Vec::new());

/// 注册插件 HWND（由 app crate 在 HWND 提取后调用）
pub fn register_plugin_hwnd(id: &str, hwnd: isize) {
    if let Ok(mut lock) = PLUGIN_HWNDS.write() {
        lock.get_or_insert_with(HashMap::new)
            .insert(id.to_string(), hwnd);
    }
    if let Ok(mut list) = ALL_PLUGIN_HWND_LIST.write() {
        if !list.contains(&hwnd) {
            list.push(hwnd);
        }
    }
}

/// 注销插件 HWND（由 app crate 在插件卸载时调用）
pub fn unregister_plugin_hwnd(id: &str) {
    let old_hwnd = if let Ok(mut lock) = PLUGIN_HWNDS.write() {
        lock.as_mut().and_then(|m| m.remove(id))
    } else {
        None
    };
    if let Some(hwnd) = old_hwnd {
        if let Ok(mut list) = ALL_PLUGIN_HWND_LIST.write() {
            list.retain(|h| *h != hwnd);
        }
    }
}

/// 获取指定插件的 HWND
pub fn get_plugin_hwnd(id: &str) -> isize {
    PLUGIN_HWNDS
        .read()
        .ok()
        .and_then(|lock| lock.as_ref().and_then(|m| m.get(id).copied()))
        .unwrap_or(0)
}

/// 获取所有插件的 HWND 列表（用于批量操作）
pub fn get_all_plugin_hwnds() -> Vec<isize> {
    ALL_PLUGIN_HWND_LIST
        .read()
        .map(|list| list.clone())
        .unwrap_or_default()
}

use std::sync::{OnceLock, RwLock};

pub static WND_PROCS: OnceLock<RwLock<std::collections::HashMap<isize, isize>>> = OnceLock::new();

/// 记录窗口原始 `WndProc`，严禁写入 `0` 或自定义回调自身，且不覆盖已记录的原始过程。
pub(crate) fn record_original_wnd_proc(
    map: &mut std::collections::HashMap<isize, isize>,
    hwnd: isize,
    old_proc: isize,
    custom_proc: isize,
) -> bool {
    if hwnd == 0 || old_proc == 0 || old_proc == custom_proc {
        return false;
    }
    map.entry(hwnd).or_insert(old_proc);
    true
}

/// 解析待转发的原始 `WndProc`，若为 `0` 或指向自定义回调自身则返回 `None` 以阻断无限递归。
pub(crate) fn resolve_next_wnd_proc(
    map: &std::collections::HashMap<isize, isize>,
    hwnd: isize,
    custom_proc: isize,
) -> Option<isize> {
    map.get(&hwnd)
        .copied()
        .filter(|&p| p != 0 && p != custom_proc)
}

/// 判断在 `WM_WINDOWPOSCHANGING` 中是否应阻断被动 Z 序联动置前。
///
/// 共享桌面宿主（`Progman`/`WorkerW`）的所有小组件构成同一个 Win32 Owner 组：
/// 当用户点击某个兄弟小组件时，系统会自动把同组其他小组件也拉到前台。
/// 但若直接一刀切拦截所有 `!self_active` 的 Z 序变更，会把 `Win+D`（显示桌面）时
/// 系统将小组件随桌面抬升到桌面之上的 Z 序提升也一并拦死，导致小组件被压在桌面背后。
///
/// 因此仅当以下条件同时满足时才追加 `SWP_NOZORDER` 阻断组联动：
/// - 本次操作包含 Z 序变更，且既不是置顶/取消置顶，当前窗口也未处于显式置顶或显式放行状态；
/// - 当前窗口自身并非激活或前台窗口；
/// - 当前真正处于前台（或焦点切换瞬间处于激活）的窗口是本进程注册的其他兄弟小组件。
#[allow(clippy::too_many_arguments)]
pub(crate) fn should_block_sibling_zorder_change(
    hwnd: isize,
    flags: u32,
    hwnd_insert_after: isize,
    is_topmost: bool,
    active_hwnd: isize,
    foreground_hwnd: isize,
    explicit_allowed: bool,
    is_registered_widget: impl Fn(isize) -> bool,
) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOZORDER};

    let z_change = (flags & SWP_NOZORDER) == 0;
    if !z_change || is_topmost || explicit_allowed {
        return false;
    }

    let topmost_op =
        hwnd_insert_after == HWND_TOPMOST as isize || hwnd_insert_after == HWND_NOTOPMOST as isize;
    if topmost_op {
        return false;
    }

    let self_active = active_hwnd == hwnd || foreground_hwnd == hwnd;
    if self_active {
        return false;
    }

    if foreground_hwnd != 0 {
        is_registered_widget(foreground_hwnd)
    } else {
        active_hwnd != 0 && is_registered_widget(active_hwnd)
    }
}

/// 插件窗口的消息处理回调。
///
/// 负责处理边界吸附、防最小化保护、独立聚焦 Z 序隔离以及鼠标交互穿透等特定需求。
pub unsafe extern "system" fn plugin_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let hwnd_val = hwnd as isize;
    let self_proc = plugin_wnd_proc as *const () as isize;

    // 窗口销毁收尾消息：在释放锁后再还原原生窗口过程并转发，彻底防止句柄复用或残余钩子自递归
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCDESTROY {
        let removed = WND_PROCS
            .get()
            .and_then(|procs| procs.write().ok())
            .and_then(|mut guard| guard.remove(&hwnd_val))
            .filter(|&p| p != 0 && p != self_proc);
        if let Some(orig) = removed {
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_WNDPROC,
                orig,
            );
            let orig_fn: unsafe extern "system" fn(
                windows_sys::Win32::Foundation::HWND,
                u32,
                usize,
                isize,
            ) -> isize = std::mem::transmute(orig);
            return windows_sys::Win32::UI::WindowsAndMessaging::CallWindowProcW(
                Some(orig_fn),
                hwnd,
                msg,
                wparam,
                lparam,
            );
        }
        return windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(
            hwnd, msg, wparam, lparam,
        );
    }

    let old_proc = WND_PROCS
        .get()
        .and_then(|procs| procs.read().ok())
        .and_then(|guard| resolve_next_wnd_proc(&guard, hwnd_val, self_proc));

    let Some(old_proc) = old_proc else {
        return windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(
            hwnd, msg, wparam, lparam,
        );
    };

    let old_proc_fn: unsafe extern "system" fn(
        windows_sys::Win32::Foundation::HWND,
        u32,
        usize,
        isize,
    ) -> isize = std::mem::transmute(old_proc);

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCCALCSIZE && wparam != 0 {
        // 彻底消除 Windows 10/11 的 Invisible resize border 带来的隐形缩放边框与吸附空隙
        return 0;
    }

    // 阻止系统级最小化命令（如 Win+M / 窗口系统菜单最小化）将桌面小组件最小化
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_SYSCOMMAND
        && (wparam & 0xFFF0) == windows_sys::Win32::UI::WindowsAndMessaging::SC_MINIMIZE as usize
    {
        return 0;
    }

    // 显示器配置变更（接入/拔出副屏、分辨率改变、DPI 变更）
    // 使吸附显示器缓存失效，并立即唤醒托盘事件循环触发自愈归位。
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE {
        super::snap::invalidate_monitor_cache();
        widget_core::DISPLAY_CHANGED.store(true, std::sync::atomic::Ordering::Release);
        crate::lifecycle::wake_tray_loop();
        return windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(
            hwnd, msg, wparam, lparam,
        );
    }

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_SIZING
        && widget_core::NATIVE_EDIT_MODE.load(std::sync::atomic::Ordering::Relaxed)
    {
        unsafe {
            use windows_sys::Win32::Foundation::RECT;
            let rect = &mut *(lparam as *mut RECT);
            super::snap::apply_sizing_snapping(hwnd, wparam as u32, rect);
            return 1;
        }
    }

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_WINDOWPOSCHANGING {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPOS;
            let pos = &mut *(lparam as *mut WINDOWPOS);

            // 【核心修复 - 独立聚焦与 Win+D 兼容】仅阻断由兄弟小组件引发的组式 Z 序联动
            {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    GetForegroundWindow, GetWindowLongW, GWL_EXSTYLE, SWP_NOZORDER, WS_EX_TOPMOST,
                };
                let is_topmost = (GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST as i32) != 0;
                let active_hwnd = GetActiveWindow() as isize;
                let foreground_hwnd = GetForegroundWindow() as isize;
                let explicit_allowed =
                    widget_core::ALLOW_EXPLICIT_ZORDER.load(std::sync::atomic::Ordering::Relaxed);
                let block = should_block_sibling_zorder_change(
                    hwnd_val,
                    pos.flags,
                    pos.hwndInsertAfter as isize,
                    is_topmost,
                    active_hwnd,
                    foreground_hwnd,
                    explicit_allowed,
                    |other| {
                        WND_PROCS
                            .get()
                            .and_then(|procs| procs.read().ok())
                            .is_some_and(|guard| guard.contains_key(&other))
                    },
                );
                if block {
                    pos.flags |= SWP_NOZORDER;
                }
            }

            // 编辑模式下的智能吸附（原有逻辑）
            if widget_core::NATIVE_EDIT_MODE.load(std::sync::atomic::Ordering::Relaxed)
                && (pos.flags & windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE) == 0
            {
                super::snap::apply_window_snapping(hwnd, pos);
            }
        }
    }

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATE
        && (wparam & 0xFFFF) == windows_sys::Win32::UI::WindowsAndMessaging::WA_INACTIVE as usize
    {
        // 非置顶小组件失焦且新激活窗口是外部普通软件时，主动让出 Z 序到该软件之后，避免残留盖住应用
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, IsWindow, SetWindowPos, GWL_EXSTYLE, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, WS_EX_TOPMOST,
        };
        let is_topmost = (GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST as i32) != 0;
        let new_active = lparam;
        let is_sibling = new_active != 0
            && WND_PROCS
                .get()
                .and_then(|p| p.read().ok())
                .is_some_and(|g| g.contains_key(&new_active));
        let desktop_owner = widget_core::find_desktop_owner_hwnd();
        if !is_topmost
            && new_active != 0
            && new_active != hwnd_val
            && new_active != desktop_owner
            && !is_sibling
            && IsWindow(new_active as windows_sys::Win32::Foundation::HWND) != 0
        {
            widget_core::ALLOW_EXPLICIT_ZORDER.store(true, std::sync::atomic::Ordering::SeqCst);
            SetWindowPos(
                hwnd,
                new_active as windows_sys::Win32::Foundation::HWND,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            widget_core::ALLOW_EXPLICIT_ZORDER.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND {
        return 1; // 拦截默认背景擦除，彻底杜绝 Windows 默认白色画刷填充
    }

    // 移除编辑模式外的多余窗口过程拦截，仅在编辑模式或吸附时使用
    let res = windows_sys::Win32::UI::WindowsAndMessaging::CallWindowProcW(
        Some(old_proc_fn),
        hwnd,
        msg,
        wparam,
        lparam,
    );

    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCHITTEST {
        if widget_core::NATIVE_EDIT_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            unsafe {
                use windows_sys::Win32::Foundation::RECT;
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP,
                    HTTOPLEFT, HTTOPRIGHT,
                };
                let mut rect: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut rect) != 0 {
                    let x = (lparam & 0xFFFF) as i16 as i32;
                    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    let border = 7;

                    let is_left = x >= rect.left && x < rect.left + border;
                    let is_right = x < rect.right && x >= rect.right - border;
                    let is_top = y >= rect.top && y < rect.top + border;
                    let is_bottom = y < rect.bottom && y >= rect.bottom - border;

                    if is_top && is_left {
                        return HTTOPLEFT as isize;
                    }
                    if is_top && is_right {
                        return HTTOPRIGHT as isize;
                    }
                    if is_bottom && is_left {
                        return HTBOTTOMLEFT as isize;
                    }
                    if is_bottom && is_right {
                        return HTBOTTOMRIGHT as isize;
                    }
                    if is_left {
                        return HTLEFT as isize;
                    }
                    if is_right {
                        return HTRIGHT as isize;
                    }
                    if is_top {
                        return HTTOP as isize;
                    }
                    if is_bottom {
                        return HTBOTTOM as isize;
                    }
                }
            }
        } else if let 10..=17 = res {
            return 1; // HTCLIENT
        }
    }

    res
}

pub use super::styles::{apply_plugin_window_styles, cleanup_plugin_window_styles};

/// 控制特定插件窗口的可见性。
pub fn show_plugin_window(hwnd: isize, visible: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOW};
        if visible {
            ShowWindow(hwnd as _, SW_SHOW);
        } else {
            ShowWindow(hwnd as _, SW_HIDE);
        }
    }
    println!("[WindowManager] HWND {} 可见性: {}", hwnd, visible);
}

/// 获取指定 HWND 的窗口边界。
///
/// 返回值依次为：逻辑 X, 逻辑 Y, 逻辑宽, 逻辑高, 实际缩放比, 物理 X, 物理 Y, 物理宽, 物理高。
pub fn get_window_bounds(hwnd: isize, scale: f32) -> (f32, f32, f32, f32, f32, i32, i32, i32, i32) {
    let mut actual_scale = scale;
    let mut log_x = 0.0;
    let mut log_y = 0.0;
    let mut log_w = 0.0;
    let mut log_h = 0.0;
    let mut phys_x = 0;
    let mut phys_y = 0;
    let mut phys_w = 0;
    let mut phys_h = 0;

    if hwnd != 0 {
        unsafe {
            use windows_sys::Win32::Foundation::RECT;
            use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
            use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

            let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
            let dpi = GetDpiForWindow(hwnd_ptr);
            actual_scale = if dpi == 0 { scale } else { dpi as f32 / 96.0 };

            // 使用 GetWindowRect 获取真实物理窗口矩形。
            // WS_POPUP 窗口不含非客户区边框，且 WM_NCCALCSIZE 返回 0 已彻底消除隐形边框，
            // GetWindowRect == 客户区 == DWM 可见边界，三者一致。
            // DwmExtendFrameIntoClientArea 会把毛玻璃区域注入客户区，导致
            // DWMWA_EXTENDED_FRAME_BOUNDS 偏小（将毛玻璃边耗从视觉边界扣除），
            // 导致每次重启高度越来越小的漂移。
            let mut wr: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd_ptr, &mut wr) != 0 {
                phys_x = wr.left;
                phys_y = wr.top;
                phys_w = wr.right - wr.left;
                phys_h = wr.bottom - wr.top;
                log_x = wr.left as f32 / actual_scale;
                log_y = wr.top as f32 / actual_scale;
                log_w = phys_w as f32 / actual_scale;
                log_h = phys_h as f32 / actual_scale;
            }
        }
    }
    (
        log_x,
        log_y,
        log_w,
        log_h,
        actual_scale,
        phys_x,
        phys_y,
        phys_w,
        phys_h,
    )
}

/// 获取指定 HWND 的当前物理像素边界（用于显示器配置变更后的已上屏检测）
///
/// 返回 `(phys_x, phys_y, phys_w, phys_h)`，失败时返回 `None`。
pub fn get_hwnd_physical_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

        // 直接使用 GetWindowRect：WS_POPUP + WM_NCCALCSIZE=0 已消除隐形边框，
        // 此即实际可见边界，与 SetWindowPos 操作的坐标空间一致。
        let mut wr: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd as _, &mut wr) != 0 {
            return Some((wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top));
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    None
}

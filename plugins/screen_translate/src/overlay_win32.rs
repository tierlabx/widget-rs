use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GetWindowLongPtrW, GetWindowLongW, SetWindowLongPtrW,
    SetWindowLongW, SetWindowPos, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST,
    MA_NOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
    WM_MOUSEACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WS_BORDER, WS_CAPTION, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

fn original_procs() -> &'static Mutex<HashMap<isize, isize>> {
    static PROCS: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();
    PROCS.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "system" fn lookup_overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let self_proc = lookup_overlay_wnd_proc as *const () as isize;
    if msg == WM_NCDESTROY {
        let orig = original_procs()
            .lock()
            .ok()
            .and_then(|mut g| g.remove(&(hwnd as isize)))
            .unwrap_or(0);
        if orig != 0 && orig != self_proc {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);
            let orig_fn: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
                std::mem::transmute(orig);
            return CallWindowProcW(Some(orig_fn), hwnd, msg, wparam, lparam);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }
    let orig = original_procs()
        .lock()
        .ok()
        .and_then(|g| g.get(&(hwnd as isize)).copied())
        .unwrap_or(0);
    if orig != 0 && orig != self_proc {
        let orig_fn: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
            std::mem::transmute(orig);
        CallWindowProcW(Some(orig_fn), hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

fn apply_overlay_win32_inner(
    window: &mut Window,
    target_phys: (i32, i32, i32, i32),
    mouse_passthrough: bool,
) {
    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(h) = handle.as_raw() {
            let hwnd = h.hwnd.get() as HWND;
            // SAFETY: hwnd 来自当前存活的 GPUI 窗口句柄；WM_NCDESTROY 时会安全还原原 WndProc
            unsafe {
                let self_proc = lookup_overlay_wnd_proc as *const () as isize;
                if GetWindowLongPtrW(hwnd, GWLP_WNDPROC) != self_proc {
                    let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, self_proc);
                    if old != 0 && old != self_proc {
                        if let Ok(mut procs) = original_procs().lock() {
                            procs.entry(hwnd as isize).or_insert(old);
                        }
                    }
                }

                let style = GetWindowLongW(hwnd, GWL_STYLE);
                let new_style = (style
                    & !(WS_CAPTION as i32)
                    & !(WS_THICKFRAME as i32)
                    & !(WS_BORDER as i32)
                    & !(WS_SYSMENU as i32))
                    | (WS_POPUP as i32);
                SetWindowLongW(hwnd, GWL_STYLE, new_style);

                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let mut new_ex = ex_style
                    | (WS_EX_NOACTIVATE as i32)
                    | (WS_EX_TOPMOST as i32)
                    | (WS_EX_TOOLWINDOW as i32);
                if mouse_passthrough {
                    new_ex |= WS_EX_TRANSPARENT as i32;
                }
                SetWindowLongW(hwnd, GWL_EXSTYLE, new_ex);

                let (x, y, w, h_px) = target_phys;
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    w,
                    h_px,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
            }
        }
    }
}

/// 原地调整浮层或高亮框物理坐标与宽高（异步内容到达后平滑自适应高度）
pub fn reposition_overlay_window(window: &mut Window, target_phys: (i32, i32, i32, i32)) {
    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(h) = handle.as_raw() {
            let hwnd = h.hwnd.get() as HWND;
            let (x, y, w, h_px) = target_phys;
            // SAFETY: hwnd 来自当前存活窗口，仅更新位置和尺寸，不抢占焦点或改变 Z 序
            unsafe {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    x,
                    y,
                    w,
                    h_px,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
    }
}

/// 为查词浮层应用无焦点、置顶、无边框 Win32 样式（可点击按钮但不抢焦点）
pub fn apply_no_activate_style(window: &mut Window, target_phys: (i32, i32, i32, i32)) {
    apply_overlay_win32_inner(window, target_phys, false);
}

/// 为目标词高亮框应用无焦点、置顶且鼠标完全穿透的 Win32 样式
pub fn apply_highlight_passthrough_style(window: &mut Window, target_phys: (i32, i32, i32, i32)) {
    apply_overlay_win32_inner(window, target_phys, true);
}

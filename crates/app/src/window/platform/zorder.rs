use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
    SetWindowPos, GWL_EXSTYLE, GWL_STYLE, GW_HWNDNEXT, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

use super::windows::WND_PROCS;

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
const DWMWA_CLOAKED: u32 = 14;

/// 作用域守卫：安全切换 `ALLOW_EXPLICIT_ZORDER`，确保提前返回或异常展开时必然复位。
struct ExplicitZOrderGuard;

impl ExplicitZOrderGuard {
    fn acquire() -> Self {
        widget_core::ALLOW_EXPLICIT_ZORDER.store(true, Ordering::SeqCst);
        Self
    }
}

impl Drop for ExplicitZOrderGuard {
    fn drop(&mut self) {
        widget_core::ALLOW_EXPLICIT_ZORDER.store(false, Ordering::SeqCst);
    }
}

/// 从前台窗口到桌面宿主之间的 Z 序节点（按从顶到底顺序排列，已在桌面宿主处截断）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ZOrderNode {
    /// 可见、未最小化、非 Topmost 的普通外部应用窗口
    NormalApp(isize),
    /// 本进程注册的非置顶桌面小组件
    NonTopmostWidget(isize),
}

/// 根据桌面宿主之上的 Z 序快照，计算需要下沉的非置顶小组件及目标锚点。
///
/// 仅下沉当前位于最底层普通应用 `anchor` 之上（或尚未处于 `anchor` 与桌面宿主之间）的小组件；
/// 若所有非置顶小组件已经在桌面层，返回 `None` 以避免无意义的 `SetWindowPos` 引发闪烁或 Owner 联动。
pub(crate) fn plan_sink_widgets(
    nodes_above_desktop: &[ZOrderNode],
    all_non_topmost_widgets: &[isize],
) -> Option<(isize, Vec<isize>)> {
    let mut last_app_idx: Option<usize> = None;
    for (idx, node) in nodes_above_desktop.iter().enumerate() {
        if matches!(node, ZOrderNode::NormalApp(_)) {
            last_app_idx = Some(idx);
        }
    }
    let anchor_idx = last_app_idx?;
    let anchor = match nodes_above_desktop[anchor_idx] {
        ZOrderNode::NormalApp(h) => h,
        ZOrderNode::NonTopmostWidget(_) => return None,
    };

    let already_below: HashSet<isize> = nodes_above_desktop[anchor_idx + 1..]
        .iter()
        .filter_map(|node| match *node {
            ZOrderNode::NonTopmostWidget(h) => Some(h),
            ZOrderNode::NormalApp(_) => None,
        })
        .collect();

    let to_sink: Vec<isize> = all_non_topmost_widgets
        .iter()
        .copied()
        .filter(|h| *h != anchor && !already_below.contains(h))
        .collect();

    if to_sink.is_empty() {
        None
    } else {
        Some((anchor, to_sink))
    }
}

/// 判断窗口是否处于 DWM 隐身状态（如 Windows 10/11 挂起的 UWP 或虚拟桌面窗口）。
fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

type WinEventProc = unsafe extern "system" fn(
    h_win_event_hook: isize,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    id_event_thread: u32,
    dwms_event_time: u32,
);

type SetWinEventHookFn = unsafe extern "system" fn(
    event_min: u32,
    event_max: u32,
    hmod_win_event_proc: isize,
    pfn_win_event_proc: WinEventProc,
    id_process: u32,
    id_thread: u32,
    dw_flags: u32,
) -> isize;

static HOOK_INIT: Once = Once::new();

fn window_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn is_desktop_host_class(name: &str) -> bool {
    matches!(name, "Progman" | "WorkerW")
}

fn is_shell_tray_class(name: &str) -> bool {
    matches!(name, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn is_desktop_or_shell_window(hwnd: HWND) -> bool {
    let name = window_class_name(hwnd);
    is_desktop_host_class(&name) || is_shell_tray_class(&name)
}

fn has_non_empty_rect(hwnd: HWND) -> bool {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetWindowRect(hwnd, &mut rect) != 0 && rect.right > rect.left && rect.bottom > rect.top
    }
}

fn is_registered_widget(hwnd_val: isize) -> bool {
    WND_PROCS
        .get()
        .and_then(|p| p.read().ok())
        .is_some_and(|g| g.contains_key(&hwnd_val))
}

fn is_topmost_hwnd(hwnd: HWND) -> bool {
    unsafe { (GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST as i32) != 0 }
}

/// 将所有非置顶的桌面小组件统一下沉到最底层普通外部应用窗口之后（紧贴桌面之上，绝不使用 HWND_BOTTOM）
pub fn sink_non_topmost_widgets_behind(fg_hwnd: isize) {
    if fg_hwnd == 0 {
        return;
    }
    let fg = fg_hwnd as HWND;
    unsafe {
        if IsWindow(fg) == 0
            || IsWindowVisible(fg) == 0
            || IsIconic(fg) != 0
            || is_cloaked(fg)
            || is_desktop_or_shell_window(fg)
            || is_registered_widget(fg_hwnd)
            || is_topmost_hwnd(fg)
            || !has_non_empty_rect(fg)
        {
            return;
        }

        let non_topmost_widgets: Vec<isize> = WND_PROCS
            .get()
            .and_then(|p| p.read().ok())
            .map(|g| {
                g.keys()
                    .copied()
                    .filter(|&w_val| {
                        let w = w_val as HWND;
                        w_val != fg_hwnd
                            && IsWindow(w) != 0
                            && IsWindowVisible(w) != 0
                            && !is_topmost_hwnd(w)
                    })
                    .collect()
            })
            .unwrap_or_default();
        if non_topmost_widgets.is_empty() {
            return;
        }

        let desktop_owner = widget_core::find_desktop_owner_hwnd();
        let mut nodes = vec![ZOrderNode::NormalApp(fg_hwnd)];

        // 沿 Z 序向下扫描直到桌面宿主即刻停止，严禁越过桌面选中底层/最小化窗口
        let mut cursor = GetWindow(fg, GW_HWNDNEXT);
        let mut steps = 0usize;
        while !cursor.is_null() && steps < 256 {
            steps += 1;
            let c_val = cursor as isize;
            if c_val == desktop_owner {
                break;
            }
            let cls = window_class_name(cursor);
            if is_desktop_host_class(&cls) {
                if IsWindowVisible(cursor) != 0 {
                    break;
                }
                cursor = GetWindow(cursor, GW_HWNDNEXT);
                continue;
            }
            if is_shell_tray_class(&cls) {
                cursor = GetWindow(cursor, GW_HWNDNEXT);
                continue;
            }

            if IsWindowVisible(cursor) != 0 && !is_topmost_hwnd(cursor) {
                if is_registered_widget(c_val) {
                    nodes.push(ZOrderNode::NonTopmostWidget(c_val));
                } else if IsIconic(cursor) == 0 && !is_cloaked(cursor) && has_non_empty_rect(cursor)
                {
                    let style = GetWindowLongW(cursor, GWL_STYLE) as u32;
                    let ex_style = GetWindowLongW(cursor, GWL_EXSTYLE) as u32;
                    if (style & WS_CHILD) == 0 && (ex_style & WS_EX_TOOLWINDOW) == 0 {
                        nodes.push(ZOrderNode::NormalApp(c_val));
                    }
                }
            }
            cursor = GetWindow(cursor, GW_HWNDNEXT);
        }

        let Some((anchor, to_sink)) = plan_sink_widgets(&nodes, &non_topmost_widgets) else {
            return;
        };

        let _zorder_guard = ExplicitZOrderGuard::acquire();
        let mut insert_after = anchor as HWND;
        for w_val in to_sink {
            let w = w_val as HWND;
            if IsWindow(w) == 0 || IsWindowVisible(w) == 0 || is_topmost_hwnd(w) {
                continue;
            }
            // 必须携带 SWP_NOOWNERZORDER，防止修改 Owned 窗口 Z 序时联动拉起桌面宿主及兄弟组
            SetWindowPos(
                w,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            insert_after = w;
        }
    }
}

unsafe extern "system" fn foreground_event_proc(
    _hook: isize,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND && !hwnd.is_null() {
        sink_non_topmost_widgets_behind(hwnd as isize);
    }
}

/// 在 UI 主线程安装一次全局前台窗口切换事件钩子（零轮询开销，即时响应新应用启动 / Alt+Tab / Win+D 还原）
pub fn ensure_foreground_hook_installed() {
    HOOK_INIT.call_once(|| unsafe {
        let user32 = GetModuleHandleW(windows_sys::core::w!("user32.dll"));
        if user32.is_null() {
            return;
        }
        let proc = GetProcAddress(user32, windows_sys::core::s!("SetWinEventHook"));
        if let Some(func) = proc {
            let set_hook: SetWinEventHookFn = std::mem::transmute(func);
            let hook = set_hook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                0,
                foreground_event_proc,
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if hook != 0 {
                println!("[ZOrder] 已注册前台切换事件钩子 (EVENT_SYSTEM_FOREGROUND)");
            }
        }
    });
}

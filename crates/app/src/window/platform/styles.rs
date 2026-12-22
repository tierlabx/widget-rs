use std::sync::RwLock;
use widget_core::AppConfig;

use super::windows::{plugin_wnd_proc, record_original_wnd_proc, WND_PROCS};

/// 应用小组件窗口的特定样式，彻底禁用原生缩放、保留置顶等特性。
///
/// 使用与 stretchly 遮罩相同的纯净 Win32 样式，不注入破坏 DirectComposition 的 Parent 窗口。
pub fn apply_plugin_window_styles(hwnd: isize, id: &str, config: Option<&AppConfig>) -> isize {
    let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, GetWindowLongW, SetWindowLongPtrW, SetWindowLongW, SetWindowPos,
            GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, WS_BORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE,
            WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP,
            WS_SYSMENU, WS_THICKFRAME,
        };

        // 1. 纯净设置 Window Style（清除最小化/最大化按钮样式，防止系统将其视作可最小化窗口）
        let style = GetWindowLongW(hwnd_ptr, GWL_STYLE);
        SetWindowLongW(
            hwnd_ptr,
            GWL_STYLE,
            (style
                & !(WS_CAPTION as i32)
                & !(WS_THICKFRAME as i32)
                & !(WS_BORDER as i32)
                & !(WS_SYSMENU as i32)
                & !(WS_MINIMIZEBOX as i32)
                & !(WS_MAXIMIZEBOX as i32))
                | WS_POPUP as i32,
        );

        // 2. 纯净设置 Extended Style（保留 TOOLWINDOW，清除 APPWINDOW 与无用边框）
        let ex_style = GetWindowLongW(hwnd_ptr, GWL_EXSTYLE);
        SetWindowLongW(
            hwnd_ptr,
            GWL_EXSTYLE,
            (ex_style | WS_EX_TOOLWINDOW as i32)
                & !(WS_EX_APPWINDOW as i32)
                & !(WS_EX_CLIENTEDGE as i32)
                & !(WS_EX_WINDOWEDGE as i32),
        );

        // 3. 【核心能力】将 DWM 客户区玻璃拓展到全窗口
        // 消除默认白色客户区，使 DirectComposition Alpha 直通桌面壁纸，避免启动闪白与背景断层
        let margins = windows_sys::Win32::UI::Controls::MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd_ptr, &margins);

        // 4. 【核心能力】彻底覆盖并清除 GPUI Windows 平台默认注入的 ACCENT_ENABLE_TRANSPARENTGRADIENT
        // 确保插件自定义主题、便签多主题色卡与毛玻璃半透明背景 100% 准确呈现
        #[repr(C)]
        struct AccentPolicy {
            accent_state: u32,
            accent_flags: u32,
            gradient_color: u32,
            animation_id: u32,
        }

        #[repr(C)]
        struct WindowCompositionAttributeData {
            attribute: u32,
            p_data: *mut std::ffi::c_void,
            data_size: usize,
        }

        type SetWindowCompositionAttributeFn = unsafe extern "system" fn(
            windows_sys::Win32::Foundation::HWND,
            *mut WindowCompositionAttributeData,
        ) -> i32;

        let user32 = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(
            windows_sys::core::w!("user32.dll"),
        );
        if !user32.is_null() {
            let func_ptr = windows_sys::Win32::System::LibraryLoader::GetProcAddress(
                user32,
                windows_sys::core::s!("SetWindowCompositionAttribute"),
            );
            if let Some(func) = func_ptr {
                let set_fn: SetWindowCompositionAttributeFn = std::mem::transmute(func);
                let mut accent = AccentPolicy {
                    accent_state: 0,
                    accent_flags: 0,
                    gradient_color: 0,
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttributeData {
                    attribute: 19,
                    p_data: &mut accent as *mut _ as *mut std::ffi::c_void,
                    data_size: std::mem::size_of::<AccentPolicy>(),
                };
                set_fn(hwnd_ptr, &mut data);
            }
        }

        SetWindowPos(
            hwnd_ptr,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );

        // 5. 【核心能力 - 严禁删除/修改】将小部件挂载到系统桌面宿主窗口（Progman / WorkerW）
        // ─────────────────────────────────────────────────────────────────────────────
        // 核心机制：小组件作为桌面部件，必须作为桌面宿主窗口的 Owned 窗口存在。
        // 当用户按下 Win+D（显示桌面 / ToggleDesktop）时，系统会最小化所有普通应用程序并抬升桌面。
        // 通过 GWLP_HWNDPARENT 将小部件绑定到桌面宿主后，小部件会随桌面一同保留在屏幕上，
        // 绝不会随普通软件被最小化隐藏。
        // 同时必须先剥离 GPUI PopUp 默认携带的 TOPMOST 状态并将非置顶窗口下沉到普通软件之后、
        // 桌面之上（严禁使用 HWND_BOTTOM），避免启动新软件或 Win+D 切换后盖在其他软件最上层。
        // ─────────────────────────────────────────────────────────────────────────────
        let want_topmost = config
            .and_then(|cfg| cfg.plugins.get(id))
            .is_some_and(|p| p.always_on_top);
        let desktop_owner = widget_core::find_desktop_owner_hwnd();

        if !want_topmost {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                HWND_NOTOPMOST, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
            };
            widget_core::ALLOW_EXPLICIT_ZORDER.store(true, std::sync::atomic::Ordering::SeqCst);
            // 先显式撤除 GPUI WindowKind::PopUp 可能自带的 WS_EX_TOPMOST
            SetWindowPos(
                hwnd_ptr,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
            );
            if desktop_owner != 0 {
                use windows_sys::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT;
                SetWindowLongPtrW(hwnd_ptr, GWLP_HWNDPARENT, desktop_owner);
                // 放在桌面宿主上方紧贴的非 Topmost 窗口之后（所有应用之下、桌面之上），绝不使用 HWND_BOTTOM
                if let Some(insert_after) =
                    widget_core::find_non_topmost_anchor_above_desktop(desktop_owner, hwnd)
                {
                    SetWindowPos(
                        hwnd_ptr,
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
            widget_core::ALLOW_EXPLICIT_ZORDER.store(false, std::sync::atomic::Ordering::SeqCst);
        }

        // 6. 注入自定义窗口过程（禁止重复子类化同一 HWND，防止 CallWindowProcW 自递归栈溢出）
        let custom_proc = plugin_wnd_proc as *const () as isize;
        let current_proc = GetWindowLongPtrW(hwnd_ptr, GWLP_WNDPROC);
        if current_proc != custom_proc {
            let old_proc = SetWindowLongPtrW(hwnd_ptr, GWLP_WNDPROC, custom_proc);
            if old_proc != 0 && old_proc != custom_proc {
                let procs = WND_PROCS.get_or_init(|| RwLock::new(std::collections::HashMap::new()));
                if let Ok(mut guard) = procs.write() {
                    record_original_wnd_proc(&mut guard, hwnd, old_proc, custom_proc);
                }
            }
        }

        // 7. 【核心能力】恢复独立设置（仅在置顶或鼠标穿透开启时应用；普通状态已在第 5 步挂载桌面宿主）
        if let Some(cfg) = config {
            if let Some(plugin_cfg) = cfg.plugins.get(id) {
                if plugin_cfg.always_on_top {
                    widget_core::set_window_always_on_top(hwnd, true);
                }
                if plugin_cfg.mouse_passthrough {
                    widget_core::set_window_mouse_passthrough(hwnd, true);
                }
            }
        }

        // 8. 注册全局前台切换钩子，并在当前已有外部前台窗口时立即将非置顶小组件沉降到所有普通应用之下
        super::zorder::ensure_foreground_hook_installed();
        if !want_topmost {
            let fg = windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize;
            super::zorder::sink_non_topmost_widgets_behind(fg);
        }

        desktop_owner
    }
}

/// 移除小组件窗口的自定义样式，还原原生的窗口回调过程。
pub fn cleanup_plugin_window_styles(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let custom_proc = plugin_wnd_proc as *const () as isize;
    let procs = WND_PROCS.get_or_init(|| RwLock::new(std::collections::HashMap::new()));
    let removed = procs.write().ok().and_then(|mut guard| guard.remove(&hwnd));
    if let Some(old_proc) = removed {
        if old_proc != 0 && old_proc != custom_proc {
            unsafe {
                let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
                if windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(hwnd_ptr) != 0 {
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        hwnd_ptr,
                        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_WNDPROC,
                        old_proc,
                    );
                }
            }
        }
        println!(
            "[cleanup_plugin_window_styles] 已还原 HWND {} 的 WndProc",
            hwnd
        );
    }
}

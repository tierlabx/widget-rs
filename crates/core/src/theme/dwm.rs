use super::types::SurfaceMode;
use gpui::Rgba;

/// 读取 Windows 系统应用是否为深色模式（HKCU AppsUseLightTheme == 0）
pub fn read_windows_apps_use_dark_theme() -> bool {
    #[cfg(target_os = "windows")]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        {
            if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return val == 0;
            }
        }
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

/// 读取 Windows 系统主题强调色（HKCU DWM ColorizationColor，ARGB u32）
pub fn read_windows_accent_color() -> Option<Rgba> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let key = hkcu.open_subkey("Software\\Microsoft\\Windows\\DWM").ok()?;
        let argb: u32 = key.get_value("ColorizationColor").ok()?;
        let r = ((argb >> 16) & 0xff) as f32 / 255.0;
        let g = ((argb >> 8) & 0xff) as f32 / 255.0;
        let b = (argb & 0xff) as f32 / 255.0;
        Some(Rgba { r, g, b, a: 1.0 })
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// 动态切换指定桌面小组件窗口的 Windows DWM 背景材质（无需销毁重建窗口）
///
/// - `PureTransparent` / `Solid`（或关闭模糊时）：关闭 DWM SystemBackdrop 与 Acrylic 合成
/// - `Blurred`（且允许模糊）：启用 DWM Acrylic 模糊背景
pub fn apply_window_surface_mode(hwnd: isize, mode: SurfaceMode, blur_enabled: bool) {
    if hwnd == 0 {
        return;
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
        };
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        use windows_sys::Win32::UI::Controls::MARGINS;

        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMSBT_NONE: i32 = 1;

        #[repr(C)]
        struct AccentPolicy {
            accent_state: i32,
            accent_flags: i32,
            gradient_color: u32,
            animation_id: i32,
        }

        #[repr(C)]
        struct WindowCompositionAttribData {
            attrib: i32,
            pv_data: *mut c_void,
            cb_data: usize,
        }

        const WCA_ACCENT_POLICY: i32 = 19;
        const ACCENT_DISABLED: i32 = 0;

        let _ = (mode, blur_enabled);
        let hwnd_ptr = hwnd as HWND;

        // SAFETY: hwnd_ptr 来源于已注册的有效顶层窗口句柄，所有传入 DWM / user32 的结构体
        // 均按 Win32 ABI 布局且在调用期间保持有效。
        // GPUI 的 WS_POPUP 小组件窗口依赖 DirectComposition 逐像素 Alpha 透明实现圆角与半透明玻璃，
        // 强制开启 DWMSBT_TRANSIENTWINDOW / ACCENT_ENABLE_ACRYLICBLURBEHIND 会在圆角外渲染黑色矩形底板，
        // 因此统一保持 DWM Backdrop 关闭，由 GPUI 渲染层精确控制半透明与纯透明外观。
        unsafe {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd_ptr, &margins);

            let backdrop_type = DWMSBT_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd_ptr,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop_type as *const i32).cast::<c_void>(),
                std::mem::size_of::<i32>() as u32,
            );

            let user32 = GetModuleHandleW(windows_sys::core::w!("user32.dll"));
            if !user32.is_null() {
                let proc = GetProcAddress(
                    user32,
                    windows_sys::core::s!("SetWindowCompositionAttribute"),
                );
                if let Some(func) = proc {
                    type SetWcaFn =
                        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;
                    let set_wca: SetWcaFn = std::mem::transmute(func);
                    let mut policy = AccentPolicy {
                        accent_state: ACCENT_DISABLED,
                        accent_flags: 0,
                        gradient_color: 0,
                        animation_id: 0,
                    };
                    let mut data = WindowCompositionAttribData {
                        attrib: WCA_ACCENT_POLICY,
                        pv_data: (&mut policy as *mut AccentPolicy).cast::<c_void>(),
                        cb_data: std::mem::size_of::<AccentPolicy>(),
                    };
                    let _ = set_wca(hwnd_ptr, &mut data);
                }
            }
        }
    }
}

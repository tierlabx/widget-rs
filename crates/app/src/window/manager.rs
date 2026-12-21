use gpui::*;
use std::collections::HashMap;
use widget_core::AppConfig;
use widget_ui::main_window::MainWindow;

use crate::config::store::Store;

/// 窗口管理器
///
/// 负责全局窗口的状态管理、插件窗口位置的读写、可见性控制、以及应用 Windows 平台相关的窗口效果（如置顶、鼠标穿透、防最小化等）。
pub struct WindowManager {
    /// 主窗口的句柄引用，可能尚未初始化
    pub main_window: Option<WindowHandle<gpui_component::Root>>,
    /// 主窗口的 Win32 HWND（提取后单独存储，避免后续操作时产生不必要的生命周期或借用嵌套）
    pub main_hwnd: isize,
    /// 注册的所有插件窗口：插件 ID 映射到 (窗口泛型句柄, Win32 HWND, Owner HWND)
    pub widget_windows: HashMap<String, (AnyWindowHandle, isize, isize)>,
    /// 全局应用是否可见的状态标志
    pub is_visible: bool,
}

impl Global for WindowManager {}

/// 延迟触发堆内存回收（等待 GPUI 窗口彻底 drop 后归还闲置页）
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

impl WindowManager {
    /// 初始化窗口管理器并在非静默启动或显式指定打开面板时创建主控制面板窗口
    pub fn init(cx: &mut App, force_open_panel: bool) {
        let mut plugin_loaded = std::collections::HashMap::new();
        let mut plugin_enabled = std::collections::HashMap::new();

        if let Some(config) = cx.try_global::<AppConfig>() {
            for (id, plugin_cfg) in &config.plugins {
                plugin_loaded.insert(id.clone(), plugin_cfg.loaded);
                plugin_enabled.insert(id.clone(), plugin_cfg.enabled);
            }
        }

        let silent_start = cx
            .try_global::<AppConfig>()
            .map(|c| c.silent_start)
            .unwrap_or(false);

        cx.set_global(widget_core::UIState {
            is_visible: false,
            is_edit_mode: false,
            plugin_loaded,
            plugin_enabled,
        });
        cx.set_global(Self {
            main_window: None,
            main_hwnd: 0,
            widget_windows: HashMap::new(),
            is_visible: false,
        });

        if !silent_start || force_open_panel {
            Self::open_main_window(cx);
        }
    }

    /// 按需打开主控制面板窗口（若窗口已存在则激活恢复，否则新建）
    pub fn open_main_window(cx: &mut App) -> bool {
        let (existing_handle, existing_hwnd) = cx
            .try_global::<Self>()
            .map(|wm| (wm.main_window, wm.main_hwnd))
            .unwrap_or((None, 0));

        if existing_handle.is_some()
            && existing_hwnd != 0
            && unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(existing_hwnd as _) != 0
            }
        {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
                };
                let hwnd = existing_hwnd as windows_sys::Win32::Foundation::HWND;
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
            cx.update_global::<Self, _>(|wm, _| {
                wm.is_visible = true;
            });
            cx.update_global::<widget_core::UIState, _>(|s, _| {
                s.is_visible = true;
            });
            crate::lifecycle::wake_tray_loop();
            return true;
        }

        cx.update_global::<Self, _>(|wm, _| {
            wm.main_window = None;
            wm.main_hwnd = 0;
            wm.is_visible = false;
        });

        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: None,
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_background: WindowBackgroundAppearance::Transparent,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1200.0), px(800.0)),
                cx,
            ))),
            ..Default::default()
        };

        let Ok(window) = cx.open_window(options, |window, cx| {
            // 系统级关闭（Alt+F4 / WM_CLOSE / 任务栏关闭）时同步清理句柄并允许真销毁释放显存与内存
            window.on_window_should_close(cx, |_win, cx| {
                cx.update_global::<Self, _>(|wm, _| {
                    wm.main_window = None;
                    wm.main_hwnd = 0;
                    wm.is_visible = false;
                });
                cx.update_global::<widget_core::UIState, _>(|s, _| {
                    s.is_visible = false;
                });
                widget_ui::release_idle_ui_caches(cx);
                crate::lifecycle::wake_tray_loop();
                schedule_memory_trim(cx, 250);
                schedule_memory_trim(cx, 1200);
                true
            });
            let view = cx.new(|_| MainWindow::new());
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        }) else {
            return false;
        };

        let mut main_hwnd = 0isize;
        let _ = window.update(cx, |_, win, _| {
            use raw_window_handle::HasWindowHandle;
            if let Ok(wh) = win.window_handle() {
                if let raw_window_handle::RawWindowHandle::Win32(h) = wh.as_raw() {
                    main_hwnd = h.hwnd.get();
                }
            }
        });

        if main_hwnd != 0 {
            println!("[main] 主窗口 HWND = {}", main_hwnd);
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(main_hwnd as _);
            }
        }

        cx.update_global::<Self, _>(|wm, _| {
            wm.main_window = Some(window);
            wm.main_hwnd = main_hwnd;
            wm.is_visible = true;
        });
        cx.update_global::<widget_core::UIState, _>(|s, _| {
            s.is_visible = true;
        });
        crate::lifecycle::wake_tray_loop();
        true
    }

    /// 真销毁主控制面板窗口，释放 D3D11 SwapChain 与视图树并在随后归还闲置堆内存
    pub fn close_main_window(cx: &mut App) {
        let handle = cx.update_global::<Self, _>(|wm, _| {
            wm.main_hwnd = 0;
            wm.is_visible = false;
            wm.main_window.take()
        });
        cx.update_global::<widget_core::UIState, _>(|s, _| {
            s.is_visible = false;
        });
        if let Some(h) = handle {
            let _ = h.update(cx, |_, win, _| {
                win.remove_window();
            });
        }
        widget_ui::release_idle_ui_caches(cx);
        crate::lifecycle::wake_tray_loop();
        schedule_memory_trim(cx, 250);
        schedule_memory_trim(cx, 1200);
    }

    /// 切换主控制面板：可见时真销毁释放资源，关闭或最小化时打开/恢复
    pub fn toggle_main_window(cx: &mut App) -> bool {
        let (has_handle, hwnd) = cx
            .try_global::<Self>()
            .map(|wm| (wm.main_window.is_some(), wm.main_hwnd))
            .unwrap_or((false, 0));

        let is_currently_visible = has_handle
            && hwnd != 0
            && unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, IsWindow, IsWindowVisible,
                };
                let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
                IsWindow(hwnd_ptr) != 0 && IsWindowVisible(hwnd_ptr) != 0 && IsIconic(hwnd_ptr) == 0
            };

        if is_currently_visible {
            Self::close_main_window(cx);
            false
        } else {
            Self::open_main_window(cx)
        }
    }

    /// 注册插件窗口
    ///
    /// 将插件窗口记录到 `widget_windows` 字典中。初始时以 0 作为 HWND 占位，待窗口就绪后填入真实句柄。
    pub fn register_widget_window(&mut self, id: &str, handle: AnyWindowHandle) {
        self.widget_windows.insert(id.to_string(), (handle, 0, 0));
    }

    /// 移除插件窗口记录。
    ///
    /// 注意：`owner_hwnd` 指向系统桌面宿主（`Progman`/`WorkerW`），绝不可对其调用 `DestroyWindow`。
    pub fn remove_widget_window(&mut self, id: &str) {
        if let Some((_, _, owner_hwnd)) = self.widget_windows.remove(id) {
            println!(
                "[WindowManager] 已移除插件 {} 窗口记录（保留系统桌面宿主 HWND: {}）",
                id, owner_hwnd
            );
        }
    }

    /// 保存所有插件的当前屏幕位置和尺寸到配置文件
    ///
    /// 通过 GPUI 内部方法读取逻辑位置（DIPs），确保位置在不同 DPI 缩放下依然准确。
    pub fn save_all_plugin_bounds(&self, cx: &mut App, store: &Store) {
        let mut config = cx.try_global::<AppConfig>().cloned().unwrap_or_default();

        // 循环外一次性枚举显示器与拓扑指纹，避免对每个插件重复调用 EnumDisplayMonitors
        let monitors = widget_core::enumerate_monitors();
        let topo_key = (!monitors.is_empty()).then(|| widget_core::monitor_topology_key(&monitors));

        for (id, (handle, hwnd, _owner)) in &self.widget_windows {
            // 使用 GPUI 内部方法获取逻辑位置（DIPs），确保与 spawn_window 时的 px(x) 保持一致
            // 这会自动处理 DPI 缩放问题
            if let Ok(bounds) = handle.update(cx, |_, window, _| window.bounds()) {
                let mut x: f32 = bounds.origin.x.into();
                let mut y: f32 = bounds.origin.y.into();
                let mut width: f32 = bounds.size.width.into();
                let mut height: f32 = bounds.size.height.into();

                let scale = handle
                    .update(cx, |_, window, _| window.scale_factor())
                    .unwrap_or(1.0);

                // 优先使用物理扩展帧边界来修正由于 WS_THICKFRAME 及阴影引起的 GPUI 偏差
                let mut actual_scale = scale;
                let mut phys_x = 0;
                let mut phys_y = 0;
                let mut phys_w = 0;
                let mut phys_h = 0;
                if *hwnd != 0 {
                    let (log_x, log_y, log_w, log_h, ascl, px, py, pw, ph) =
                        crate::window::platform::windows::get_window_bounds(*hwnd, scale);
                    x = log_x;
                    y = log_y;
                    width = log_w;
                    height = log_h;
                    actual_scale = ascl;
                    phys_x = px;
                    phys_y = py;
                    phys_w = pw;
                    phys_h = ph;
                }

                let config_for_id = config.plugins.get(id).cloned();
                let plugin_cfg = config_for_id.unwrap_or(widget_core::PluginConfig {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                    scale: 1.0,
                    phys_x: 0,
                    phys_y: 0,
                    phys_w: 0,
                    phys_h: 0,
                    always_on_top: false,
                    mouse_passthrough: false,
                    pinned_to_desktop: false,
                    loaded: true,
                    enabled: true,
                    theme_override: None,
                });
                let entry = config.plugins.entry(id.to_string()).or_insert(plugin_cfg);
                // 逻辑坐标由 get_window_bounds 计算（GetWindowRect / actual_scale），
                // 与 resolve_plugin_bounds 的 phys/target_scale 公式完全对称：
                // 保存：log = GetWindowRect / actual_scale
                // 还原：GPUI px(log) × target_scale → 回到原始物理坐标
                entry.x = x;
                entry.y = y;
                entry.width = width;
                entry.height = height;
                entry.scale = actual_scale;
                entry.loaded = true;

                // 同时保存物理像素坐标（用于 SetWindowPos 精确恢复）
                if *hwnd != 0 {
                    entry.phys_x = phys_x;
                    entry.phys_y = phys_y;
                    entry.phys_w = phys_w;
                    entry.phys_h = phys_h;
                }

                let snap = widget_core::WidgetBoundsSnapshot::from(&*entry);
                if let Some(ref key) = topo_key {
                    config
                        .monitor_layouts
                        .entry(key.clone())
                        .or_default()
                        .insert(id.to_string(), snap);
                }

                println!(
                    "[WindowManager] 保存插件 {} 逻辑: ({}, {}) {}x{} scale={} 物理: ({}, {}) {}x{}",
                    id, entry.x, entry.y, width, height, actual_scale,
                    entry.phys_x, entry.phys_y, entry.phys_w, entry.phys_h
                );
            }
        }

        // 写回全局状态
        cx.set_global(config.clone());
        store.save_config(&config);
    }

    /// 将所有离屏或超出工作区的插件窗口归位到最近的有效显示器工作区内
    ///
    /// 在收到 `WM_DISPLAYCHANGE`（显示器接入/拔出/分辨率变更）后调用，
    /// 防止插件永久隐藏在不再存在的副屏坐标处。
    ///
    /// 策略：
    /// - 若窗口仍在某显示器工作区内 → 无需操作
    /// - 若窗口完全离屏（副屏已拔除）→ `find_best_monitor` 回退到主屏，`clamp_to_work_area` 归位
    pub fn reposition_all_to_valid_screens(&self, cx: &mut App) {
        crate::window::reposition::reposition_all_to_valid_screens(&self.widget_windows, cx);
    }
}

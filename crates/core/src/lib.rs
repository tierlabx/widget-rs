mod callbacks;
pub mod http;
pub mod http_post;
pub mod js_plugin;
pub mod marketplace;
pub mod monitor;
pub mod paths;
mod settings_window;
pub mod theme;
mod widget_window;
mod window_ops;

pub use callbacks::*;
pub use js_plugin::{
    ensure_shell_runtime, get_shell_runtime, init_shell, refresh_shell_capabilities,
};

pub use monitor::{
    adapt_bounds_for_monitor, clamp_to_work_area, enumerate_monitors, find_best_monitor,
    find_primary_monitor, get_saved_physical_bounds, monitor_topology_key, resolve_plugin_bounds,
    resolve_plugin_window_bounds, MonitorInfo, Rect, ResolvedPluginBounds, WidgetBoundsSnapshot,
};

pub use paths::{
    extension_dirs_generation, get_all_extension_dirs, get_app_icon_path, get_cache_dir,
    get_data_dir, get_downloads_cache_dir, get_extensions_dir, get_log_dir,
    get_marketplace_cache_path, get_project_dirs, invalidate_extension_dirs_cache,
};
pub use settings_window::{
    default_settings_window_options, render_settings_shell, render_settings_titlebar,
    settings_card, settings_section_header,
};
pub use widget_window::{
    default_widget_window_options, default_widget_window_options_blurred,
    default_widget_window_options_themed, WidgetContent, WidgetWindow,
};
pub use window_ops::*;

use gpui::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

/// 原生级别的全局编辑模式状态，供 WindowProc 直接读取
pub static NATIVE_EDIT_MODE: AtomicBool = AtomicBool::new(false);

fn default_true() -> bool {
    true
}

fn default_scale() -> f32 {
    1.0
}

/// 单个插件的位置与大小配置
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginConfig {
    /// GPUI 逻辑坐标（仅用于近似创建窗口）
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// 保存时所在显示器的 DPI 缩放比例（用于跨 DPI 显示器恢复时纠偏）
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// 物理像素坐标（用于 SetWindowPos 精确恢复位置）
    #[serde(default)]
    pub phys_x: i32,
    #[serde(default)]
    pub phys_y: i32,
    #[serde(default)]
    pub phys_w: i32,
    #[serde(default)]
    pub phys_h: i32,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default)]
    pub mouse_passthrough: bool,
    #[serde(default)]
    pub pinned_to_desktop: bool,
    #[serde(default = "default_true")]
    pub loaded: bool,
    #[serde(default)]
    pub enabled: bool,
    /// 单插件可选主题/材质覆写
    #[serde(default)]
    pub theme_override: Option<theme::PluginThemeOverride>,
}

/// 应用全局配置（可被序列化存储）
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AppConfig {
    #[serde(default)]
    pub auto_start: bool,
    /// 启动时静默运行（不自动弹出控制面板）
    #[serde(default)]
    pub silent_start: bool,
    /// 应用启动时自动检查新版本
    #[serde(default = "default_true")]
    pub auto_check_update: bool,
    /// 自定义插件市场索引 URL（留空则使用官方默认源及国内加速镜像）
    #[serde(default)]
    pub marketplace_url: String,
    /// 全局主题与皮肤配置
    #[serde(default)]
    pub theme: theme::ThemeConfig,
    /// 各插件位置，键为插件 ID，例如 "sticky_widget"
    #[serde(default)]
    pub plugins: HashMap<String, PluginConfig>,
    /// 按显示器拓扑指纹隔离保存的布局快照（拔插外接显示器/重启时自动切换对应布局，互不覆盖）
    #[serde(default)]
    pub monitor_layouts: HashMap<String, HashMap<String, WidgetBoundsSnapshot>>,
    /// 插件自定义数据
    #[serde(default)]
    pub plugin_data: HashMap<String, serde_json::Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            silent_start: false,
            auto_check_update: true,
            marketplace_url: String::new(),
            theme: theme::ThemeConfig::default(),
            plugins: HashMap::new(),
            monitor_layouts: HashMap::new(),
            plugin_data: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn get_plugin_data<T: serde::de::DeserializeOwned>(&self, plugin_id: &str) -> Option<T> {
        self.plugin_data
            .get(plugin_id)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    pub fn set_plugin_data<T: serde::Serialize>(&mut self, plugin_id: &str, data: &T) {
        if let Ok(value) = serde_json::to_value(data) {
            self.plugin_data.insert(plugin_id.to_string(), value);
        }
    }
}

impl Global for AppConfig {}

#[derive(Default)]
struct PendingSaveState {
    latest: Option<AppConfig>,
    running: bool,
}

static PENDING_SAVE: std::sync::Mutex<PendingSaveState> = std::sync::Mutex::new(PendingSaveState {
    latest: None,
    running: false,
});

/// 保证后台保存循环异常退出时重置 running 标记
struct SaveRunningGuard {
    finished_cleanly: bool,
}

impl Drop for SaveRunningGuard {
    fn drop(&mut self) {
        if !self.finished_cleanly {
            if let Ok(mut state) = PENDING_SAVE.lock() {
                state.running = false;
            }
        }
    }
}

/// 立即落盘：使用单飞合并策略在后台线程串行写入最新配置，避免高并发克隆与线程堆膨胀
/// 在任何 GPUI 事件处理器（subscribe/listener）内都可安全调用
pub fn save_config_now(cx: &mut App) {
    // 1. 短暂借用并克隆快照与保存回调，随即释放 GPUI 全局借用
    let config = match cx.try_global::<AppConfig>() {
        Some(c) => c.clone(),
        None => return,
    };
    let save_fn = match cx.try_global::<SaveCallback>() {
        Some(cb) => cb.0.clone(),
        None => return,
    };

    // 2. 写入最新快照；若已有后台写盘任务在运行则直接合并，不重复派发任务
    let should_spawn = {
        let Ok(mut state) = PENDING_SAVE.lock() else {
            return;
        };
        state.latest = Some(config);
        if state.running {
            false
        } else {
            state.running = true;
            true
        }
    };

    if !should_spawn {
        return;
    }

    // 3. 同一时刻最多一个后台任务循环消费最新快照，并在落盘后归还后台线程闲置堆内存
    cx.background_executor()
        .spawn(async move {
            let mut guard = SaveRunningGuard {
                finished_cleanly: false,
            };
            loop {
                let next = {
                    let Ok(mut state) = PENDING_SAVE.lock() else {
                        break;
                    };
                    match state.latest.take() {
                        Some(cfg) => cfg,
                        None => {
                            state.running = false;
                            guard.finished_cleanly = true;
                            break;
                        }
                    }
                };
                save_fn(&next);
                trim_process_memory();
            }
        })
        .detach();
}

pub fn save_bounds_now(cx: &mut App) {
    if let Some(cb) = cx.try_global::<SaveBoundsCallback>() {
        let cb = cb.0.clone();
        cb(cx);
    }
}

/// UI 运行时状态（不持久化）
pub struct UIState {
    pub is_visible: bool,
    pub is_edit_mode: bool,
    /// 每个插件的加载状态，键为插件 ID
    pub plugin_loaded: HashMap<String, bool>,
    /// 每个插件的启用状态，键为插件 ID
    pub plugin_enabled: HashMap<String, bool>,
}

impl UIState {
    /// 获取插件的加载状态（默认为 true）
    pub fn is_plugin_loaded(&self, plugin_id: &str) -> bool {
        *self.plugin_loaded.get(plugin_id).unwrap_or(&true)
    }

    /// 获取插件的启用状态（默认关闭，需用户在控制面板主动启用）
    pub fn is_plugin_enabled(&self, plugin_id: &str) -> bool {
        *self.plugin_enabled.get(plugin_id).unwrap_or(&false)
    }
}

impl Global for UIState {}

/// 插件 trait
pub trait Plugin: Send + Sync {
    fn id(&self) -> &str;

    fn name(&self) -> &str {
        self.id()
    }

    fn description(&self) -> &str {
        ""
    }

    fn icon(&self) -> gpui_component::IconName {
        gpui_component::IconName::WindowMaximize
    }

    fn version(&self) -> &str {
        "v1.0.0"
    }

    fn author(&self) -> &str {
        "官方 (内置)"
    }

    fn estimated_memory(&self) -> usize {
        0
    }

    /// 是否为外部动态扩展插件（默认为 false）
    fn is_external(&self) -> bool {
        false
    }

    /// 外部扩展插件所在本地目录（内置原生插件返回 None）
    fn root_dir(&self) -> Option<std::path::PathBuf> {
        None
    }

    #[allow(unused_variables)]
    fn on_load(&self, cx: &mut App) {}

    fn spawn_window(&self, cx: &mut App) -> AnyWindowHandle;

    #[allow(unused_variables)]
    fn on_unload(&self, cx: &mut App) {}

    #[allow(unused_variables)]
    fn build_settings_window(&self, cx: &mut App) {}

    /// 插件是否拥有独立的设置弹窗，默认为 false
    fn has_settings(&self) -> bool {
        false
    }
}

#[derive(Clone)]
pub struct PluginMetadata {
    pub id: SharedString,
    pub name: SharedString,
    pub description: SharedString,
    pub icon: gpui_component::IconName,
    pub version: SharedString,
    pub author: SharedString,
    pub estimated_memory: usize,
    pub has_settings: bool,
    pub is_external: bool,
    pub root_dir: Option<std::path::PathBuf>,
}

pub struct PluginList(pub Vec<PluginMetadata>);

impl Global for PluginList {}

// ─── 线程安全 HWND 存储 ────────────────────────────────────────────────────────
// 进程级安全存储，支持多线程与 GPUI 异步上下文精准访问

static PLUGIN_HWNDS: std::sync::RwLock<Option<HashMap<String, isize>>> =
    std::sync::RwLock::new(None);
static ALL_PLUGIN_HWND_LIST: std::sync::RwLock<Vec<isize>> = std::sync::RwLock::new(Vec::new());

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

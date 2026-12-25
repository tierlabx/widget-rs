use anyhow::Result;
use gpui::{App, Global};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};

use super::config_store::{
    bump_js_config_revision, read_plugin_config_for_dir, validate_plugin_id,
    write_plugin_config_to_dir,
};
use super::manifest::JsWidgetManifest;
use super::permissions::{parse_permissions, ParsedPermissions};
use super::system_stats::read_system_stats;

/// 全局 gpui-shell 运行时弱引用容器：当所有 JS 小组件窗口均销毁时自动释放 QuickJS 与 JIT 内存
#[derive(Clone)]
struct GlobalShellRuntime(Weak<gpui_shell::ShellRuntime>);

impl Global for GlobalShellRuntime {}

static SHELL_HOST_INIT: AtomicBool = AtomicBool::new(false);

/// 标准 `widget-rs` 宿主模块 TypeScript 声明（同步供运行时与 `widget-rs.d.ts` 使用）
pub const WIDGET_RS_DECLARATIONS: &str = r#"
export interface WidgetThemeSnapshot {
    skin_id: string;
    is_dark: boolean;
    surface_mode: "solid" | "blurred" | "pure_transparent";
    bg_base: string;
    bg_card: string;
    border: string;
    accent: string;
    text_primary: string;
    text_secondary: string;
    text_muted: string;
    radius_card: number;
    radius_control: number;
    font_family: string;
}

export interface SystemStatsSnapshot {
    cpu_percent: number;
    memory_used_mb: number;
    memory_total_mb: number;
    memory_percent: number;
    uptime_secs: number;
}

export function version(): string;
export function app_name(): string;
export function get_theme(): WidgetThemeSnapshot;
export function read_config(plugin_id?: string): string;
export function write_config(arg0: string, arg1?: string): boolean;
export function open_url(url: string): boolean;
export function write_clipboard(text: string): boolean;
export function notify(title: string, body: string): boolean;
export function get_system_stats(): SystemStatsSnapshot | null;
"#;

/// 初始化 gpui-shell 脚本引擎并注册到全局应用上下文
pub fn init_shell(cx: &mut App) -> Result<Rc<gpui_shell::ShellRuntime>> {
    if !SHELL_HOST_INIT.swap(true, Ordering::AcqRel) {
        gpui_shell::init(cx);
    }

    // 每次重建默认收紧为最小权限集，插件加载时通过单实例 Policy 授予各自专属能力
    refresh_shell_capabilities();

    let runtime = gpui_shell::ShellRuntime::new(cx)?;
    runtime.set_editor_files(false);
    cx.set_global(GlobalShellRuntime(Rc::downgrade(&runtime)));

    Ok(runtime)
}

/// 从全局 App 上下文中获取已初始化且尚未释放的 gpui-shell 运行时实例
pub fn get_shell_runtime(cx: &App) -> Option<Rc<gpui_shell::ShellRuntime>> {
    cx.try_global::<GlobalShellRuntime>()
        .and_then(|g| g.0.upgrade())
}

/// 确保 gpui-shell 脚本引擎已按需懒加载初始化
pub fn ensure_shell_runtime(cx: &mut App) -> Result<Rc<gpui_shell::ShellRuntime>> {
    if let Some(runtime) = get_shell_runtime(cx) {
        return Ok(runtime);
    }
    init_shell(cx)
}

/// 刷新默认兜底能力（默认全空；每个 JS 插件在开窗加载时使用各自冻结的独立 Policy 隔离）
pub fn refresh_shell_capabilities() {
    gpui_shell::set_capabilities(gpui_shell::Capabilities::new());
    gpui_shell::policy::set_default(gpui_shell::policy::Policy::new());
}

/// 构造当前小组件主题色板的 `HostValue` 快照
pub fn build_theme_host_value() -> gpui_shell::HostValue {
    let p = crate::theme::current_widget_palette();
    let surface_mode = match p.surface_mode {
        crate::theme::SurfaceMode::Solid => "solid",
        crate::theme::SurfaceMode::Blurred => "blurred",
        crate::theme::SurfaceMode::PureTransparent => "pure_transparent",
    };
    let skin_id = gpui_shell::with_current_app(|cx| crate::theme::active_theme(cx).skin_id)
        .unwrap_or_else(|| "abyss_glass".into());

    gpui_shell::HostObject::new()
        .field("skin_id", skin_id.as_ref())
        .field("is_dark", p.is_dark)
        .field("surface_mode", surface_mode)
        .field("bg_base", crate::theme::format_hex_color(p.bg_base))
        .field("bg_card", crate::theme::format_hex_color(p.bg_surface))
        .field("border", crate::theme::format_hex_color(p.border))
        .field("accent", crate::theme::format_hex_color(p.accent))
        .field(
            "text_primary",
            crate::theme::format_hex_color(p.text_primary),
        )
        .field(
            "text_secondary",
            crate::theme::format_hex_color(p.text_secondary),
        )
        .field("text_muted", crate::theme::format_hex_color(p.text_muted))
        .field("radius_card", p.shape.radius_card as f64)
        .field("radius_control", p.shape.radius_control as f64)
        .field("font_family", p.font_family())
        .into()
}

/// 为单个 JS 插件构建绑定自身身份、根目录与权限清单的隔离 `Policy`
pub fn build_plugin_policy(manifest: &JsWidgetManifest) -> gpui_shell::policy::Policy {
    let perms = parse_permissions(&manifest.permissions);
    let caps = perms.to_capabilities();
    let host_module = build_plugin_host_module(
        manifest.id.clone(),
        manifest.root_dir.clone(),
        manifest.settings.clone(),
        perms,
    );

    let policy = gpui_shell::policy::Policy::new()
        .with_application(&manifest.id)
        .with_capabilities(caps);

    match policy.with_host_module(host_module) {
        Ok(p) => p,
        Err(err) => {
            eprintln!(
                "[JsPlugin] 插件 {} 注册 widget-rs 宿主模块失败: {}",
                manifest.id, err
            );
            gpui_shell::policy::Policy::new().with_application(&manifest.id)
        }
    }
}

fn build_plugin_host_module(
    plugin_id: String,
    root_dir: PathBuf,
    default_settings: serde_json::Value,
    perms: ParsedPermissions,
) -> gpui_shell::HostModule {
    let read_id = plugin_id.clone();
    let read_dir = root_dir.clone();
    let write_id = plugin_id.clone();
    let write_dir = root_dir;
    let notify_title_fallback = plugin_id;

    gpui_shell::HostModule::new("widget-rs")
        .declarations(WIDGET_RS_DECLARATIONS)
        .function("version", |_| {
            Ok(gpui_shell::HostValue::from(env!("CARGO_PKG_VERSION")))
        })
        .function("app_name", |_| Ok(gpui_shell::HostValue::from("widget-rs")))
        .function("get_theme", |_| Ok(build_theme_host_value()))
        .function("read_config", move |args| {
            let requested = args.get(0).and_then(|v| v.as_str()).unwrap_or("").trim();
            if !requested.is_empty() && (!validate_plugin_id(requested) || requested != read_id) {
                return Ok(gpui_shell::HostValue::from("{}"));
            }
            Ok(gpui_shell::HostValue::from(read_plugin_config_for_dir(
                &read_dir,
                &default_settings,
            )))
        })
        .function("write_config", move |args| {
            let (requested_id, raw_json) = match (args.get(0), args.get(1)) {
                (Some(gpui_shell::HostValue::Str(id)), Some(gpui_shell::HostValue::Str(json))) => {
                    (id.as_str(), json.as_str())
                }
                (Some(gpui_shell::HostValue::Str(json)), None) => {
                    (write_id.as_str(), json.as_str())
                }
                _ => return Ok(gpui_shell::HostValue::from(false)),
            };
            if !validate_plugin_id(requested_id) || requested_id != write_id {
                return Ok(gpui_shell::HostValue::from(false));
            }
            let ok = write_plugin_config_to_dir(&write_dir, raw_json).is_ok();
            if ok {
                let id_owned = write_id.clone();
                let _ = gpui_shell::with_current_app(|cx| {
                    bump_js_config_revision(cx, &id_owned);
                });
            }
            Ok(gpui_shell::HostValue::from(ok))
        })
        .function("open_url", move |args| {
            if !perms.allow_open_url {
                return Ok(gpui_shell::HostValue::from(false));
            }
            let Some(url) = args.get(0).and_then(|v| v.as_str()) else {
                return Ok(gpui_shell::HostValue::from(false));
            };
            if !gpui_shell::is_openable_url(url) {
                return Ok(gpui_shell::HostValue::from(false));
            }
            spawn_open_url(url);
            Ok(gpui_shell::HostValue::from(true))
        })
        .function("write_clipboard", move |args| {
            if !perms.allow_clipboard_write {
                return Ok(gpui_shell::HostValue::from(false));
            }
            let Some(text) = args.get(0).and_then(|v| v.as_str()) else {
                return Ok(gpui_shell::HostValue::from(false));
            };
            if text.len() > super::config_store::MAX_CONFIG_BYTES {
                return Ok(gpui_shell::HostValue::from(false));
            }
            let text_owned = text.to_string();
            let written = gpui_shell::with_current_app(|cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text_owned));
                true
            })
            .unwrap_or(false);
            Ok(gpui_shell::HostValue::from(written))
        })
        .function("notify", move |args| {
            if !perms.allow_notify {
                return Ok(gpui_shell::HostValue::from(false));
            }
            let title = args
                .get(0)
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&notify_title_fallback)
                .to_string();
            let body = args
                .get(1)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            spawn_desktop_notification(title, body);
            Ok(gpui_shell::HostValue::from(true))
        })
        .function("get_system_stats", move |_| {
            if !perms.allow_system_stats {
                return Ok(gpui_shell::HostValue::Null);
            }
            let snap = read_system_stats();
            Ok(gpui_shell::HostObject::new()
                .field("cpu_percent", snap.cpu_percent)
                .field("memory_used_mb", snap.memory_used_mb as f64)
                .field("memory_total_mb", snap.memory_total_mb as f64)
                .field("memory_percent", snap.memory_percent)
                .field("uptime_secs", snap.uptime_secs as f64)
                .into())
        })
}

fn spawn_open_url(url: &str) {
    let url_owned = url.to_string();
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

            let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
            let target: Vec<u16> = OsStr::new(&url_owned)
                .encode_wide()
                .chain(Some(0))
                .collect();
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    target.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::process::Command::new("xdg-open")
                .arg(&url_owned)
                .spawn();
        }
    });
}

fn spawn_desktop_notification(title: String, body: String) {
    std::thread::spawn(move || {
        let icon_path = crate::get_app_icon_path();
        let icon_str = icon_path.to_string_lossy().to_string();
        let mut n = notify_rust::Notification::new();
        n.appname("桌面小部件 (widget-rs)")
            .summary(&title)
            .body(&body)
            .icon(&icon_str);
        #[cfg(target_os = "windows")]
        {
            n.app_id("tierlabx.widget-rs");
        }
        let _ = n.show();
    });
}

/// 生成供开发者工具使用的完整 `widget-rs` 类型声明片段
pub fn format_widget_rs_dts() -> String {
    format!(
        "declare module \"widget-rs\" {{\n{}\n}}\n",
        WIDGET_RS_DECLARATIONS.trim()
    )
}

/// 辅助函数：将目录归一化路径用于日志或调试
pub fn normalize_extension_root(dir: &Path) -> PathBuf {
    dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_widget_rs_dts_contains_v2_exports() {
        let dts = format_widget_rs_dts();
        for symbol in [
            "WidgetThemeSnapshot",
            "SystemStatsSnapshot",
            "get_theme",
            "read_config",
            "write_config",
            "open_url",
            "write_clipboard",
            "notify",
            "get_system_stats",
        ] {
            assert!(dts.contains(symbol), "缺少导出声明: {symbol}");
        }
    }

    #[test]
    fn test_build_plugin_policy_validates_host_module() {
        let manifest = JsWidgetManifest {
            id: "demo_plugin".to_string(),
            name: "Demo".to_string(),
            version: "1.0.0".to_string(),
            author: "tester".to_string(),
            description: String::new(),
            icon: "Clock".to_string(),
            entry: "main.js".to_string(),
            window: Default::default(),
            has_settings: false,
            settings_schema: Vec::new(),
            tags: Vec::new(),
            permissions: vec!["network:api.open-meteo.com".to_string()],
            homepage: None,
            settings: serde_json::json!({}),
            root_dir: std::env::temp_dir(),
        };
        let policy = build_plugin_policy(&manifest);
        assert_eq!(policy.application(), "demo_plugin");
    }
}

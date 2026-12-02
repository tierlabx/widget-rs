#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

extern "C" {
    fn mi_collect(force: bool);
}

mod assets;
mod config;
mod lifecycle;
mod plugin;
mod system;
mod tray;
mod updater;
mod window;

use config::Store;
use gpui::*;
use plugin::manager::PluginManager;
use std::sync::Arc;
use widget_core::AppConfig;
use window::manager::WindowManager;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--update-helper") {
        updater::run_helper(&args);
        return;
    }

    // 挂载 mimalloc 堆内存整理函数
    widget_core::register_memory_trim_fn(|| unsafe {
        mi_collect(true);
    });

    // 0. 初始化崩溃日志捕获机制（确保启动阶段及后续运行期的任何 panic/崩溃均能记录到本地文件）
    system::crash_handler::init_crash_handler();
    // 0.1 注册 Windows 原生 AUMID（确保系统通知与任务栏识别为 "桌面小部件 (widget-rs)"）
    system::aumid::init_app_user_model_id();

    // 1. 初始化存储和加载配置
    let store = Arc::new(Store::new());
    let mut app_config = store.load_config();
    // println!("[main] 已加载配置: {:?}", app_config);

    system::autostart::sync_auto_start_with_registry(&mut app_config, &store);

    // 2. 初始化插件管理器并注册内置小组件
    let mut pm = PluginManager::new();
    plugin::registry::register_all_plugins(&mut pm);

    // 2.1 扫描并注册外部 JS 扩展小组件
    let extensions = plugin::extension_loader::scan_and_load_extensions();
    pm.register_external_plugins(extensions);

    let app = gpui_kit::application()
        .with_quit_mode(gpui::QuitMode::Explicit)
        .with_assets(assets::AppAssets);
    let store_for_app = Arc::clone(&store);

    app.run(move |cx| {
        // 初始化全局状态和组件资产
        gpui_kit::init(cx);
        // 全局启用深色主题（让所有 Input 输入框、文字、光标默认呈现纯白色）
        gpui_component::Theme::change(gpui_component::ThemeMode::Dark, None, cx);
        // 将 gpui_component 和 gpui_base 的 Theme 默认背景色改为 100% 全透明，杜绝小组件窗口被刷上底板
        gpui_component::Theme::update(cx, |theme| {
            theme.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);
            theme.tokens.background = gpui::hsla(0.0, 0.0, 0.0, 0.0).into();
        });
        gpui_base::Theme::global_mut(cx).tokens.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);

        cx.set_global(app_config.clone());

        // 提取并存储全局 PluginList 元数据
        let metadata_list = pm.build_metadata_list();
        cx.set_global(widget_core::PluginList(metadata_list));

        // 注册打开外部扩展目录的回调
        cx.set_global(widget_core::OpenExtensionsDirCallback(std::sync::Arc::new(
            move |_cx: &mut App| {
                let ext_dir = widget_core::get_extensions_dir();
                let _ = std::process::Command::new("explorer").arg(&ext_dir).spawn();
            },
        )));

        // 注册重新扫描加载外部扩展的回调
        cx.set_global(widget_core::ReloadExtensionsCallback(std::sync::Arc::new(
            move |cx: &mut App| {
                widget_core::invalidate_extension_dirs_cache();
                let new_exts = plugin::extension_loader::scan_and_load_extensions();
                let meta_list = if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
                    pm.reload_external_plugins(new_exts);
                    let list = pm.build_metadata_list();
                    cx.set_global(pm);
                    list
                } else {
                    Vec::new()
                };
                if !meta_list.is_empty() {
                    cx.set_global(widget_core::PluginList(meta_list));
                }
            },
        )));

        // 注册关闭控制面板主窗口的回调：真销毁窗口并归还闲置内存
        cx.set_global(widget_core::CloseMainWindowCallback(std::sync::Arc::new(
            move |cx: &mut App| {
                WindowManager::close_main_window(cx);
            },
        )));

        // 注册更新状态桥接（异步任务通过此全局变量回传更新检查/下载状态）
        cx.set_global(widget_ui::MainWindowUpdateBridge {
            status: widget_ui::UpdateStatus::Idle,
            dismissed: false,
            update_window: None,
        });

        // 注册立即写盘回调，插件可调用 save_config_now(cx) 触发
        let store_for_save = Arc::clone(&store_for_app);
        cx.set_global(widget_core::SaveCallback(std::sync::Arc::new(
            move |cfg: &AppConfig| {
                store_for_save.save_config(cfg);
            },
        )));

        let store_for_bounds = Arc::clone(&store_for_app);
        cx.set_global(widget_core::SaveBoundsCallback(std::sync::Arc::new(
            move |cx: &mut App| {
                cx.update_global::<WindowManager, _>(|wm, cx| {
                    wm.save_all_plugin_bounds(cx, &store_for_bounds);
                });
            },
        )));

        cx.set_global(widget_core::TogglePluginCallback(std::sync::Arc::new(
            move |cx: &mut App, plugin_id: &str, loaded: bool| {
                if loaded {
                    if let Some(plugin) = cx.try_global::<PluginManager>().and_then(|pm| {
                        pm.get_plugins()
                            .iter()
                            .find(|p| p.id() == plugin_id)
                            .cloned()
                    }) {
                        println!(
                            "[TogglePluginCallback] plugin_id: {}, loaded: true",
                            plugin_id
                        );
                        plugin.on_load(cx);
                        window::plugin_lifecycle::spawn_plugin_window_and_bind(cx, plugin);
                    }
                } else {
                    println!(
                        "[TogglePluginCallback] plugin_id: {}, loaded: false",
                        plugin_id
                    );
                    window::plugin_lifecycle::destroy_plugin_window(cx, plugin_id, true);
                }
            },
        )));

        cx.set_global(widget_core::SetPluginVisibleCallback(std::sync::Arc::new(
            move |cx: &mut App, plugin_id: &str, visible: bool| {
                if visible {
                    if let Some(plugin) = cx.try_global::<PluginManager>().and_then(|pm| {
                        pm.get_plugins()
                            .iter()
                            .find(|p| p.id() == plugin_id)
                            .cloned()
                    }) {
                        window::plugin_lifecycle::spawn_plugin_window_and_bind(cx, plugin);
                    }
                } else {
                    window::plugin_lifecycle::destroy_plugin_window(cx, plugin_id, false);
                }
            },
        )));

        cx.set_global(widget_core::OpenPluginSettingsCallback(
            std::sync::Arc::new(move |cx: &mut App, plugin_id: &str| {
                if let Some(pm) = cx.try_global::<PluginManager>().cloned() {
                    if let Some(plugin) = pm.get_plugins().iter().find(|p| p.id() == plugin_id) {
                        plugin.build_settings_window(cx);
                    }
                }
            }),
        ));

        // 初始化窗口管理器，用于管理主窗口和所有插件窗口的生命周期和状态
        WindowManager::init(cx);

        // 初始化并仅对已加载且处于显示状态的小组件创建窗口（隐藏小组件延后至显示时再按需创建）
        let plugins = pm.get_plugins().to_vec();
        let plugin_states = cx
            .try_global::<widget_core::AppConfig>()
            .map(|c| {
                plugins
                    .iter()
                    .map(|p| {
                        let cfg = c.plugins.get(p.id());
                        (
                            cfg.map(|pc| pc.loaded).unwrap_or(true),
                            cfg.map(|pc| pc.enabled).unwrap_or(true),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![(true, true); plugins.len()]);

        for (plugin, (is_loaded, _)) in plugins.iter().zip(plugin_states.iter()) {
            if *is_loaded {
                plugin.on_load(cx);
            }
        }

        cx.update_global::<WindowManager, _>(|wm, cx| {
            for (plugin, (is_loaded, is_enabled)) in plugins.iter().zip(plugin_states.iter()) {
                if *is_loaded && *is_enabled {
                    let handle = plugin.spawn_window(cx);
                    wm.register_widget_window(plugin.id(), handle);
                }
            }
        });
        cx.set_global(pm);

        // 提取所有 HWND 并注册到 thread_local
        let store_for_hwnd = Arc::clone(&store_for_app);
        lifecycle::spawn_hwnd_polling_task(cx, store_for_hwnd);

        // 启动系统托盘与托盘菜单事件的独立轮询循环
        let tray_handles = match tray::setup_tray(app_config.silent_start) {
            Ok(handles) => Some(handles),
            Err(err) => {
                eprintln!("[main] 初始化系统托盘警告 (托盘可能不可用): {err}");
                None
            }
        };
        let store_for_tray = Arc::clone(&store_for_app);
        lifecycle::spawn_tray_polling_task(cx, tray_handles, store_for_tray);

        // 若开启了自动检查更新，则在后台异步发起新版本检查
        if app_config.auto_check_update {
            widget_ui::check_for_update(cx);
        }
    });
}

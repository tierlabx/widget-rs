#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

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
    system::memory::init_allocator_tuning();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--update-helper") {
        updater::run_helper(&args);
        return;
    }
    let force_open_panel = args.iter().any(|arg| arg == "--open-panel")
        || std::env::var("WIDGET_RS_OPEN_PANEL").is_ok_and(|v| v == "1");

    // 挂载多堆内存整理函数（mimalloc + SQLite 缓存收缩 + Win32 Process Heap 紧缩）
    widget_core::register_memory_trim_fn(system::memory::trim_current_thread_and_heaps);

    // 0. 初始化崩溃日志捕获机制（确保启动阶段及后续运行期的任何 panic/崩溃均能记录到本地文件）
    system::crash_handler::init_crash_handler();
    // 0.1 注册 Windows 原生 AUMID（确保系统通知与任务栏识别为 "桌面小部件 (widget-rs)"）
    system::aumid::init_app_user_model_id();

    // 1. 初始化存储和加载配置
    let store = Arc::new(Store::new());
    system::memory::register_store_shrink_hook(Arc::downgrade(&store));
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

        cx.set_global(app_config.clone());

        // 注册桌面小组件重绘同步回调（供主题热切换调用，脱离 App 可变借用后同步派发 WM_PAINT 强制刷新全部非激活桌面小组件）
        cx.set_global(widget_core::SyncWidgetSurfacesCallback(
            std::sync::Arc::new(
                move |cx: &mut App,
                      _default_surface: widget_core::theme::SurfaceMode,
                      _blur_enabled: bool| {
                    let refresh_targets: Vec<(gpui::AnyWindowHandle, isize)> = cx
                        .try_global::<WindowManager>()
                        .map(|wm| {
                            wm.widget_windows
                                .values()
                                .filter(|(_, hwnd, _)| *hwnd != 0)
                                .map(|(handle, hwnd, _)| (*handle, *hwnd))
                                .collect()
                        })
                        .unwrap_or_default();

                    if refresh_targets.is_empty() {
                        return;
                    }

                    // 切主题时不再重复调用 apply_window_surface_mode，避免反复变更 DWM/WCA 属性打断非激活 DirectComposition 合成；
                    // 改为先标记 GPUI 窗口脏，再在释放 AppCell 借用后的主 UI 线程同步派发 WM_PAINT 立即上屏。
                    cx.spawn(async move |cx| {
                        let hwnds: Vec<isize> = refresh_targets.iter().map(|(_, h)| *h).collect();
                        cx.update(|cx| {
                            for (handle, _) in refresh_targets {
                                let _ = handle.update(cx, |_, win, _| {
                                    win.refresh();
                                });
                            }
                        });

                        unsafe {
                            use windows_sys::Win32::Graphics::Gdi::{
                                RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW,
                            };
                            use windows_sys::Win32::UI::WindowsAndMessaging::{
                                IsWindow, IsWindowVisible,
                            };
                            for &hwnd in &hwnds {
                                let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
                                if IsWindow(hwnd_ptr) != 0 && IsWindowVisible(hwnd_ptr) != 0 {
                                    RedrawWindow(
                                        hwnd_ptr,
                                        std::ptr::null(),
                                        std::ptr::null_mut(),
                                        RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
                                    );
                                }
                            }
                        }

                        // 兜底重绘：若首次同步重绘恰好撞上嵌套绘制重入被 GPUI 暂缓，45ms 后再触发一次确保必然上屏
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(45))
                            .await;
                        unsafe {
                            use windows_sys::Win32::Graphics::Gdi::{
                                RedrawWindow, RDW_INVALIDATE, RDW_UPDATENOW,
                            };
                            use windows_sys::Win32::UI::WindowsAndMessaging::{
                                IsWindow, IsWindowVisible,
                            };
                            for hwnd in hwnds {
                                let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
                                if IsWindow(hwnd_ptr) != 0 && IsWindowVisible(hwnd_ptr) != 0 {
                                    RedrawWindow(
                                        hwnd_ptr,
                                        std::ptr::null(),
                                        std::ptr::null_mut(),
                                        RDW_INVALIDATE | RDW_UPDATENOW,
                                    );
                                }
                            }
                        }
                    })
                    .detach();
                },
            ),
        ));

        // 注册打开自定义主题目录回调
        cx.set_global(widget_core::OpenThemesDirCallback(std::sync::Arc::new(
            move |_cx: &mut App| {
                let dir = widget_core::theme::get_themes_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            },
        )));

        // 应用持久化的全局主题与皮肤（同步 gpui_component 明暗态 + 透明底板守卫）
        widget_core::theme::apply_theme(cx, &app_config.theme);

        // 提取并存储全局 PluginList 元数据
        let metadata_list = pm.build_metadata_list();
        cx.set_global(widget_core::PluginList(metadata_list));

        // 注册外部扩展目录、热插拔安装/更新/卸载等回调
        plugin::callbacks::register_extension_callbacks(cx);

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

        // 注册插件市场状态桥接
        cx.set_global(widget_ui::MarketplaceBridge::default());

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

        cx.set_global(widget_core::BuildPluginSettingsViewCallback(
            std::sync::Arc::new(move |plugin_id: &str, window: &mut Window, cx: &mut App| {
                let plugin = cx.try_global::<PluginManager>().and_then(|pm| {
                    pm.get_plugins()
                        .iter()
                        .find(|p| p.id() == plugin_id)
                        .cloned()
                })?;
                plugin.build_settings_view(window, cx)
            }),
        ));

        // 初始化窗口管理器，用于管理主窗口和所有插件窗口的生命周期和状态
        WindowManager::init(cx, force_open_panel);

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
                            cfg.map(|pc| pc.enabled).unwrap_or(false),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![(true, false); plugins.len()]);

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
        let initial_silent = app_config.silent_start && !force_open_panel;
        let tray_handles = match tray::setup_tray(initial_silent) {
            Ok(handles) => Some(handles),
            Err(err) => {
                eprintln!("[main] 初始化系统托盘警告 (托盘可能不可用): {err}");
                None
            }
        };
        let store_for_tray = Arc::clone(&store_for_app);
        lifecycle::spawn_tray_polling_task(cx, tray_handles, store_for_tray);

        // 若开启了自动检查更新，延迟 5 秒在后台异步发起，避开冷启动 D3D11/窗口创建峰值
        if app_config.auto_check_update {
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(5))
                    .await;
                cx.update(widget_ui::check_for_update);
            })
            .detach();
        }
    });
}

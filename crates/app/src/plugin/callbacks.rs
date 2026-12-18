use crate::plugin::{extension_loader, manager::PluginManager};
use crate::window;
use gpui::*;
use std::path::PathBuf;
use std::sync::Arc;
use widget_core::{AppConfig, PluginConfig, PluginList, UIState};

/// 注册所有外部扩展目录操作、重载与市场热插拔（安装/更新/卸载）全局回调
pub fn register_extension_callbacks(cx: &mut App) {
    // 1. 打开全局外部扩展目录
    cx.set_global(widget_core::OpenExtensionsDirCallback(Arc::new(
        move |_cx: &mut App| {
            let ext_dir = widget_core::get_extensions_dir();
            let _ = std::process::Command::new("explorer").arg(&ext_dir).spawn();
        },
    )));

    // 2. 打开指定插件本地目录
    cx.set_global(widget_core::OpenPluginDirCallback(Arc::new(
        move |_cx: &mut App, dir: PathBuf| {
            if dir.exists() {
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            }
        },
    )));

    // 3. 重新扫描加载所有外部 JS 扩展
    cx.set_global(widget_core::ReloadExtensionsCallback(Arc::new(
        move |cx: &mut App| {
            widget_core::invalidate_extension_dirs_cache();
            widget_core::refresh_shell_capabilities();
            let new_exts = extension_loader::scan_and_load_extensions();
            let meta_list = if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
                pm.reload_external_plugins(new_exts);
                let list = pm.build_metadata_list();
                cx.set_global(pm);
                list
            } else {
                Vec::new()
            };
            cx.set_global(PluginList(meta_list));
            cx.refresh_windows();
        },
    )));

    // 4. 安装或在线更新外部 JS 扩展（支持免重启热重载与保留原窗口坐标）
    cx.set_global(widget_core::InstallExtensionCallback(Arc::new(
        move |cx: &mut App, plugin_id: &str, ext_dir: PathBuf, is_update: bool| {
            let has_existing = cx
                .try_global::<PluginManager>()
                .is_some_and(|pm| pm.get_plugins().iter().any(|p| p.id() == plugin_id));

            if is_update || has_existing {
                window::plugin_lifecycle::destroy_plugin_window(cx, plugin_id, true);
            }

            widget_core::invalidate_extension_dirs_cache();
            widget_core::refresh_shell_capabilities();

            let plugin = extension_loader::load_single_extension(&ext_dir)
                .map_err(|e| format!("加载扩展 {plugin_id} 失败: {e}"))?;

            let meta_list = if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
                pm.upsert_external_plugin(plugin.clone());
                let list = pm.build_metadata_list();
                cx.set_global(pm);
                list
            } else {
                return Err("PluginManager 未初始化".to_string());
            };
            cx.set_global(PluginList(meta_list));

            if cx.try_global::<UIState>().is_some() {
                cx.update_global::<UIState, _>(|s, _| {
                    s.plugin_loaded.insert(plugin_id.to_string(), true);
                    s.plugin_enabled.insert(plugin_id.to_string(), true);
                });
            }

            if cx.try_global::<AppConfig>().is_some() {
                cx.update_global::<AppConfig, _>(|cfg, _| {
                    let entry = cfg
                        .plugins
                        .entry(plugin_id.to_string())
                        .or_insert_with(default_plugin_config);
                    entry.loaded = true;
                    entry.enabled = true;
                });
                widget_core::save_config_now(cx);
            }

            plugin.on_load(cx);
            window::plugin_lifecycle::spawn_plugin_window_and_bind(cx, plugin);
            cx.refresh_windows();
            Ok(())
        },
    )));

    // 5. 彻底卸载外部 JS 扩展（销毁窗口、注销元数据、删除 AppData 扩展目录）
    cx.set_global(widget_core::UninstallExtensionCallback(Arc::new(
        move |cx: &mut App, plugin_id: &str| {
            let is_external = cx
                .try_global::<PluginManager>()
                .and_then(|pm| {
                    pm.get_plugins()
                        .iter()
                        .find(|p| p.id() == plugin_id)
                        .map(|p| p.is_external())
                })
                .ok_or_else(|| format!("未找到插件 {plugin_id}"))?;

            if !is_external {
                return Err("内置原生插件不支持卸载，可在控制面板中取消加载".to_string());
            }

            window::plugin_lifecycle::destroy_plugin_window(cx, plugin_id, true);

            if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
                pm.remove_external_plugin(plugin_id);
                let list = pm.build_metadata_list();
                cx.set_global(pm);
                cx.set_global(PluginList(list));
            }

            if cx.try_global::<UIState>().is_some() {
                cx.update_global::<UIState, _>(|s, _| {
                    s.plugin_loaded.remove(plugin_id);
                    s.plugin_enabled.remove(plugin_id);
                });
            }

            if cx.try_global::<AppConfig>().is_some() {
                cx.update_global::<AppConfig, _>(|cfg, _| {
                    cfg.plugins.remove(plugin_id);
                });
                widget_core::save_config_now(cx);
            }

            let ext_root = widget_core::get_extensions_dir();
            widget_core::marketplace::uninstall_extension_dir(plugin_id, &ext_root)
                .map_err(|e| format!("删除扩展目录失败: {e}"))?;

            widget_core::invalidate_extension_dirs_cache();
            widget_core::refresh_shell_capabilities();
            cx.refresh_windows();
            Ok(())
        },
    )));
}

fn default_plugin_config() -> PluginConfig {
    PluginConfig {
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
    }
}

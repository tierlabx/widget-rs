use crate::plugin::{extension_loader, manager::PluginManager};
use crate::window;
use gpui::*;
use std::path::PathBuf;
use std::sync::Arc;
use widget_core::{AppConfig, PluginConfig, PluginList, UIState};

/// 注册所有外部扩展目录操作、重载、Dev Link 与市场热插拔（安装/更新/卸载）全局回调
pub fn register_extension_callbacks(cx: &mut App) {
    cx.set_global(widget_core::OpenExtensionsDirCallback(Arc::new(
        move |_cx: &mut App| {
            let ext_dir = widget_core::get_extensions_dir();
            let _ = std::process::Command::new("explorer").arg(&ext_dir).spawn();
        },
    )));

    cx.set_global(widget_core::OpenPluginDirCallback(Arc::new(
        move |_cx: &mut App, dir: PathBuf| {
            if dir.exists() {
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            }
        },
    )));

    cx.set_global(widget_core::ReloadExtensionsCallback(Arc::new(
        reload_all_extensions,
    )));

    cx.set_global(widget_core::ReloadSingleExtensionCallback(Arc::new(
        reload_single_extension,
    )));

    cx.set_global(widget_core::LinkDevExtensionCallback(Arc::new(
        pick_and_link_dev_extension,
    )));

    cx.set_global(widget_core::UnlinkDevExtensionCallback(Arc::new(
        move |cx: &mut App, dev_dir: PathBuf| {
            let _ = widget_core::js_plugin::remove_dev_extension_dir(&dev_dir);
            reload_all_extensions(cx);
        },
    )));

    cx.set_global(widget_core::InstallExtensionCallback(Arc::new(
        install_extension_hot,
    )));

    cx.set_global(widget_core::UninstallExtensionCallback(Arc::new(
        uninstall_extension_hot,
    )));
}

fn reload_all_extensions(cx: &mut App) {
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
}

fn reload_single_extension(cx: &mut App, plugin_id: &str) {
    let dir_opt = cx.try_global::<PluginManager>().and_then(|pm| {
        pm.get_plugins()
            .iter()
            .find(|p| p.is_external() && p.id() == plugin_id)
            .and_then(|p| p.root_dir())
    });
    let Some(ext_dir) = dir_opt else {
        return;
    };

    let was_enabled = cx
        .try_global::<UIState>()
        .is_some_and(|s| s.is_plugin_enabled(plugin_id));
    window::plugin_lifecycle::destroy_plugin_window(cx, plugin_id, true);

    if let Ok(plugin) = extension_loader::load_single_extension(&ext_dir) {
        if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
            pm.upsert_external_plugin(plugin.clone());
            let list = pm.build_metadata_list();
            cx.set_global(pm);
            cx.set_global(PluginList(list));
        }
        plugin.on_load(cx);
        if was_enabled {
            window::plugin_lifecycle::spawn_plugin_window_and_bind(cx, plugin);
        }
        cx.refresh_windows();
    }
}

fn pick_and_link_dev_extension(cx: &mut App) {
    let async_cx = cx.to_async();
    cx.foreground_executor()
        .spawn(async move {
            let linked = async_cx
                .background_executor()
                .spawn(async move {
                    let script = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
                        [System.Reflection.Assembly]::LoadWithPartialName('System.Windows.Forms') | Out-Null; \
                        $f = New-Object System.Windows.Forms.FolderBrowserDialog; \
                        $f.Description = '选择包含 manifest.json 的本地 JS 扩展开发目录'; \
                        if($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){ Write-Output $f.SelectedPath }";

                    let mut cmd = std::process::Command::new("powershell");
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        cmd.creation_flags(0x08000000);
                    }
                    cmd.args(["-NoProfile", "-Command", script]);
                    let out = cmd.output().ok()?;
                    let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if selected.is_empty() {
                        return None;
                    }
                    let dir = PathBuf::from(selected);
                    widget_core::js_plugin::add_dev_extension_dir(&dir).ok()
                })
                .await;

            if let Some(linked) = linked {
                async_cx.update(|cx| {
                    if let Ok(plugin) = extension_loader::load_single_extension(&linked) {
                        let pid = plugin.id().to_string();
                        if let Some(mut pm) = cx.try_global::<PluginManager>().cloned() {
                            pm.upsert_external_plugin(plugin.clone());
                            let list = pm.build_metadata_list();
                            cx.set_global(pm);
                            cx.set_global(PluginList(list));
                        }
                        if cx.try_global::<UIState>().is_some() {
                            cx.update_global::<UIState, _>(|s, _| {
                                s.plugin_loaded.insert(pid.clone(), true);
                                s.plugin_enabled.insert(pid.clone(), true);
                            });
                        }
                        if cx.try_global::<AppConfig>().is_some() {
                            cx.update_global::<AppConfig, _>(|cfg, _| {
                                let entry = cfg
                                    .plugins
                                    .entry(pid.clone())
                                    .or_insert_with(default_plugin_config);
                                entry.loaded = true;
                                entry.enabled = true;
                            });
                            widget_core::save_config_now(cx);
                        }
                        window::plugin_lifecycle::destroy_plugin_window(cx, &pid, true);
                        plugin.on_load(cx);
                        window::plugin_lifecycle::spawn_plugin_window_and_bind(cx, plugin);
                        cx.refresh_windows();
                    }
                });
            }
        })
        .detach();
}

fn install_extension_hot(
    cx: &mut App,
    plugin_id: &str,
    ext_dir: PathBuf,
    is_update: bool,
) -> Result<(), String> {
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
}

fn uninstall_extension_hot(cx: &mut App, plugin_id: &str) -> Result<(), String> {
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

use gpui::*;
use std::collections::HashMap;
use std::path::PathBuf;
use widget_core::marketplace::{
    clear_marketplace_cache, download_and_install_plugin, fetch_index, DownloadProgress,
    MarketplacePlugin,
};

/// 插件市场远端索引加载状态
#[derive(Clone, Debug, Default)]
pub enum MarketplaceIndexStatus {
    #[default]
    Idle,
    Loading,
    Loaded {
        plugins: Vec<MarketplacePlugin>,
        from_cache: bool,
        stale_fallback: bool,
        warning: Option<String>,
    },
    Error(String),
}

/// 单个插件的异步安装/更新任务状态
#[derive(Clone, Debug)]
pub enum PluginInstallStatus {
    Downloading { percent: u8, stage: SharedString },
    Verifying,
    Extracting,
    Error(String),
}

/// 插件市场全局状态桥接（供主窗口与异步下载任务共享）
#[derive(Default)]
pub struct MarketplaceBridge {
    pub index_status: MarketplaceIndexStatus,
    pub install_tasks: HashMap<String, PluginInstallStatus>,
    /// 最近一次操作轻提示：(是否成功, 提示文案)
    pub notice: Option<(bool, String)>,
}

impl Global for MarketplaceBridge {}

enum InstallTaskEvent {
    Progress(PluginInstallStatus),
    Finished(Result<PathBuf, String>),
}

/// 主窗口销毁后释放市场远端条目与提示缓存（下次打开市场页将毫秒级命中 12h 本地磁盘缓存）
pub(crate) fn release_idle_cache(cx: &mut App) {
    if cx.try_global::<MarketplaceBridge>().is_some() {
        cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
            if bridge.install_tasks.is_empty()
                && matches!(
                    bridge.index_status,
                    MarketplaceIndexStatus::Loaded { .. } | MarketplaceIndexStatus::Error(_)
                )
            {
                bridge.index_status = MarketplaceIndexStatus::Idle;
                bridge.notice = None;
            }
        });
    }
}

/// 仅在索引尚处于 Idle 时自动拉取市场列表（进入小部件库页面时调用）
pub fn ensure_marketplace_loaded(cx: &mut App) {
    let should_load = cx
        .try_global::<MarketplaceBridge>()
        .is_some_and(|b| matches!(b.index_status, MarketplaceIndexStatus::Idle));
    if should_load {
        fetch_marketplace_index(false, cx);
    }
}

/// 异步拉取插件市场远端索引（支持强制刷新绕过本地 TTL 缓存）
pub fn fetch_marketplace_index(force_refresh: bool, cx: &mut App) {
    if cx.try_global::<MarketplaceBridge>().is_none() {
        cx.set_global(MarketplaceBridge::default());
    }

    let custom_url = cx
        .try_global::<widget_core::AppConfig>()
        .map(|cfg| cfg.marketplace_url.clone())
        .unwrap_or_default();

    cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
        bridge.index_status = MarketplaceIndexStatus::Loading;
    });
    cx.refresh_windows();

    let async_cx = cx.to_async();
    cx.foreground_executor()
        .spawn(async move {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let custom = if custom_url.trim().is_empty() {
                        None
                    } else {
                        Some(custom_url.as_str())
                    };
                    let res = fetch_index(custom, force_refresh);
                    widget_core::trim_process_memory();
                    res
                })
                .await;

            async_cx.update(|cx| {
                cx.update_global::<MarketplaceBridge, _>(|bridge, _| match result {
                    Ok(res) => {
                        bridge.index_status = MarketplaceIndexStatus::Loaded {
                            plugins: res.plugins,
                            from_cache: res.from_cache,
                            stale_fallback: res.stale_fallback,
                            warning: res.warning,
                        };
                    }
                    Err(err) => {
                        bridge.index_status = MarketplaceIndexStatus::Error(err.to_string());
                    }
                });
                cx.refresh_windows();
            });
        })
        .detach();
}

/// 异步下载、校验、解压并热加载安装（或更新）市场插件
pub fn install_marketplace_plugin(plugin: MarketplacePlugin, is_update: bool, cx: &mut App) {
    let plugin_id = plugin.id.clone();
    let plugin_name = plugin.name.clone();
    let version = plugin.version.clone();

    if cx.try_global::<MarketplaceBridge>().is_none() {
        cx.set_global(MarketplaceBridge::default());
    }

    let already_running = cx.try_global::<MarketplaceBridge>().is_some_and(|b| {
        matches!(
            b.install_tasks.get(&plugin_id),
            Some(
                PluginInstallStatus::Downloading { .. }
                    | PluginInstallStatus::Verifying
                    | PluginInstallStatus::Extracting
            )
        )
    });
    if already_running {
        return;
    }

    cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
        bridge.notice = None;
        bridge.install_tasks.insert(
            plugin_id.clone(),
            PluginInstallStatus::Downloading {
                percent: 0,
                stage: "准备下载".into(),
            },
        );
    });
    cx.refresh_windows();

    let extensions_dir = widget_core::get_extensions_dir();
    let downloads_dir = widget_core::get_downloads_cache_dir();
    let (tx, rx) = std::sync::mpsc::channel::<InstallTaskEvent>();
    let async_cx = cx.to_async();

    // 后台线程执行下载、SHA-256 校验与防 Zip-Slip 解压
    cx.background_executor()
        .spawn(async move {
            let outcome =
                download_and_install_plugin(&plugin, &extensions_dir, &downloads_dir, |progress| {
                    let status = match progress {
                        DownloadProgress::Downloading {
                            percent,
                            source_index,
                            source_count,
                            ..
                        } => {
                            let stage: SharedString = if source_count > 1 && source_index > 0 {
                                format!("镜像源 {} 下载中 {}%", source_index + 1, percent).into()
                            } else if percent > 0 {
                                format!("下载中 {percent}%").into()
                            } else {
                                "连接下载源...".into()
                            };
                            PluginInstallStatus::Downloading { percent, stage }
                        }
                        DownloadProgress::Verifying => PluginInstallStatus::Verifying,
                        DownloadProgress::Extracting => PluginInstallStatus::Extracting,
                    };
                    let _ = tx.send(InstallTaskEvent::Progress(status));
                })
                .map_err(|e| e.to_string());

            let _ = tx.send(InstallTaskEvent::Finished(outcome));
            widget_core::trim_process_memory();
        })
        .detach();

    // 前台主线程合并排空进度并执行最终热加载
    let pid_for_fg = plugin_id.clone();
    cx.foreground_executor()
        .spawn(async move {
            loop {
                let mut latest_progress: Option<PluginInstallStatus> = None;
                let mut finished: Option<Result<PathBuf, String>> = None;
                while let Ok(evt) = rx.try_recv() {
                    match evt {
                        InstallTaskEvent::Progress(status) => latest_progress = Some(status),
                        InstallTaskEvent::Finished(res) => {
                            finished = Some(res);
                            break;
                        }
                    }
                }

                if let Some(res) = finished {
                    async_cx.update(|cx| match res {
                        Ok(ext_dir) => {
                            let install_cb = cx
                                .try_global::<widget_core::InstallExtensionCallback>()
                                .cloned();
                            let load_res = match install_cb {
                                Some(cb) => (cb.0)(cx, &pid_for_fg, ext_dir, is_update),
                                None => Err("宿主未注册 InstallExtensionCallback".to_string()),
                            };
                            cx.update_global::<MarketplaceBridge, _>(|bridge, _| match load_res {
                                Ok(()) => {
                                    bridge.install_tasks.remove(&pid_for_fg);
                                    let action = if is_update { "更新" } else { "安装" };
                                    bridge.notice = Some((
                                        true,
                                        format!("已成功{action}「{plugin_name}」v{version}"),
                                    ));
                                }
                                Err(err) => {
                                    bridge.install_tasks.insert(
                                        pid_for_fg.clone(),
                                        PluginInstallStatus::Error(err.clone()),
                                    );
                                    bridge.notice = Some((false, err));
                                }
                            });
                            cx.refresh_windows();
                        }
                        Err(err) => {
                            cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
                                bridge.install_tasks.insert(
                                    pid_for_fg.clone(),
                                    PluginInstallStatus::Error(err.clone()),
                                );
                                bridge.notice =
                                    Some((false, format!("「{plugin_name}」安装失败：{err}")));
                            });
                            cx.refresh_windows();
                        }
                    });
                    break;
                }

                if let Some(status) = latest_progress {
                    let pid = pid_for_fg.clone();
                    async_cx.update(|cx| {
                        cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
                            bridge.install_tasks.insert(pid, status);
                        });
                        cx.refresh_windows();
                    });
                }

                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
            }
        })
        .detach();
}

/// 彻底卸载外部 JS 扩展并更新状态提示
pub fn uninstall_external_plugin(plugin_id: String, plugin_name: String, cx: &mut App) {
    let cb = cx
        .try_global::<widget_core::UninstallExtensionCallback>()
        .cloned();
    let res = match cb {
        Some(cb) => (cb.0)(cx, &plugin_id),
        None => Err("宿主未注册 UninstallExtensionCallback".to_string()),
    };

    if cx.try_global::<MarketplaceBridge>().is_none() {
        cx.set_global(MarketplaceBridge::default());
    }
    cx.update_global::<MarketplaceBridge, _>(|bridge, _| match res {
        Ok(()) => {
            bridge.install_tasks.remove(&plugin_id);
            bridge.notice = Some((true, format!("已卸载「{plugin_name}」")));
        }
        Err(err) => {
            bridge.notice = Some((false, format!("卸载「{plugin_name}」失败：{err}")));
        }
    });
    cx.refresh_windows();
}

/// 清除市场本地缓存并提示结果
pub fn clear_cache_with_notice(cx: &mut App) {
    let res = clear_marketplace_cache().map_err(|e| e.to_string());
    if cx.try_global::<MarketplaceBridge>().is_none() {
        cx.set_global(MarketplaceBridge::default());
    }
    cx.update_global::<MarketplaceBridge, _>(|bridge, _| match res {
        Ok(()) => {
            bridge.index_status = MarketplaceIndexStatus::Idle;
            bridge.notice = Some((true, "已清除插件市场本地缓存".to_string()));
        }
        Err(err) => {
            bridge.notice = Some((false, format!("清除缓存失败：{err}")));
        }
    });
    cx.refresh_windows();
}

/// 清空当前市场操作轻提示
pub fn clear_marketplace_notice(cx: &mut App) {
    if cx.try_global::<MarketplaceBridge>().is_some() {
        cx.update_global::<MarketplaceBridge, _>(|bridge, _| {
            bridge.notice = None;
        });
        cx.refresh_windows();
    }
}

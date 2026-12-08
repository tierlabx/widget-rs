use crate::update_install::extract_zip_update;
use gpui::*;
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use widget_core::http::{http_get_stream, http_get_text, HttpTimeouts};

pub use crate::components::update_modal::{close_update_window, open_update_window};
pub use crate::update_install::apply_update_and_restart;

/// 更新检查状态
#[derive(Clone, Debug)]
pub enum UpdateStatus {
    /// 初始状态
    Idle,
    /// 正在检查中
    Checking,
    /// 发现新版本
    Available {
        version: String,
        download_url: String,
        release_notes: String,
        is_installer: bool,
    },
    /// 正在下载 (0-100%)
    Downloading(u8),
    /// 下载并准备就绪，待重启应用
    ReadyToRestart {
        new_exe_path: PathBuf,
        is_installer: bool,
    },
    /// 已是最新版本
    UpToDate,
    /// 错误
    Error(String),
}

pub struct MainWindowUpdateBridge {
    pub status: UpdateStatus,
    /// 用户是否已手动关闭本次弹窗提醒
    pub dismissed: bool,
    /// 独立更新窗口句柄（若已打开）
    pub update_window: Option<AnyWindowHandle>,
}

impl Global for MainWindowUpdateBridge {}

/// 主窗口销毁后清理无弹窗持有的无用终态缓存（释放版本说明文本等内存）
pub(crate) fn release_idle_cache(cx: &mut App) {
    if cx.try_global::<MainWindowUpdateBridge>().is_some() {
        cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
            if bridge.update_window.is_none()
                && matches!(
                    bridge.status,
                    UpdateStatus::UpToDate | UpdateStatus::Error(_)
                )
            {
                bridge.status = UpdateStatus::Idle;
            }
        });
    }
}

/// 关闭更新提醒弹窗
pub fn dismiss_update_modal(cx: &mut App) {
    close_update_window(cx);
}

/// 检查新版本
pub fn check_for_update(cx: &mut App) {
    let has_visible_panel = cx
        .try_global::<widget_core::UIState>()
        .is_some_and(|s| s.is_visible);
    let mut has_update_modal = false;
    cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
        bridge.status = UpdateStatus::Checking;
        bridge.dismissed = false;
        has_update_modal = bridge.update_window.is_some();
    });
    if has_visible_panel || has_update_modal {
        cx.refresh_windows();
    }

    let async_cx = cx.to_async();
    cx.foreground_executor()
        .spawn(async move {
            let status = async_cx
                .background_executor()
                .spawn(async move {
                    let res = (|| {
                        let raw_json = match http_get_text(
                            "https://api.github.com/repos/tierlabx/widget-rs/releases/latest",
                            &[
                                ("User-Agent", "widget-rs-updater"),
                                ("Accept", "application/vnd.github.v3+json"),
                            ],
                            HttpTimeouts::from_secs(8, 15),
                        ) {
                            Ok(s) => s,
                            Err(e) => return UpdateStatus::Error(format!("网络请求失败: {}", e)),
                        };

                        let body: Value = match serde_json::from_str(&raw_json) {
                            Ok(b) => b,
                            Err(e) => return UpdateStatus::Error(format!("解析响应失败: {}", e)),
                        };

                        let tag_name = match body["tag_name"].as_str() {
                            Some(t) => t,
                            None => return UpdateStatus::Error("无法获取版本号".to_string()),
                        };

                        let release_notes = body["body"]
                            .as_str()
                            .unwrap_or("包含性能优化与已知问题修复。")
                            .to_string();

                        let current_version = env!("CARGO_PKG_VERSION");
                        let latest_version = tag_name.trim_start_matches('v');

                        if latest_version != current_version {
                            let mut zip_url = None;
                            let mut setup_url = None;

                            if let Some(assets) = body["assets"].as_array() {
                                for asset in assets {
                                    if let (Some(name), Some(url)) = (
                                        asset["name"].as_str(),
                                        asset["browser_download_url"].as_str(),
                                    ) {
                                        if name.ends_with(".zip")
                                            && (name.contains("windows")
                                                || name.contains("x86_64")
                                                || name.contains("widget-rs"))
                                        {
                                            zip_url = Some(url.to_string());
                                            break;
                                        } else if name.ends_with(".exe") && name.contains("setup") {
                                            setup_url = Some(url.to_string());
                                        }
                                    }
                                }
                            }

                            // 优先选择 zip 免安装热更新包，若无则降级使用 setup 安装器
                            if let Some(download_url) = zip_url {
                                UpdateStatus::Available {
                                    version: latest_version.to_string(),
                                    download_url,
                                    release_notes,
                                    is_installer: false,
                                }
                            } else if let Some(download_url) = setup_url {
                                UpdateStatus::Available {
                                    version: latest_version.to_string(),
                                    download_url,
                                    release_notes,
                                    is_installer: true,
                                }
                            } else {
                                UpdateStatus::UpToDate
                            }
                        } else {
                            UpdateStatus::UpToDate
                        }
                    })();
                    // 后台网络/JSON 解析完成后在后台线程立即归还 TLS/HTTP 临时堆页
                    widget_core::trim_process_memory();
                    res
                })
                .await;

            async_cx.update(|cx| {
                let is_available = matches!(&status, UpdateStatus::Available { .. });
                let has_visible_panel = cx
                    .try_global::<widget_core::UIState>()
                    .is_some_and(|s| s.is_visible);
                let mut has_update_modal = false;
                cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
                    bridge.status = status;
                    if is_available {
                        bridge.dismissed = false;
                    }
                    has_update_modal = bridge.update_window.is_some();
                });
                if has_visible_panel || has_update_modal || is_available {
                    cx.refresh_windows();
                }
                if is_available {
                    open_update_window(cx);
                }
            });
        })
        .detach();
}

/// 流式分块下载并在下载后自动解压准备就绪
pub fn download_update(url: String, is_installer: bool, cx: &mut App) {
    cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
        bridge.status = UpdateStatus::Downloading(0);
        bridge.dismissed = false;
    });
    cx.refresh_windows();

    let (progress_tx, progress_rx) = std::sync::mpsc::channel::<Option<UpdateStatus>>();
    let async_cx = cx.to_async();

    // 后台独立执行下载与解压
    cx.background_executor()
        .spawn(async move {
            let status = (|| {
                let temp_dir = std::env::temp_dir().join("widget-rs-update");
                let _ = std::fs::create_dir_all(&temp_dir);

                let file_name = url
                    .split('/')
                    .next_back()
                    .unwrap_or(if is_installer {
                        "widget-rs-setup.exe"
                    } else {
                        "widget-rs.zip"
                    })
                    .to_string();
                let dest = temp_dir.join(&file_name);

                let mut file = match std::fs::File::create(&dest) {
                    Ok(f) => f,
                    Err(e) => return UpdateStatus::Error(format!("创建文件失败: {}", e)),
                };

                let mut downloaded_bytes: u64 = 0;
                let mut last_percent: u8 = 0;

                if let Err(e) = http_get_stream(
                    &url,
                    &[("User-Agent", "widget-rs-updater")],
                    HttpTimeouts::from_secs(10, 180),
                    |chunk, content_length| {
                        file.write_all(chunk)?;
                        downloaded_bytes = downloaded_bytes.saturating_add(chunk.len() as u64);
                        if let Some(total) = content_length {
                            if total > 0 {
                                let percent = ((downloaded_bytes as f64 / total as f64) * 100.0)
                                    .min(99.0) as u8;
                                if percent > last_percent {
                                    last_percent = percent;
                                    let _ =
                                        progress_tx.send(Some(UpdateStatus::Downloading(percent)));
                                }
                            }
                        }
                        Ok(())
                    },
                ) {
                    return UpdateStatus::Error(format!("下载失败: {}", e));
                }

                // 若为 zip 压缩包，则自动解压提取出 widget-rs.exe
                if !is_installer && dest.extension().is_some_and(|ext| ext == "zip") {
                    match extract_zip_update(&dest, &temp_dir) {
                        Ok(exe_path) => UpdateStatus::ReadyToRestart {
                            new_exe_path: exe_path,
                            is_installer: false,
                        },
                        Err(err) => UpdateStatus::Error(format!("解压更新包失败: {}", err)),
                    }
                } else {
                    UpdateStatus::ReadyToRestart {
                        new_exe_path: dest,
                        is_installer,
                    }
                }
            })();

            let _ = progress_tx.send(Some(status));
            widget_core::trim_process_memory();
        })
        .detach();

    // 前台主线程合并排空进度事件，避免下载高速期间频繁触发全窗口刷新
    cx.foreground_executor()
        .spawn(async move {
            loop {
                let mut latest_downloading = None;
                let mut final_status = None;
                while let Ok(msg) = progress_rx.try_recv() {
                    if let Some(status) = msg {
                        match status {
                            UpdateStatus::Downloading(_) => latest_downloading = Some(status),
                            other => {
                                final_status = Some(other);
                                break;
                            }
                        }
                    }
                }

                if let Some(status) = final_status {
                    async_cx.update(|cx| {
                        let is_ready = matches!(&status, UpdateStatus::ReadyToRestart { .. });
                        cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
                            bridge.status = status;
                            if is_ready {
                                bridge.dismissed = false;
                            }
                        });
                        cx.refresh_windows();
                        if is_ready {
                            open_update_window(cx);
                        }
                    });
                    break;
                }

                if let Some(status) = latest_downloading {
                    async_cx.update(|cx| {
                        cx.update_global::<MainWindowUpdateBridge, _>(|bridge, _| {
                            bridge.status = status;
                        });
                        cx.refresh_windows();
                    });
                }

                async_cx
                    .background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
            }
        })
        .detach();
}

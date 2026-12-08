use gpui::*;

use crate::model::{FenceItem, FencesModel};
use crate::system::icon::warm_or_fetch_icon_in_background;
use crate::ui::FencesWidget;

/// 在单后台批处理任务中预热提取图标或抓取网站 Favicon，批量节流触发视图刷新
pub(crate) fn spawn_icon_warming(paths: Vec<String>, cx: &mut Context<FencesWidget>) {
    if paths.is_empty() {
        return;
    }
    let entity_weak = cx.weak_entity();
    let app_cx: &mut App = cx;
    app_cx
        .spawn(async move |async_cx| {
            let mut batch_hits = 0usize;
            for path in paths {
                let fetched = async_cx
                    .background_executor()
                    .spawn(async move { warm_or_fetch_icon_in_background(&path) })
                    .await;
                if fetched.is_some() {
                    batch_hits += 1;
                    if batch_hits >= 6 {
                        batch_hits = 0;
                        let alive = async_cx.update(|cx| {
                            if let Some(entity) = entity_weak.upgrade() {
                                entity.update(cx, |_, cx| cx.notify());
                                true
                            } else {
                                false
                            }
                        });
                        if !alive {
                            return;
                        }
                    }
                }
            }

            if batch_hits > 0 {
                async_cx.update(|cx| {
                    if let Some(entity) = entity_weak.upgrade() {
                        entity.update(cx, |_, cx| cx.notify());
                    }
                });
            }

            async_cx
                .background_executor()
                .spawn(async move {
                    widget_core::trim_process_memory();
                })
                .await;
        })
        .detach();
}

/// 处理外部文件/文件夹/快捷方式拖入桌面收纳的分类入库逻辑
pub(crate) fn handle_external_drop(
    this: &mut FencesWidget,
    paths: &gpui::ExternalPaths,
    cx: &mut Context<FencesWidget>,
) {
    let mut added_paths = Vec::new();
    for path in paths.paths() {
        let path_str = path.to_string_lossy().to_string();
        let is_dir = path.is_dir();
        let raw_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("新建项目")
            .to_string();
        let display_name = if raw_name.to_lowercase().ends_with(".lnk")
            || raw_name.to_lowercase().ends_with(".url")
        {
            raw_name[..raw_name.len() - 4].to_string()
        } else {
            raw_name
        };

        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let is_url_file = ext == "url";
        let actual_path = if is_url_file {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|content| {
                    content.lines().find_map(|line| {
                        let trimmed = line.trim();
                        if trimmed.to_lowercase().starts_with("url=") {
                            Some(trimmed[4..].trim().to_string())
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or(path_str.clone())
        } else {
            path_str.clone()
        };

        // 智能判断归类目标：程序、快捷方式、网页URL归入第0栏；文件夹归入第1栏；其他归入第2栏
        let target_cat = if is_dir {
            1
        } else if ext == "exe"
            || ext == "lnk"
            || is_url_file
            || actual_path.starts_with("http://")
            || actual_path.starts_with("https://")
        {
            0
        } else {
            2
        };

        added_paths.push(actual_path.clone());

        if let Some(cat) = this.data.categories.get_mut(target_cat) {
            cat.collapsed = false;
            if target_cat < this.expand_progress.len() {
                this.expand_progress[target_cat] = 1.0;
            }
            cat.items.push(FenceItem {
                name: display_name,
                path: actual_path,
                is_dir,
            });
        }
    }
    FencesModel::save(&this.data, cx);
    cx.notify();

    spawn_icon_warming(added_paths, cx);
}

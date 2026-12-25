use gpui::*;
use std::collections::HashMap;
use std::path::PathBuf;
use widget_core::marketplace::{is_app_version_compatible, is_newer_version, MarketplacePlugin};

use crate::marketplace::{
    clear_marketplace_notice, fetch_marketplace_index, MarketplaceBridge, MarketplaceIndexStatus,
    PluginInstallStatus,
};

/// 合并本地已装插件与远端市场条目的统一视图模型
#[derive(Clone)]
pub struct WidgetCatalogItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: gpui_component::IconName,
    pub local_version: Option<String>,
    pub remote_version: Option<String>,
    pub author: String,
    pub estimated_memory: usize,
    pub is_installed_locally: bool,
    pub is_registered_locally: bool,
    pub is_external: bool,
    pub is_dev_link: bool,
    pub root_dir: Option<PathBuf>,
    pub marketplace: Option<MarketplacePlugin>,
    pub has_update: bool,
    pub is_compatible: bool,
    pub install_status: Option<PluginInstallStatus>,
    pub tags: Vec<String>,
    pub permissions: Vec<String>,
    pub homepage: Option<String>,
}

/// 合并本地插件列表与远端插件市场索引，生成统一展示条目
pub fn build_catalog_items(cx: &App) -> Vec<WidgetCatalogItem> {
    let local_list = cx
        .try_global::<widget_core::PluginList>()
        .map(|list| list.0.clone())
        .unwrap_or_default();

    let ui_state = cx.try_global::<widget_core::UIState>();
    let bridge = cx.try_global::<MarketplaceBridge>();

    let remote_plugins: Vec<MarketplacePlugin> = match bridge.map(|b| &b.index_status) {
        Some(MarketplaceIndexStatus::Loaded { plugins, .. }) => plugins.clone(),
        _ => Vec::new(),
    };

    let mut remote_map: HashMap<String, MarketplacePlugin> = remote_plugins
        .into_iter()
        .map(|p| (p.id.clone(), p))
        .collect();

    let current_app_version = env!("CARGO_PKG_VERSION");
    let mut items = Vec::with_capacity(local_list.len() + remote_map.len());

    // 1. 先处理本地已注册插件（并合入同 ID 的远端市场更新信息）
    for meta in local_list {
        let id = meta.id.to_string();
        let is_loaded = ui_state.is_none_or(|s| s.is_plugin_loaded(&id));
        let remote = remote_map.remove(&id);
        let install_status = bridge.and_then(|b| b.install_tasks.get(&id).cloned());

        let has_update = meta.is_external
            && remote
                .as_ref()
                .is_some_and(|r| is_newer_version(&r.version, meta.version.as_ref()));

        let is_compatible = remote.as_ref().is_none_or(|r| {
            is_app_version_compatible(r.min_app_version.as_deref(), current_app_version)
        });

        let (tags, permissions, homepage, remote_version) = match remote.as_ref() {
            Some(r) => {
                let merged_perms = if r.permissions.is_empty() {
                    meta.permissions.clone()
                } else {
                    r.permissions.clone()
                };
                (
                    r.tags.clone(),
                    merged_perms,
                    r.homepage.clone(),
                    Some(r.version.clone()),
                )
            }
            None => (Vec::new(), meta.permissions.clone(), None, None),
        };
        let is_dev_link = meta.is_external
            && meta
                .root_dir
                .as_deref()
                .is_some_and(widget_core::js_plugin::is_dev_extension_dir);

        items.push(WidgetCatalogItem {
            id,
            name: meta.name.to_string(),
            description: meta.description.to_string(),
            icon: meta.icon,
            local_version: Some(meta.version.to_string()),
            remote_version,
            author: meta.author.to_string(),
            estimated_memory: meta.estimated_memory,
            is_installed_locally: is_loaded,
            is_registered_locally: true,
            is_external: meta.is_external,
            is_dev_link,
            root_dir: meta.root_dir.clone(),
            marketplace: remote,
            has_update,
            is_compatible,
            install_status,
            tags,
            permissions,
            homepage,
        });
    }

    // 2. 追加纯远端市场插件（尚未下载到本地）
    let mut remote_only: Vec<MarketplacePlugin> = remote_map.into_values().collect();
    remote_only.sort_by(|a, b| a.name.cmp(&b.name));

    for remote in remote_only {
        let id = remote.id.clone();
        let install_status = bridge.and_then(|b| b.install_tasks.get(&id).cloned());
        let is_compatible =
            is_app_version_compatible(remote.min_app_version.as_deref(), current_app_version);

        items.push(WidgetCatalogItem {
            id,
            name: remote.name.clone(),
            description: remote.description.clone(),
            icon: remote.parse_icon(),
            local_version: None,
            remote_version: Some(remote.version.clone()),
            author: remote.author.clone(),
            estimated_memory: 1024 * 1024 * 5,
            is_installed_locally: false,
            is_registered_locally: false,
            is_external: true,
            is_dev_link: false,
            root_dir: None,
            has_update: false,
            is_compatible,
            install_status,
            tags: remote.tags.clone(),
            permissions: remote.permissions.clone(),
            homepage: remote.homepage.clone(),
            marketplace: Some(remote),
        });
    }

    items
}

/// 判断条目是否匹配已小写的搜索关键词（名称、ID、作者、描述或标签）
pub fn matches_search(item: &WidgetCatalogItem, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    item.name.to_lowercase().contains(query_lower)
        || item.id.to_lowercase().contains(query_lower)
        || item.author.to_lowercase().contains(query_lower)
        || item.description.to_lowercase().contains(query_lower)
        || item
            .tags
            .iter()
            .any(|t| t.to_lowercase().contains(query_lower))
}

/// 渲染市场索引连接状态与操作结果提示条
pub fn render_market_banners(cx: &mut App) -> Option<gpui::AnyElement> {
    let bridge = cx.try_global::<MarketplaceBridge>()?;
    let mut banners: Vec<gpui::AnyElement> = Vec::new();

    if let Some((ok, msg)) = &bridge.notice {
        let (bg, border, text_col, icon) = if *ok {
            (
                rgba(0x00d99214),
                rgba(0x00d99245),
                rgb(0x00d992),
                gpui_component::IconName::CircleCheck,
            )
        } else {
            (
                rgba(0xe8112318),
                rgba(0xe8112345),
                rgb(0xfca5a5),
                gpui_component::IconName::CircleX,
            )
        };
        banners.push(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(8.0))
                .bg(bg)
                .border_1()
                .border_color(border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_color(text_col)
                        .child(gpui_component::Icon::new(icon).size(px(15.0)))
                        .child(div().text_xs().child(msg.clone())),
                )
                .child(
                    {
                        let t = widget_core::theme::current_panel_palette();
                        let hover_bg = t.bg_hover;
                        let text_primary = t.text_primary;
                        div()
                            .id("btn-close-market-notice")
                            .cursor_pointer()
                            .p(px(4.0))
                            .rounded(px(4.0))
                            .text_color(t.text_secondary)
                            .hover(move |s| s.bg(hover_bg).text_color(text_primary))
                    }
                    .on_click(|_, _, cx| {
                        clear_marketplace_notice(cx);
                    })
                    .child(
                        gpui_component::Icon::new(gpui_component::IconName::Close).size(px(14.0)),
                    ),
                )
                .into_any_element(),
        );
    }

    match &bridge.index_status {
        MarketplaceIndexStatus::Loading => {
            banners.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgba(0x38bdf814))
                    .border_1()
                    .border_color(rgba(0x38bdf835))
                    .text_color(rgb(0x7dd3fc))
                    .child(
                        gpui_component::Icon::new(gpui_component::IconName::LoaderCircle)
                            .size(px(15.0)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child("正在连接插件市场并同步远端扩展索引..."),
                    )
                    .into_any_element(),
            );
        }
        MarketplaceIndexStatus::Loaded {
            stale_fallback: true,
            warning: Some(warn),
            ..
        } => {
            banners.push(render_retry_banner(
                warn.clone(),
                rgba(0xf59e0b14),
                rgba(0xf59e0b40),
                rgb(0xfcd34d),
            ));
        }
        MarketplaceIndexStatus::Error(err) => {
            banners.push(render_retry_banner(
                format!("无法连接远端插件市场，已展示本地已装组件（{err}）"),
                rgba(0xf59e0b12),
                rgba(0xf59e0b35),
                rgb(0xfcd34d),
            ));
        }
        _ => {}
    }

    if banners.is_empty() {
        None
    } else {
        Some(
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(8.0))
                .children(banners)
                .into_any_element(),
        )
    }
}

fn render_retry_banner(text: String, bg: Rgba, border: Rgba, text_color: Rgba) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(8.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .child(div().flex_1().text_xs().text_color(text_color).child(text))
        .child(
            {
                let t = widget_core::theme::current_panel_palette();
                let hover_bg = t.bg_hover;
                div()
                    .id("btn-retry-marketplace-index")
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .bg(t.bg_elevated)
                    .text_color(t.text_primary)
                    .hover(move |s| s.bg(hover_bg))
            }
            .on_click(|_, _, cx| {
                fetch_marketplace_index(true, cx);
            })
            .child(gpui_component::Icon::new(gpui_component::IconName::Redo).size(px(12.0)))
            .child(div().text_xs().child("重试连接")),
        )
        .into_any_element()
}

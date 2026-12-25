use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Input, InputState};

use crate::layout::page_header;
use crate::marketplace::fetch_marketplace_index;
use crate::pages::widgets_card::render_catalog_card;
use crate::pages::widgets_card_actions::render_empty_state;
use crate::pages::widgets_market::{
    build_catalog_items, matches_search, render_market_banners, WidgetCatalogItem,
};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum WidgetsFilter {
    #[default]
    All,
    Marketplace,
    Installed,
    External,
}

pub fn render_widgets_content(
    filter: WidgetsFilter,
    anim_token: u32,
    search_input: &Option<Entity<InputState>>,
    confirm_uninstall_id: &Option<String>,
    pending_permission_plugin: &Option<(widget_core::marketplace::MarketplacePlugin, bool)>,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> Vec<gpui::AnyElement> {
    let items = build_catalog_items(cx);
    let query = search_input
        .as_ref()
        .map(|input| input.read(cx).value().trim().to_string())
        .unwrap_or_default();
    let query_lower = query.to_lowercase();

    let total_count = items.len();
    let market_count = items.iter().filter(|i| i.marketplace.is_some()).count();
    let installed_count = items.iter().filter(|i| i.is_installed_locally).count();
    let external_count = items
        .iter()
        .filter(|i| i.is_registered_locally && i.is_external)
        .count();

    let filtered_items: Vec<WidgetCatalogItem> = items
        .into_iter()
        .filter(|item| match filter {
            WidgetsFilter::All => true,
            WidgetsFilter::Marketplace => item.marketplace.is_some(),
            WidgetsFilter::Installed => item.is_installed_locally,
            WidgetsFilter::External => item.is_registered_locally && item.is_external,
        })
        .filter(|item| matches_search(item, &query_lower))
        .collect();

    let mut elements = vec![
        // 顶部第一行：页面标题与右侧快捷操作
        div()
            .flex()
            .justify_between()
            .items_center()
            .w_full()
            .child(page_header(
                "小部件库 (市场)",
                "浏览、安装并热更新官方与社区 JavaScript 扩展小组件",
            ))
            .child(render_extension_actions(cx))
            .into_any_element(),
        // 顶部第二行：分类标签筛选栏 + 右侧搜索框
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(12.0))
            .w_full()
            .child(render_filter_tabs(
                filter,
                total_count,
                market_count,
                installed_count,
                external_count,
                cx,
            ))
            .child(render_search_box(search_input, !query.is_empty(), cx))
            .into_any_element(),
    ];

    if let Some(banner) = render_market_banners(cx) {
        elements.push(banner);
    }

    if let Some((plugin, is_update)) = pending_permission_plugin {
        elements.push(
            crate::pages::widgets_permission_bar::render_permission_confirm_card(
                plugin, *is_update, cx,
            ),
        );
    }

    if filtered_items.is_empty() {
        elements.push(render_empty_state(filter, !query.is_empty(), anim_token).into_any_element());
    } else {
        elements.push(
            div()
                .flex()
                .w_full()
                .gap(px(16.0))
                .flex_wrap()
                .pb(px(24.0))
                .children(filtered_items.into_iter().enumerate().map(|(idx, item)| {
                    render_catalog_card(item, confirm_uninstall_id, idx, anim_token, cx)
                }))
                .into_any_element(),
        );
    }

    elements
}

fn render_search_box(
    search_input: &Option<Entity<InputState>>,
    has_query: bool,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let search_clone = search_input.clone();
    let clear_handler = cx.listener(move |this, _: &ClickEvent, window, cx| {
        if let Some(input) = &this.widgets_search_input {
            input.update(cx, |state, cx| {
                state.set_value("", window, cx);
            });
            cx.notify();
        }
    });

    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let text_primary = t.text_primary;
    div()
        .flex()
        .items_center()
        .w(px(260.0))
        .gap(px(6.0))
        .px(px(10.0))
        .py(px(4.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
        .rounded(px(8.0))
        .child(
            div()
                .text_color(t.text_secondary)
                .child(gpui_component::Icon::new(gpui_component::IconName::Search).size(px(14.0))),
        )
        .child(div().flex_1().when_some(search_clone, |d, input| {
            d.child(Input::new(&input).appearance(false).bordered(false))
        }))
        .when(has_query, |d| {
            d.child(
                div()
                    .id("btn-clear-widgets-search")
                    .cursor_pointer()
                    .p(px(2.0))
                    .rounded(px(4.0))
                    .text_color(t.text_secondary)
                    .hover(move |s| s.text_color(text_primary).bg(hover_bg))
                    .on_click(clear_handler)
                    .child(
                        gpui_component::Icon::new(gpui_component::IconName::Close).size(px(13.0)),
                    ),
            )
        })
}

fn render_filter_tabs(
    current: WidgetsFilter,
    total: usize,
    market: usize,
    installed: usize,
    external: usize,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
        .child(filter_tab_button(
            "filter-tab-all",
            "全部",
            total,
            current == WidgetsFilter::All,
            WidgetsFilter::All,
            cx,
        ))
        .child(filter_tab_button(
            "filter-tab-marketplace",
            "插件市场",
            market,
            current == WidgetsFilter::Marketplace,
            WidgetsFilter::Marketplace,
            cx,
        ))
        .child(filter_tab_button(
            "filter-tab-installed",
            "已安装",
            installed,
            current == WidgetsFilter::Installed,
            WidgetsFilter::Installed,
            cx,
        ))
        .child(filter_tab_button(
            "filter-tab-external",
            "JS 扩展",
            external,
            current == WidgetsFilter::External,
            WidgetsFilter::External,
            cx,
        ))
}

fn render_extension_actions(cx: &mut Context<crate::main_window::MainWindow>) -> impl IntoElement {
    let open_dir_cb = cx
        .try_global::<widget_core::OpenExtensionsDirCallback>()
        .cloned();
    let link_dev_cb = cx
        .try_global::<widget_core::LinkDevExtensionCallback>()
        .cloned();
    let reload_cb = cx
        .try_global::<widget_core::ReloadExtensionsCallback>()
        .cloned();

    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let text_primary = t.text_primary;
    let accent_border = widget_core::theme::with_alpha(t.accent, 0.35);
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.22);
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .id("btn-link-dev-extension")
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border)
                .text_color(t.text_secondary)
                .hover(move |s| s.bg(hover_bg).text_color(text_primary))
                .on_click(move |_, _, cx| {
                    if let Some(cb) = &link_dev_cb {
                        (cb.0)(cx);
                    }
                })
                .child(gpui_component::Icon::new(gpui_component::IconName::Plus).size(px(14.0)))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .child("链接开发目录"),
                ),
        )
        .child(
            div()
                .id("btn-open-extensions-dir")
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border)
                .text_color(t.text_secondary)
                .hover(move |s| s.bg(hover_bg).text_color(text_primary))
                .on_click(move |_, _, cx| {
                    if let Some(cb) = &open_dir_cb {
                        (cb.0)(cx);
                    }
                })
                .child(gpui_component::Icon::new(gpui_component::IconName::Folder).size(px(14.0)))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .child("打开扩展目录"),
                ),
        )
        .child(
            div()
                .id("btn-reload-extensions")
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .bg(t.accent_soft)
                .border_1()
                .border_color(accent_border)
                .text_color(t.accent)
                .hover(move |s| s.bg(accent_hover))
                .on_click(move |_, _, cx| {
                    if let Some(cb) = &reload_cb {
                        (cb.0)(cx);
                    }
                    fetch_marketplace_index(true, cx);
                    cx.refresh_windows();
                })
                .child(gpui_component::Icon::new(gpui_component::IconName::Redo).size(px(14.0)))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .child("刷新市场"),
                ),
        )
}

fn filter_tab_button(
    id_str: &'static str,
    label: &'static str,
    count: usize,
    is_active: bool,
    target_filter: WidgetsFilter,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        if this.widgets_filter != target_filter {
            this.widgets_filter = target_filter;
            this.confirm_uninstall_id = None;
            this.widgets_anim_token = this.widgets_anim_token.wrapping_add(1);
            cx.notify();
        }
    });

    let base = div()
        .id(id_str)
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .on_click(handler);

    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let text_primary = t.text_primary;
    let styled = if is_active {
        base.bg(t.accent_soft)
            .border_1()
            .border_color(widget_core::theme::with_alpha(t.accent, 0.45))
            .text_color(t.accent)
    } else {
        base.bg(rgba(0x00000000))
            .border_1()
            .border_color(rgba(0x00000000))
            .text_color(t.text_secondary)
            .hover(move |s| s.bg(hover_bg).text_color(text_primary))
    };

    styled
        .child(
            div()
                .text_sm()
                .font_weight(if is_active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(label),
        )
        .child(
            div()
                .px(px(6.0))
                .py(px(1.0))
                .rounded_full()
                .bg(if is_active {
                    widget_core::theme::with_alpha(t.accent, 0.22)
                } else {
                    t.bg_elevated
                })
                .text_xs()
                .child(count.to_string()),
        )
}

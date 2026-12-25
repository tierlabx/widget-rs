use gpui::prelude::FluentBuilder;
use gpui::*;
use std::time::Duration;
use widget_core::marketplace::{format_permission_label, format_size_bytes};

use crate::components::badge::{Badge, BadgeVariant};
use crate::pages::widgets_card_actions::{render_footer_action, render_header_actions};
use crate::pages::widgets_market::WidgetCatalogItem;

struct PluginTheme {
    icon_bg: Rgba,
    icon_border: Rgba,
    icon_color: Rgba,
    default_tags: &'static [&'static str],
}

fn get_plugin_theme(id: &str) -> PluginTheme {
    match id {
        "sticky_widget" => PluginTheme {
            icon_bg: rgba(0xf59e0b14),
            icon_border: rgba(0xf59e0b30),
            icon_color: rgb(0xfbbf24),
            default_tags: &["轻量便签", "随手速记", "置顶展示"],
        },
        "todo_widget" => PluginTheme {
            icon_bg: rgba(0x38bdf814),
            icon_border: rgba(0x38bdf830),
            icon_color: rgb(0x38bdf8),
            default_tags: &["极简清单", "目标聚焦", "高效待办"],
        },
        "stretchly_widget" => PluginTheme {
            icon_bg: rgba(0x00d99214),
            icon_border: rgba(0x00d99230),
            icon_color: rgb(0x00d992),
            default_tags: &["健康护眼", "定时休息", "防疲劳"],
        },
        "fences_widget" => PluginTheme {
            icon_bg: rgba(0xa855f714),
            icon_border: rgba(0xa855f730),
            icon_color: rgb(0xc084fc),
            default_tags: &["桌面收纳", "栅格分类", "毛玻璃"],
        },
        _ => PluginTheme {
            icon_bg: rgba(0x00d99214),
            icon_border: rgba(0x00d99230),
            icon_color: rgb(0x00d992),
            default_tags: &["桌面扩展", "即开即用", "极低占用"],
        },
    }
}

/// 渲染小部件目录卡片（兼容本地插件、在线市场插件、下载进度、更新与卸载）
pub fn render_catalog_card(
    item: WidgetCatalogItem,
    confirm_uninstall_id: &Option<String>,
    index: usize,
    anim_token: u32,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let theme = get_plugin_theme(&item.id);
    let id_string = item.id.clone();
    let is_confirming = confirm_uninstall_id.as_deref() == Some(item.id.as_str());

    let version_text = match (&item.local_version, &item.remote_version, item.has_update) {
        (Some(local), Some(remote), true) => {
            format!(
                "v{} -> v{}",
                local.trim_start_matches('v'),
                remote.trim_start_matches('v')
            )
        }
        (Some(local), _, _) => format!("v{}", local.trim_start_matches('v')),
        (None, Some(remote), _) => format!("v{}", remote.trim_start_matches('v')),
        (None, None, _) => "v1.0.0".to_string(),
    };

    let display_tags: Vec<String> = if !item.tags.is_empty() {
        item.tags.iter().take(3).cloned().collect()
    } else {
        theme
            .default_tags
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    };

    let left_meta_text = if item.is_registered_locally {
        if item.estimated_memory > 0 {
            format!(
                "预估内存 ~{:.1} MB",
                item.estimated_memory as f64 / 1024.0 / 1024.0
            )
        } else {
            "预估内存 < 2.0 MB".to_string()
        }
    } else if let Some(mkt) = &item.marketplace {
        format!("包体积 {}", format_size_bytes(mkt.size_bytes))
    } else {
        "桌面扩展".to_string()
    };

    let perm_summary = if !item.permissions.is_empty() {
        let labels: Vec<String> = item
            .permissions
            .iter()
            .take(2)
            .map(|p| format_permission_label(p))
            .collect();
        Some(format!("权限: {}", labels.join(" / ")))
    } else {
        None
    };

    let t = widget_core::theme::active_theme(cx).panel;
    let hover_border = widget_core::theme::with_alpha(t.accent, 0.55);
    let hover_bg = t.bg_hover;
    let card = div()
        .flex()
        .flex_col()
        .w(px(300.0))
        .min_h(px(248.0))
        .p(px(18.0))
        .justify_between()
        .gap(px(10.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(if item.has_update {
            widget_core::theme::with_alpha(t.accent, 0.55)
        } else {
            t.border
        })
        .rounded(px(t.shape.radius_card))
        .hover(move |s| s.border_color(hover_border).bg(hover_bg))
        .child(render_card_header(
            &item,
            &theme,
            &version_text,
            is_confirming,
            cx,
        ))
        .child(render_card_body(
            &item.description,
            &display_tags,
            perm_summary,
        ))
        .child(render_card_footer(&item, left_meta_text, cx));

    let anim_duration = 200 + (index as u64).min(8) * 35;
    card.with_animation(
        ElementId::Name(format!("market-anim-{}-{}-{}", id_string, index, anim_token).into()),
        Animation::new(Duration::from_millis(anim_duration)).with_easing(gpui::ease_in_out),
        move |el, delta| {
            let progress = delta.clamp(0.0, 1.0);
            let offset = (1.0 - progress) * 10.0;
            el.opacity(progress).mt(px(offset))
        },
    )
}

fn render_card_header(
    item: &WidgetCatalogItem,
    theme: &PluginTheme,
    version_text: &str,
    is_confirming: bool,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let type_badge = if !item.is_registered_locally && item.marketplace.is_some() {
        Some(
            Badge::new("市场")
                .variant(BadgeVariant::Outline)
                .show_dot(false)
                .into_any_element(),
        )
    } else if item.is_dev_link {
        Some(
            Badge::new("热重载")
                .variant(BadgeVariant::Default)
                .show_dot(true)
                .into_any_element(),
        )
    } else if item.is_external {
        Some(
            Badge::new("JS 扩展")
                .variant(BadgeVariant::Default)
                .show_dot(false)
                .into_any_element(),
        )
    } else {
        None
    };

    div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(
            div()
                .w(px(44.0))
                .h(px(44.0))
                .flex_shrink_0()
                .rounded(px(10.0))
                .bg(theme.icon_bg)
                .border_1()
                .border_color(theme.icon_border)
                .flex()
                .justify_center()
                .items_center()
                .child(
                    div()
                        .text_color(theme.icon_color)
                        .child(gpui_component::Icon::new(item.icon.clone())),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(
                                            widget_core::theme::current_panel_palette()
                                                .text_primary,
                                        )
                                        .child(item.name.clone()),
                                )
                                .children(type_badge),
                        )
                        .child(render_header_actions(item, is_confirming, cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(widget_core::theme::current_panel_palette().text_muted)
                                .child(format!("by {}", item.author)),
                        )
                        .child(
                            Badge::new(version_text.to_string())
                                .variant(if item.has_update {
                                    BadgeVariant::Default
                                } else {
                                    BadgeVariant::Outline
                                })
                                .show_dot(false),
                        ),
                ),
        )
}

fn render_card_body(
    description: &str,
    tags: &[String],
    perm_summary: Option<String>,
) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_sm()
                .text_color(t.text_secondary)
                .h(px(38.0))
                .overflow_hidden()
                .child(description.to_string()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(6.0))
                .children(tags.iter().map(move |tag| {
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(tag.clone())
                })),
        )
        .when_some(perm_summary, move |d, text| {
            d.child(div().text_xs().text_color(t.text_muted).child(text))
        })
}

fn render_card_footer(
    item: &WidgetCatalogItem,
    left_meta_text: String,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let dot_color = if item.is_installed_locally {
        t.accent
    } else {
        t.text_muted
    };

    div()
        .flex()
        .justify_between()
        .items_center()
        .w_full()
        .gap(px(8.0))
        .pt(px(10.0))
        .border_t_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(dot_color))
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_muted)
                        .child(left_meta_text),
                ),
        )
        .child(render_footer_action(item, cx))
}

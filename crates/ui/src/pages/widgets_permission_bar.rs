use gpui::*;
use widget_core::marketplace::{
    format_permission_label, is_sensitive_permission, MarketplacePlugin,
};

use crate::marketplace::install_marketplace_plugin;

/// 渲染市场插件安装/更新前的权限知情确认卡片
pub fn render_permission_confirm_card(
    plugin: &MarketplacePlugin,
    is_update: bool,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> gpui::AnyElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let warn_bg = widget_core::theme::with_alpha(t.warning, 0.10);
    let warn_border = widget_core::theme::with_alpha(t.warning, 0.45);
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);
    let hover_bg = t.bg_hover;

    let action_label = if is_update { "更新" } else { "安装" };
    let plugin_for_confirm = plugin.clone();

    let confirm_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        this.pending_permission_plugin = None;
        let mkt = plugin_for_confirm.clone();
        cx.defer(move |cx| {
            install_marketplace_plugin(mkt, is_update, cx);
        });
        cx.notify();
    });

    let cancel_handler = cx.listener(|this, _: &ClickEvent, _, cx| {
        this.pending_permission_plugin = None;
        cx.notify();
    });

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(t.shape.radius_card))
        .bg(warn_bg)
        .border_1()
        .border_color(warn_border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(format!(
                                    "权限确认：是否允许{}「{}」v{}？",
                                    action_label, plugin.name, plugin.version
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child("该扩展声明了以下运行时权限，仅在您确认后才会下载并启用。"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id("btn-cancel-permission-install")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .text_xs()
                                .text_color(t.text_primary)
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cancel_handler)
                                .child("取消"),
                        )
                        .child(
                            div()
                                .id("btn-confirm-permission-install")
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(t.accent)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_on_accent)
                                .hover(move |s| s.bg(accent_hover))
                                .on_click(confirm_handler)
                                .child(format!("同意权限并{action_label}")),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .children(plugin.permissions.iter().map(|perm| {
                    let sensitive = is_sensitive_permission(perm);
                    let label = format_permission_label(perm);
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .bg(if sensitive {
                            widget_core::theme::with_alpha(t.warning, 0.16)
                        } else {
                            t.bg_elevated
                        })
                        .border_1()
                        .border_color(if sensitive {
                            widget_core::theme::with_alpha(t.warning, 0.4)
                        } else {
                            t.border
                        })
                        .text_xs()
                        .text_color(if sensitive {
                            t.warning
                        } else {
                            t.text_secondary
                        })
                        .child(label)
                })),
        )
        .into_any_element()
}

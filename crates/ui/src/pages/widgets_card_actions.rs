use gpui::*;

use crate::components::button::{Button, ButtonVariant};
use crate::marketplace::{
    install_marketplace_plugin, uninstall_external_plugin, PluginInstallStatus,
};
use crate::pages::widgets_market::WidgetCatalogItem;

/// 渲染卡片头部右侧操作按钮（打开目录、访问主页、卸载及防误删二次确认）
pub fn render_header_actions(
    item: &WidgetCatalogItem,
    is_confirming: bool,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let mut actions = div().flex().items_center().gap(px(4.0));

    if is_confirming {
        let pid_confirm = item.id.clone();
        let pname_confirm = item.name.clone();
        let confirm_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.confirm_uninstall_id = None;
            let pid = pid_confirm.clone();
            let pname = pname_confirm.clone();
            cx.defer(move |cx| {
                uninstall_external_plugin(pid, pname, cx);
            });
            cx.notify();
        });
        let cancel_handler = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.confirm_uninstall_id = None;
            cx.notify();
        });

        return actions
            .child(
                div()
                    .id(ElementId::Name(
                        format!("confirm-uninstall-{}", item.id).into(),
                    ))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .bg(rgb(0xe81123))
                    .text_color(rgb(0xffffff))
                    .text_xs()
                    .on_click(confirm_handler)
                    .child("确认卸载"),
            )
            .child(
                div()
                    .id(ElementId::Name(
                        format!("cancel-uninstall-{}", item.id).into(),
                    ))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .bg(rgba(0xffffff14))
                    .text_color(rgb(0xd4d4d8))
                    .text_xs()
                    .on_click(cancel_handler)
                    .child("取消"),
            );
    }

    if let Some(root_dir) = item.root_dir.clone() {
        actions = actions.child(icon_action_btn(
            format!("open-dir-{}", item.id),
            gpui_component::IconName::Folder,
            rgb(0x8b949e),
            rgba(0xffffff12),
            rgb(0xffffff),
            move |cx| {
                if let Some(cb) = cx
                    .try_global::<widget_core::OpenPluginDirCallback>()
                    .cloned()
                {
                    (cb.0)(cx, root_dir.clone());
                }
            },
        ));
    }

    if let Some(url) = item.homepage.clone() {
        actions = actions.child(icon_action_btn(
            format!("open-home-{}", item.id),
            gpui_component::IconName::ExternalLink,
            rgb(0x8b949e),
            rgba(0xffffff12),
            rgb(0xffffff),
            move |_| {
                let _ = open::that(&url);
            },
        ));
    }

    if item.is_external && item.is_registered_locally {
        let pid_reload = item.id.clone();
        actions = actions.child(icon_action_btn(
            format!("reload-ext-{}", pid_reload),
            gpui_component::IconName::Redo,
            rgb(0x8b949e),
            rgba(0xffffff12),
            rgb(0xffffff),
            move |cx| {
                if let Some(cb) = cx
                    .try_global::<widget_core::ReloadSingleExtensionCallback>()
                    .cloned()
                {
                    let pid = pid_reload.clone();
                    cx.defer(move |cx| (cb.0)(cx, &pid));
                }
            },
        ));

        if item.is_dev_link {
            if let Some(dev_dir) = item.root_dir.clone() {
                actions = actions.child(icon_action_btn(
                    format!("unlink-dev-{}", item.id),
                    gpui_component::IconName::Close,
                    rgb(0xfbbf24),
                    rgba(0xf59e0b25),
                    rgb(0xfde68a),
                    move |cx| {
                        if let Some(cb) = cx
                            .try_global::<widget_core::UnlinkDevExtensionCallback>()
                            .cloned()
                        {
                            let d = dev_dir.clone();
                            cx.defer(move |cx| (cb.0)(cx, d));
                        }
                    },
                ));
            }
        } else {
            let pid = item.id.clone();
            let ask_confirm = cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.confirm_uninstall_id = Some(pid.clone());
                cx.notify();
            });
            actions = actions.child(
                div()
                    .id(ElementId::Name(format!("ask-uninstall-{}", item.id).into()))
                    .p(px(4.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .text_color(rgb(0x8b949e))
                    .hover(|s| s.bg(rgba(0xe8112328)).text_color(rgb(0xfca5a5)))
                    .on_click(ask_confirm)
                    .child(
                        gpui_component::Icon::new(gpui_component::IconName::Delete).size(px(13.0)),
                    ),
            );
        }
    }

    actions
}

fn icon_action_btn(
    id: String,
    icon: gpui_component::IconName,
    fg: Rgba,
    hover_bg: Rgba,
    hover_fg: Rgba,
    on_click: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(ElementId::Name(id.into()))
        .p(px(4.0))
        .rounded(px(4.0))
        .cursor_pointer()
        .text_color(fg)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .on_click(move |_, _, cx| on_click(cx))
        .child(gpui_component::Icon::new(icon).size(px(13.0)))
}

/// 渲染卡片底部主操作区（下载/校验/解压进度、重试、更新、获取、启用或已安装状态）
pub fn render_footer_action(
    item: &WidgetCatalogItem,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> gpui::AnyElement {
    match &item.install_status {
        Some(PluginInstallStatus::Downloading { percent, stage }) => {
            return render_progress_pill(*percent, stage.clone()).into_any_element();
        }
        Some(PluginInstallStatus::Verifying) => {
            return render_progress_pill(95, "校验 SHA-256...".into()).into_any_element();
        }
        Some(PluginInstallStatus::Extracting) => {
            return render_progress_pill(98, "解压安装中...".into()).into_any_element();
        }
        Some(PluginInstallStatus::Error(_)) => {
            if let Some(mkt) = item.marketplace.clone() {
                let is_update = item.is_registered_locally;
                return Button::new(format!("retry-{}", item.id), "重试")
                    .variant(ButtonVariant::Destructive)
                    .icon(gpui_component::IconName::Redo)
                    .on_click(move |_, _, cx| {
                        install_marketplace_plugin(mkt.clone(), is_update, cx);
                    })
                    .into_any_element();
            }
        }
        None => {}
    }

    if !item.is_compatible && !item.is_registered_locally {
        let min_ver = item
            .marketplace
            .as_ref()
            .and_then(|m| m.min_app_version.clone())
            .unwrap_or_else(|| "新版".to_string());
        return div()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(rgba(0xffffff08))
            .text_xs()
            .text_color(rgb(0x71717a))
            .child(format!("需 v{min_ver}+"))
            .into_any_element();
    }

    if item.has_update {
        if let Some(mkt) = item.marketplace.clone() {
            let label = format!("更新 v{}", mkt.version.trim_start_matches('v'));
            return install_or_confirm_btn(format!("update-{}", item.id), label, mkt, true, cx);
        }
    }

    if !item.is_registered_locally {
        if let Some(mkt) = item.marketplace.clone() {
            return install_or_confirm_btn(format!("install-{}", item.id), "获取", mkt, false, cx);
        }
    }

    let pid = item.id.clone();
    let is_loaded = item.is_installed_locally;
    Button::new(
        format!("toggle-{}", item.id),
        if is_loaded { "已安装" } else { "获取" },
    )
    .variant(if is_loaded {
        ButtonVariant::Secondary
    } else {
        ButtonVariant::Default
    })
    .icon(if is_loaded {
        gpui_component::IconName::Check
    } else {
        gpui_component::IconName::Plus
    })
    .on_click(move |_, _, cx| {
        if is_loaded {
            return;
        }
        enable_local_plugin(&pid, cx);
    })
    .into_any_element()
}

fn install_or_confirm_btn(
    id: String,
    label: impl Into<SharedString>,
    mkt: widget_core::marketplace::MarketplacePlugin,
    is_update: bool,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> gpui::AnyElement {
    let has_perms = !mkt.permissions.is_empty();
    let handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        if has_perms {
            this.pending_permission_plugin = Some((mkt.clone(), is_update));
            cx.notify();
        } else {
            install_marketplace_plugin(mkt.clone(), is_update, cx);
        }
    });
    Button::new(id, label)
        .variant(ButtonVariant::Default)
        .icon(gpui_component::IconName::ArrowDown)
        .on_click(handler)
        .into_any_element()
}

fn render_progress_pill(percent: u8, stage: SharedString) -> impl IntoElement {
    let ratio = (percent as f32 / 100.0).clamp(0.05, 1.0);
    div()
        .flex()
        .flex_col()
        .w(px(124.0))
        .gap(px(4.0))
        .child(div().text_xs().text_color(rgb(0x00d992)).child(stage))
        .child(
            div()
                .w_full()
                .h(px(5.0))
                .rounded_full()
                .bg(rgba(0xffffff14))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(px(124.0 * ratio))
                        .rounded_full()
                        .bg(rgb(0x00d992)),
                ),
        )
}

fn enable_local_plugin(pid: &str, cx: &mut App) {
    cx.update_global::<widget_core::UIState, _>(|s, _| {
        s.plugin_loaded.insert(pid.to_string(), true);
        s.plugin_enabled.insert(pid.to_string(), true);
    });

    cx.update_global::<widget_core::AppConfig, _>(|c, _| {
        let cfg = c
            .plugins
            .entry(pid.to_string())
            .or_insert_with(|| widget_core::PluginConfig {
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
            });
        cfg.loaded = true;
        cfg.enabled = true;
    });
    widget_core::save_config_now(cx);

    let pid_owned = pid.to_string();
    if let Some(cb) = cx
        .try_global::<widget_core::TogglePluginCallback>()
        .cloned()
    {
        cx.defer(move |cx| {
            (cb.0)(cx, &pid_owned, true);
        });
    }
    cx.refresh_windows();
}

/// 渲染小部件市场空状态占位卡片
pub fn render_empty_state(
    filter: crate::pages::widgets::WidgetsFilter,
    is_searching: bool,
    anim_token: u32,
) -> impl IntoElement {
    let msg = if is_searching {
        "未找到匹配的小部件，请尝试调整搜索关键字"
    } else {
        match filter {
            crate::pages::widgets::WidgetsFilter::Marketplace => {
                "暂未获取到远端插件市场列表，点击「刷新市场」重试"
            }
            crate::pages::widgets::WidgetsFilter::Installed => {
                "暂无已安装的小部件，可在「插件市场」中一键获取"
            }
            crate::pages::widgets::WidgetsFilter::External => {
                "暂无外部扩展小组件，可从「插件市场」安装或点击「打开扩展目录」放入本地扩展"
            }
            crate::pages::widgets::WidgetsFilter::All => "暂无可用的小部件",
        }
    };

    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .py(px(80.0))
        .gap(px(16.0))
        .rounded(px(12.0))
        .bg(rgba(0xffffff03))
        .border_1()
        .border_color(rgba(0xffffff08))
        .child(
            div()
                .w(px(56.0))
                .h(px(56.0))
                .rounded_full()
                .bg(rgba(0xffffff08))
                .flex()
                .justify_center()
                .items_center()
                .text_color(rgb(0x8b949e))
                .child(gpui_component::Icon::new(
                    gpui_component::IconName::LayoutDashboard,
                )),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(0x8b949e))
                .child(msg),
        )
        .with_animation(
            ElementId::Name(format!("market-empty-{}", anim_token).into()),
            Animation::new(std::time::Duration::from_millis(250)).with_easing(gpui::ease_in_out),
            |el, delta| {
                let progress = delta.clamp(0.0, 1.0);
                el.opacity(progress)
            },
        )
}

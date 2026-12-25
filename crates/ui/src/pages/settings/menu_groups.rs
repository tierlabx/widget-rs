use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::IconName;
use std::time::Duration;

use super::menu::SettingsTab;

/// 静态设置项定义
pub(super) struct MenuItemDef {
    pub tab: SettingsTab,
    pub id: &'static str,
    pub label: &'static str,
    pub keywords: &'static [&'static str],
}

/// 分组渲染数据（兼容静态分组与动态小组件分组）
pub(super) struct MenuGroupView {
    pub title: &'static str,
    pub group_idx: usize,
    pub items: Vec<MenuEntryView>,
}

pub(super) struct MenuEntryView {
    pub tab: SettingsTab,
    pub id: SharedString,
    pub label: SharedString,
}

pub(super) fn build_static_group_general() -> (&'static str, usize, Vec<MenuItemDef>) {
    (
        "通用",
        0,
        vec![
            MenuItemDef {
                tab: SettingsTab::General,
                id: "settings-menu-general",
                label: "启动与常规",
                keywords: &["启动", "常规", "开机", "自启动", "general", "start", "boot"],
            },
            MenuItemDef {
                tab: SettingsTab::Appearance,
                id: "settings-menu-appearance",
                label: "外观与主题",
                keywords: &[
                    "外观",
                    "主题",
                    "皮肤",
                    "透明",
                    "深色",
                    "浅色",
                    "appearance",
                    "theme",
                    "skin",
                ],
            },
            MenuItemDef {
                tab: SettingsTab::Logs,
                id: "settings-menu-logs",
                label: "运行日志",
                keywords: &["日志", "运行", "崩溃", "crash", "log", "logs"],
            },
        ],
    )
}

pub(super) fn build_static_group_shortcuts() -> (&'static str, usize, Vec<MenuItemDef>) {
    (
        "快捷键",
        2,
        vec![MenuItemDef {
            tab: SettingsTab::Shortcuts,
            id: "settings-menu-shortcuts",
            label: "操作指南",
            keywords: &[
                "快捷键",
                "操作",
                "指南",
                "快捷",
                "shortcut",
                "shortcuts",
                "key",
                "keys",
            ],
        }],
    )
}

pub(super) fn build_static_group_about() -> (&'static str, usize, Vec<MenuItemDef>) {
    (
        "关于",
        3,
        vec![
            MenuItemDef {
                tab: SettingsTab::About,
                id: "settings-menu-about",
                label: "版本与免责",
                keywords: &["关于", "版本", "免责", "协议", "声明", "about", "version"],
            },
            MenuItemDef {
                tab: SettingsTab::Update,
                id: "settings-menu-update",
                label: "软件更新",
                keywords: &["更新", "软件更新", "升级", "版本更新", "update", "upgrade"],
            },
        ],
    )
}

/// 按搜索词构建全部设置分组（自动扫描 `loaded && has_settings` 插件生成「小组件」动态分组）
pub(super) fn collect_menu_groups(query: &str, is_searching: bool, cx: &App) -> Vec<MenuGroupView> {
    let mut groups = Vec::with_capacity(4);

    let push_static =
        |groups: &mut Vec<MenuGroupView>,
         (title, group_idx, items): (&'static str, usize, Vec<MenuItemDef>)| {
            let matched: Vec<MenuEntryView> = items
                .into_iter()
                .filter(|item| {
                    !is_searching
                        || item.label.to_lowercase().contains(query)
                        || item
                            .keywords
                            .iter()
                            .any(|k| k.to_lowercase().contains(query))
                })
                .map(|item| MenuEntryView {
                    tab: item.tab,
                    id: SharedString::from(item.id),
                    label: SharedString::from(item.label),
                })
                .collect();
            if !matched.is_empty() {
                groups.push(MenuGroupView {
                    title,
                    group_idx,
                    items: matched,
                });
            }
        };

    push_static(&mut groups, build_static_group_general());

    // 动态「小组件」分组：仅展示已加载且声明 has_settings 的原生与 JS 扩展
    let plugin_list = cx
        .try_global::<widget_core::PluginList>()
        .map(|list| list.0.clone())
        .unwrap_or_default();
    let ui_state = cx.try_global::<widget_core::UIState>();
    let widget_items: Vec<MenuEntryView> = plugin_list
        .into_iter()
        .filter(|meta| meta.has_settings && ui_state.is_none_or(|s| s.is_plugin_loaded(&meta.id)))
        .filter(|meta| {
            !is_searching
                || meta.name.to_lowercase().contains(query)
                || meta.id.to_lowercase().contains(query)
                || meta.description.to_lowercase().contains(query)
        })
        .map(|meta| MenuEntryView {
            tab: SettingsTab::Plugin(meta.id.to_string()),
            id: SharedString::from(format!("settings-menu-plugin-{}", meta.id)),
            label: meta.name,
        })
        .collect();
    if !widget_items.is_empty() {
        groups.push(MenuGroupView {
            title: "小组件",
            group_idx: 1,
            items: widget_items,
        });
    }

    push_static(&mut groups, build_static_group_shortcuts());
    push_static(&mut groups, build_static_group_about());
    groups
}

/// 渲染单个可折叠菜单分组
pub(super) fn render_menu_group(
    group: MenuGroupView,
    current_tab: &SettingsTab,
    is_searching: bool,
    collapsed_groups: [bool; 4],
    anim_tokens: [u32; 4],
    cx: &mut Context<crate::main_window::MainWindow>,
) -> gpui::AnyElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let group_idx = group.group_idx;
    let is_collapsed = if is_searching {
        false
    } else {
        collapsed_groups[group_idx]
    };
    let anim_token = anim_tokens[group_idx];
    let items_count = group.items.len();
    let base_height = items_count as f32 * 36.0 + (items_count.saturating_sub(1)) as f32 * 2.0;

    let toggle_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        this.settings_collapsed_groups[group_idx] = !this.settings_collapsed_groups[group_idx];
        this.settings_anim_tokens[group_idx] = this.settings_anim_tokens[group_idx].wrapping_add(1);
        cx.notify();
    });

    let rendered_items: Vec<gpui::AnyElement> = group
        .items
        .into_iter()
        .map(|item| menu_sub_item(item, current_tab, cx).into_any_element())
        .collect();

    let header = div()
        .id(ElementId::Name(
            format!("group-header-{}", group_idx).into(),
        ))
        .flex()
        .items_center()
        .justify_between()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .cursor_pointer()
        .hover({
            let h = t.bg_hover;
            move |s| s.bg(h)
        })
        .on_click(toggle_handler)
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_secondary)
                .child(group.title),
        )
        .child(
            div()
                .text_color(t.text_muted)
                .child(gpui_component::Icon::new(if is_collapsed {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })),
        );

    if is_searching {
        return div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(rendered_items),
            )
            .into_any_element();
    }

    let container = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .overflow_hidden()
        .children(rendered_items);

    let animated = if is_collapsed {
        container
            .with_animation(
                ElementId::Name(format!("group-anim-close-{}-{}", group_idx, anim_token).into()),
                Animation::new(Duration::from_millis(200)).with_easing(gpui::ease_in_out),
                move |el, delta| {
                    let progress = (1.0 - delta).clamp(0.0, 1.0);
                    el.max_h(px(base_height * progress)).opacity(progress)
                },
            )
            .into_any_element()
    } else {
        container
            .with_animation(
                ElementId::Name(format!("group-anim-open-{}-{}", group_idx, anim_token).into()),
                Animation::new(Duration::from_millis(200)).with_easing(gpui::ease_in_out),
                move |el, delta| {
                    let progress = delta.clamp(0.0, 1.0);
                    el.max_h(px(base_height * progress)).opacity(progress)
                },
            )
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(header)
        .child(animated)
        .into_any_element()
}

fn menu_sub_item(
    item: MenuEntryView,
    current: &SettingsTab,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let active = &item.tab == current;
    let active_border = widget_core::theme::with_alpha(t.accent, 0.28);
    let hover_bg = t.bg_hover;
    let target_tab = item.tab;

    let handler = cx.listener(move |this, _: &ClickEvent, window, cx| {
        if let SettingsTab::Plugin(ref pid) = target_tab {
            let need_build = this
                .active_plugin_settings
                .as_ref()
                .is_none_or(|(cached_id, _)| cached_id != pid);
            if need_build {
                let builder = cx
                    .try_global::<widget_core::BuildPluginSettingsViewCallback>()
                    .cloned();
                let view = builder.and_then(|cb| (cb.0)(pid, window, cx));
                this.active_plugin_settings = view.map(|v| (pid.clone(), v));
            }
        } else {
            this.active_plugin_settings = None;
        }
        this.settings_tab = target_tab.clone();
        if this.settings_tab == SettingsTab::Logs {
            this.logs_snapshot = None;
        }
        cx.notify();
    });

    div()
        .id(ElementId::Name(item.id))
        .flex()
        .items_center()
        .w_full()
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .when(active, |d| {
            d.bg(t.accent_soft).border_1().border_color(active_border)
        })
        .cursor_pointer()
        .hover(move |s: gpui::StyleRefinement| if !active { s.bg(hover_bg) } else { s })
        .on_click(handler)
        .child(
            div()
                .text_sm()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { t.accent } else { t.text_secondary })
                .child(item.label),
        )
}

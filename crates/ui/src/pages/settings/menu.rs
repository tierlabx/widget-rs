use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::IconName;

use super::menu_groups::{collect_menu_groups, render_menu_group};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    General,
    Appearance,
    Logs,
    Shortcuts,
    About,
    Update,
    /// 内嵌的小组件设置页（存放 plugin_id）
    Plugin(String),
}

pub fn render_settings_menu(
    current_tab: &SettingsTab,
    search_input: &Option<Entity<gpui_component::input::InputState>>,
    collapsed_groups: [bool; 4],
    anim_tokens: [u32; 4],
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let search_input = search_input.clone();

    let query = search_input
        .as_ref()
        .map(|input| input.read(cx).value().trim().to_lowercase())
        .unwrap_or_default();
    let is_searching = !query.is_empty();

    let search_input_for_clear = search_input.clone();
    let clear_handler = cx.listener(move |this, _: &ClickEvent, window, cx| {
        if search_input_for_clear.is_some() {
            let new_input = cx.new(|cx| {
                gpui_component::input::InputState::new(window, cx).placeholder("搜索设置...")
            });
            cx.subscribe(
                &new_input,
                |_this: &mut crate::main_window::MainWindow,
                 _input: Entity<gpui_component::input::InputState>,
                 event: &gpui_component::input::InputEvent,
                 cx| {
                    if let gpui_component::input::InputEvent::Change = event {
                        cx.notify();
                    }
                },
            )
            .detach();
            this.settings_search_input = Some(new_input);
            cx.notify();
        }
    });

    let groups = collect_menu_groups(&query, is_searching, cx);
    let total_matches: usize = groups.iter().map(|g| g.items.len()).sum();
    let rendered_groups: Vec<gpui::AnyElement> = groups
        .into_iter()
        .map(|group| {
            render_menu_group(
                group,
                current_tab,
                is_searching,
                collapsed_groups,
                anim_tokens,
                cx,
            )
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(190.0))
        .h_full()
        .bg(t.bg_sidebar)
        .border_r_1()
        .border_color(t.border)
        .p(px(16.0))
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(4.0))
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border)
                .rounded(px(6.0))
                .child(
                    div()
                        .text_color(t.text_secondary)
                        .child(gpui_component::Icon::new(IconName::Search)),
                )
                .child(div().flex_1().when_some(search_input, |d, input| {
                    d.child(Input::new(&input).appearance(false).bordered(false))
                }))
                .when(is_searching, |d| {
                    let h_bg = t.bg_hover;
                    let h_fg = t.text_primary;
                    d.child(
                        div()
                            .id("clear-search-btn")
                            .cursor_pointer()
                            .p(px(2.0))
                            .rounded(px(4.0))
                            .text_color(t.text_secondary)
                            .hover(move |s| s.text_color(h_fg).bg(h_bg))
                            .on_click(clear_handler)
                            .child(gpui_component::Icon::new(IconName::Close)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(rendered_groups)
                .when(is_searching && total_matches == 0, |d| {
                    d.child(
                        div()
                            .px(px(8.0))
                            .py(px(12.0))
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("未找到匹配栏目"),
                    )
                }),
        )
}

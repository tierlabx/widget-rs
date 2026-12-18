use gpui::*;
use widget_core::theme::{current_panel_palette, with_alpha};

/// 渲染微缩预览视图
pub fn render_preview(plugin_id: &str) -> impl IntoElement {
    let t = current_panel_palette();
    let well_bg = t.bg_elevated;
    let well_border = t.border_subtle;

    match plugin_id {
        "sticky_widget" => div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .p(px(12.0))
            .rounded(px(6.0))
            .bg(well_bg)
            .border_1()
            .border_color(well_border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .w_full()
                    .p(px(8.0))
                    .bg(t.bg_surface)
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_primary)
                            .font_weight(FontWeight::BOLD)
                            .child("桌面便签"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("支持 Markdown 语法与多种便签主题..."),
                    ),
            ),
        "todo_widget" => div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .w_full()
            .h_full()
            .p(px(12.0))
            .rounded(px(6.0))
            .bg(well_bg)
            .border_1()
            .border_color(well_border)
            .children(
                [
                    ("完成季度代码评审", true),
                    ("修复控制面板布局 Bug", false),
                    ("测试桌面常驻特性", false),
                ]
                .iter()
                .map(|(text, done)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(12.0))
                                .h(px(12.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(if *done { t.accent } else { t.border })
                                .bg(if *done { t.accent } else { rgba(0x00000000) })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(if *done {
                                    div().text_color(t.text_on_accent).child(
                                        gpui_component::Icon::new(gpui_component::IconName::Check)
                                            .size(px(8.0)),
                                    )
                                } else {
                                    div()
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if *done { t.text_muted } else { t.text_primary })
                                .child(*text),
                        )
                }),
            ),
        "stretchly_widget" => div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h_full()
            .p(px(12.0))
            .rounded(px(6.0))
            .bg(well_bg)
            .border_1()
            .border_color(well_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .h_full()
                    .bg(t.accent_soft)
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(with_alpha(t.accent, 0.35))
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.accent)
                            .font_weight(FontWeight::BOLD)
                            .child("休息提醒 - 专注中..."),
                    ),
            ),
        "fences_widget" => div()
            .flex()
            .flex_wrap()
            .content_start()
            .gap(px(6.0))
            .w_full()
            .h_full()
            .p(px(10.0))
            .rounded(px(6.0))
            .bg(well_bg)
            .border_1()
            .border_color(well_border)
            .children(["代码", "文档", "工具", "杂项"].iter().map(|label| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.0))
                    .p(px(6.0))
                    .w(px(48.0))
                    .child(
                        div()
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .bg(with_alpha(t.accent, 0.16))
                            .flex()
                            .justify_center()
                            .items_center()
                            .text_color(t.accent)
                            .child(
                                gpui_component::Icon::new(gpui_component::IconName::Folder)
                                    .size(px(14.0)),
                            ),
                    )
                    .child(div().text_xs().text_color(t.text_secondary).child(*label))
            })),
        _ => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .h_full()
            .p(px(12.0))
            .rounded(px(6.0))
            .bg(well_bg)
            .border_1()
            .border_color(well_border)
            .child(
                div()
                    .text_sm()
                    .text_color(t.text_secondary)
                    .child("扩展桌面小组件"),
            ),
    }
}

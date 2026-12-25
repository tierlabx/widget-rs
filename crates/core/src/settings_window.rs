use gpui::*;

/// 渲染内嵌于控制面板设置页的页面标题与副标题（与主面板 `layout::page_header` 风格一致）
pub fn settings_page_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
) -> impl IntoElement {
    let t = crate::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(t.text_secondary)
                .child(subtitle.into()),
        )
}

/// 渲染标准设置区块小标题（跟随当前激活主题 panel 色板）
pub fn settings_section_header(title: impl Into<SharedString>) -> impl IntoElement {
    let t = crate::theme::current_panel_palette();
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.text_secondary)
        .pt(px(4.0))
        .pb(px(2.0))
        .child(title.into())
}

/// 标准设置卡片容器（跟随当前激活主题 panel 色板与圆角）
pub fn settings_card() -> Div {
    let t = crate::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(t.shape.radius_card))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
}

/// 标准设置行容器（与主面板 `layout::settings_row` 间距与分割线一致）
pub fn settings_row(has_border_bottom: bool) -> Div {
    let t = crate::theme::current_panel_palette();
    let row = div()
        .flex()
        .justify_between()
        .items_center()
        .gap(px(12.0))
        .w_full()
        .px(px(20.0))
        .py(px(14.0));

    if has_border_bottom {
        row.border_b_1().border_color(t.border_subtle)
    } else {
        row
    }
}

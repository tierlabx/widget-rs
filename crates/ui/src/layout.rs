use gpui::*;

pub fn page_header(title: &str, subtitle: &str) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_3xl()
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_base()
                .text_color(t.text_secondary)
                .child(subtitle.to_string()),
        )
}

pub fn section_title(title: &str) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    div()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_secondary)
        .child(title.to_string())
}

pub fn settings_card() -> Div {
    let t = widget_core::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(t.shape.radius_card))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
}

pub fn settings_row(has_border_bottom: bool) -> Div {
    let t = widget_core::theme::current_panel_palette();
    let row = div()
        .flex()
        .justify_between()
        .items_center()
        .w_full()
        .p(px(20.0));

    if has_border_bottom {
        row.border_b_1().border_color(t.border_subtle)
    } else {
        row
    }
}

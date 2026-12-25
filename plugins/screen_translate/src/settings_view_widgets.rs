use crate::settings_view::TranslateSettingsView;
use gpui::*;
use gpui_component::input::{Input, InputState};

pub(crate) fn toggle_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    value: bool,
    with_top_border: bool,
    on_toggle: impl Fn(&mut TranslateSettingsView, &mut Context<TranslateSettingsView>) + 'static,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(20.0))
        .py(px(14.0));
    if with_top_border {
        row = row.border_t_1().border_color(t.border_subtle);
    }

    row.child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.0))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .child(label.into()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.text_secondary)
                    .child(desc.into()),
            ),
    )
    .child(
        div()
            .id(id.into())
            .px(px(12.0))
            .py(px(5.0))
            .rounded(px(999.0))
            .cursor_pointer()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .bg(if value { t.accent } else { t.bg_elevated })
            .border_1()
            .border_color(if value { t.accent } else { t.border })
            .text_color(if value {
                t.text_on_accent
            } else {
                t.text_secondary
            })
            .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, cx)))
            .child(if value { "已开启" } else { "已关闭" }),
    )
}

pub(crate) fn cycle_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    value_label: impl Into<SharedString>,
    with_top_border: bool,
    on_cycle: impl Fn(&mut TranslateSettingsView, &mut Context<TranslateSettingsView>) + 'static,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let mut left = div().flex().flex_col().gap(px(2.0)).child(
        div()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_primary)
            .child(label.into()),
    );
    if let Some(desc_text) = desc {
        left = left.child(
            div()
                .text_xs()
                .text_color(t.text_secondary)
                .child(desc_text),
        );
    }

    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(20.0))
        .py(px(14.0));
    if with_top_border {
        row = row.border_t_1().border_color(t.border_subtle);
    }

    row.child(left).child(
        div()
            .id(id.into())
            .px(px(12.0))
            .py(px(5.0))
            .rounded(px(t.shape.radius_control))
            .cursor_pointer()
            .text_xs()
            .bg(t.bg_elevated)
            .border_1()
            .border_color(t.border)
            .hover(move |s| s.bg(hover_bg))
            .text_color(t.text_primary)
            .on_click(cx.listener(move |this, _, _, cx| on_cycle(this, cx)))
            .child(value_label.into()),
    )
}

pub(crate) fn input_field(
    label: &str,
    input: &Entity<InputState>,
    cx: &Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(px(20.0))
        .py(px(12.0))
        .border_t_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(label.to_string()),
        )
        .child(
            div()
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(t.shape.radius_control))
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border)
                .child(Input::new(input).appearance(false).bordered(false)),
        )
}

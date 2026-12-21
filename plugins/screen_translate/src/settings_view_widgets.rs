use crate::settings_view::TranslateSettingsView;
use gpui::*;
use gpui_component::input::{Input, InputState};

pub(crate) fn toggle_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    value: bool,
    on_toggle: impl Fn(&mut TranslateSettingsView, &mut Context<TranslateSettingsView>) + 'static,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xe6edf3))
                        .child(label.into()),
                )
                .child(div().text_xs().text_color(rgb(0x8b949e)).child(desc.into())),
        )
        .child(
            div()
                .id(id.into())
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(999.0))
                .cursor_pointer()
                .text_xs()
                .bg(if value { rgb(0x238636) } else { rgb(0x21262d) })
                .text_color(if value { rgb(0xffffff) } else { rgb(0x8b949e) })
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
    let mut left = div().flex().flex_col().gap(px(2.0)).child(
        div()
            .text_sm()
            .text_color(rgb(0xe6edf3))
            .child(label.into()),
    );
    if let Some(desc_text) = desc {
        left = left.child(div().text_xs().text_color(rgb(0x8b949e)).child(desc_text));
    }

    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(14.0))
        .py(px(10.0));
    if with_top_border {
        row = row.border_t_1().border_color(rgb(0x21262d));
    }

    row.child(left).child(
        div()
            .id(id.into())
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .text_xs()
            .bg(rgb(0x21262d))
            .text_color(rgb(0xe6edf3))
            .on_click(cx.listener(move |this, _, _, cx| on_cycle(this, cx)))
            .child(value_label.into()),
    )
}

pub(crate) fn input_field(label: &str, input: &Entity<InputState>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(14.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(rgb(0x21262d))
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x8b949e))
                .child(label.to_string()),
        )
        .child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(rgb(0x0d1117))
                .border_1()
                .border_color(rgb(0x30363d))
                .child(Input::new(input).appearance(false).bordered(false)),
        )
}

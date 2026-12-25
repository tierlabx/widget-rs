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

/// 自由快捷键录制行（点击进入按键捕获态，支持任意修饰键 + 主键组合）
pub(crate) fn hotkey_recorder_row(
    hotkey_label: &str,
    recording: bool,
    focus_handle: &FocusHandle,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let accent = t.accent;
    let focus_clone = focus_handle.clone();

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(20.0))
        .py(px(14.0))
        .border_t_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child("自定义全局热键"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if recording { accent } else { t.text_secondary })
                        .child(if recording {
                            "请直接按下目标组合键（Esc 取消录制）"
                        } else {
                            "支持 Ctrl / Alt / Shift / Win 与字母、数字、F1-F12、空格及标点"
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .id("st-hotkey-record-btn")
                        .track_focus(focus_handle)
                        .px(px(12.0))
                        .py(px(5.0))
                        .rounded(px(t.shape.radius_control))
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .bg(if recording {
                            widget_core::theme::with_alpha(accent, 0.16)
                        } else {
                            t.bg_elevated
                        })
                        .border_1()
                        .border_color(if recording { accent } else { t.border })
                        .hover(move |s| if recording { s } else { s.bg(hover_bg) })
                        .text_color(if recording { accent } else { t.text_primary })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.begin_hotkey_recording(&focus_clone, window, cx);
                        }))
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                            this.handle_hotkey_keydown(ev, cx);
                        }))
                        .child(if recording {
                            "等待按键...".to_string()
                        } else {
                            format!("录制 ({hotkey_label})")
                        }),
                )
                .child(
                    div()
                        .id("st-hotkey-reset-btn")
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(t.shape.radius_control))
                        .cursor_pointer()
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border)
                        .hover(move |s| s.bg(hover_bg))
                        .text_xs()
                        .text_color(t.text_secondary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reset_default_hotkey(cx);
                        }))
                        .child("重置"),
                ),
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

/// 渲染原词高亮背景色选择器（含实时效果预览胶囊、6 套荧光预设色块与自定义 HEX 输入框）
pub(crate) fn highlight_color_picker(
    current_hex: &str,
    current_rgba: Rgba,
    presets: &[(&'static str, &'static str)],
    input: &Entity<InputState>,
    on_pick: impl Fn(
            &mut TranslateSettingsView,
            &'static str,
            &mut Window,
            &mut Context<TranslateSettingsView>,
        ) + 'static,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let preview_fg = widget_core::theme::contrast_text_on(current_rgba);
    let current_lower = current_hex.trim().to_ascii_lowercase();
    let on_pick = std::rc::Rc::new(on_pick);

    let swatches = presets.iter().enumerate().map(|(idx, (name, hex))| {
        let swatch_color = widget_core::theme::rgb_u32(
            widget_core::theme::parse_hex_color(hex).unwrap_or(0xfde047),
        );
        let is_selected = current_lower == *hex;
        let on_pick = std::rc::Rc::clone(&on_pick);
        let hex_val = *hex;
        let label_name = *name;

        div()
            .id(SharedString::from(format!("st-hl-swatch-{idx}")))
            .flex()
            .items_center()
            .justify_center()
            .w(px(26.0))
            .h(px(26.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .border_2()
            .border_color(if is_selected {
                t.text_primary
            } else {
                t.border
            })
            .child(
                div()
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded(px(4.0))
                    .bg(swatch_color),
            )
            .tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(label_name).build(window, cx)
            })
            .on_click(cx.listener(move |this, _, window, cx| on_pick(this, hex_val, window, cx)))
    });

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .px(px(20.0))
        .py(px(14.0))
        .border_t_1()
        .border_color(t.border_subtle)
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
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child("原词高亮背景色"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child("实色荧光底覆盖原词并自动匹配高对比文字色"),
                        ),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(2.0))
                        .bg(current_rgba)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(preview_fg)
                        .child("Hello / 示例词"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(div().flex().items_center().gap(px(6.0)).children(swatches))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().text_xs().text_color(t.text_muted).child("HEX"))
                        .child(
                            div()
                                .w(px(110.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(t.shape.radius_control))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .child(Input::new(input).appearance(false).bordered(false)),
                        ),
                ),
        )
}

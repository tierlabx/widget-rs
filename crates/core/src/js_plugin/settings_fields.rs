use gpui::*;
use gpui_component::input::Input;

use super::manifest::{JsSettingField, JsSettingFieldType};
use super::settings_view::JsSettingsView;
use crate::settings_row;

/// 渲染单个 JS 设置表单字段
pub(super) fn render_field(
    view: &JsSettingsView,
    field: &JsSettingField,
    has_border_bottom: bool,
    cx: &mut Context<JsSettingsView>,
) -> gpui::AnyElement {
    let t = crate::theme::active_theme(cx).panel;
    let desc = field.description.clone().unwrap_or_default();

    match field.field_type {
        JsSettingFieldType::Boolean => {
            let key = field.key.clone();
            let val = *view.bool_values.get(&key).unwrap_or(&false);
            settings_row(has_border_bottom)
                .child(field_label_block(&field.label, &desc, &t))
                .child(
                    div()
                        .id(SharedString::from(format!("js-set-bool-{}", key)))
                        .cursor_pointer()
                        .w(px(40.0))
                        .h(px(22.0))
                        .rounded_full()
                        .bg(if val { t.accent } else { t.bg_elevated })
                        .border_1()
                        .border_color(if val { t.accent } else { t.border })
                        .flex()
                        .items_center()
                        .px(px(2.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let cur = *this.bool_values.get(&key).unwrap_or(&false);
                            this.bool_values.insert(key.clone(), !cur);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded_full()
                                .bg(if val {
                                    t.text_on_accent
                                } else {
                                    t.text_secondary
                                })
                                .ml(if val { px(18.0) } else { px(0.0) }),
                        ),
                )
                .into_any_element()
        }
        JsSettingFieldType::Select => {
            let key = field.key.clone();
            let selected = view.select_values.get(&key).cloned().unwrap_or_default();
            let options = field.options.clone();
            settings_row(has_border_bottom)
                .child(field_label_block(&field.label, &desc, &t))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_end()
                        .gap(px(6.0))
                        .children(options.into_iter().enumerate().map(|(idx, opt)| {
                            let is_active = opt == selected;
                            let key_c = key.clone();
                            let opt_c = opt.clone();
                            div()
                                .id(SharedString::from(format!("js-set-sel-{}-{}", key_c, idx)))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .text_xs()
                                .bg(if is_active {
                                    t.accent_soft
                                } else {
                                    t.bg_elevated
                                })
                                .border_1()
                                .border_color(if is_active {
                                    crate::theme::with_alpha(t.accent, 0.5)
                                } else {
                                    t.border
                                })
                                .text_color(if is_active {
                                    t.accent
                                } else {
                                    t.text_secondary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_values.insert(key_c.clone(), opt_c.clone());
                                    cx.notify();
                                }))
                                .child(opt)
                        })),
                )
                .into_any_element()
        }
        JsSettingFieldType::Text | JsSettingFieldType::Number | JsSettingFieldType::Secret => {
            let is_secret = field.field_type == JsSettingFieldType::Secret;
            let input_opt = view.text_inputs.get(&field.key).cloned();
            let mut container = div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(6.0))
                .px(px(20.0))
                .py(px(14.0))
                .child(field_label_block(&field.label, &desc, &t));
            if has_border_bottom {
                container = container.border_b_1().border_color(t.border_subtle);
            }
            if let Some(input) = input_opt {
                let elem = if is_secret {
                    Input::new(&input)
                        .appearance(false)
                        .bordered(false)
                        .mask_toggle()
                } else {
                    Input::new(&input).appearance(false).bordered(false)
                };
                container = container.child(
                    div()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(t.shape.radius_control))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border)
                        .child(elem),
                );
            }
            container.into_any_element()
        }
    }
}

fn field_label_block(label: &str, desc: &str, t: &crate::theme::ThemePalette) -> impl IntoElement {
    let mut block = div().flex().flex_col().gap(px(2.0)).child(
        div()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_primary)
            .child(label.to_string()),
    );
    if !desc.is_empty() {
        block = block.child(
            div()
                .text_xs()
                .text_color(t.text_secondary)
                .child(desc.to_string()),
        );
    }
    block
}

use crate::overlay::LookupOverlaySnapshot;
use crate::types::LoadState;
use gpui::*;
use widget_core::theme::ThemePalette;

/// 渲染浮层核心释义区（清晰大字号主释义 + 可选 AI 语境分层，保证最低高度防裁切）
pub fn render_overlay_body(
    snap: &LookupOverlaySnapshot,
    t: &ThemePalette,
    font_scale: f32,
) -> Stateful<Div> {
    let body_px = (13.5 * font_scale).clamp(12.0, 17.0);
    let sub_px = (11.5 * font_scale).clamp(10.5, 14.5);
    let divider_color = widget_core::theme::with_alpha(t.border, 0.55);
    let accent_soft = widget_core::theme::with_alpha(t.accent, 0.14);

    let mut body = div()
        .id("overlay-body-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(28.0))
        .gap(px(8.0))
        .overflow_y_scroll();

    match &snap.dict_state {
        LoadState::Ready(d) => {
            body = body.child(
                div()
                    .w_full()
                    .text_size(px(body_px))
                    .line_height(relative(1.45))
                    .text_color(t.text_primary)
                    .child(d.translation.clone()),
            );
        }
        LoadState::Loading => {
            body = body.child(
                div()
                    .text_size(px(sub_px))
                    .text_color(t.text_secondary)
                    .child("正在获取释义..."),
            );
        }
        LoadState::Error(e) => {
            body = body.child(
                div()
                    .text_size(px(sub_px))
                    .line_height(relative(1.4))
                    .text_color(t.danger)
                    .child(format!("基础查词失败：{e}")),
            );
        }
        LoadState::Idle => {}
    }

    match &snap.ai_state {
        LoadState::Loading => {
            body = body.child(
                div()
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(divider_color)
                    .text_size(px(sub_px))
                    .text_color(t.accent)
                    .child("AI 语境解析中..."),
            );
        }
        LoadState::Ready(ai) => {
            let mut ai_box = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .pt(px(6.0))
                .border_t_1()
                .border_color(divider_color)
                .child(
                    div()
                        .text_size(px((12.5 * font_scale).clamp(11.0, 16.0)))
                        .line_height(relative(1.45))
                        .text_color(t.accent)
                        .child(format!("语境：{}", ai.meaning_in_context)),
                );
            if let Some(line) = &ai.line_translation {
                ai_box = ai_box.child(
                    div()
                        .text_size(px(sub_px))
                        .line_height(relative(1.4))
                        .text_color(t.text_secondary)
                        .child(line.clone()),
                );
            }
            if !ai.alternatives.is_empty() {
                let pills = ai.alternatives.iter().map(|alt| {
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .bg(accent_soft)
                        .text_size(px((10.5 * font_scale).clamp(9.5, 13.0)))
                        .text_color(t.text_secondary)
                        .child(alt.clone())
                });
                ai_box = ai_box.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .children(pills),
                );
            }
            body = body.child(ai_box);
        }
        LoadState::Error(err) => {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(divider_color)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(sub_px))
                            .text_color(t.danger)
                            .truncate()
                            .child(format!("AI 解释失败：{err}")),
                    )
                    .child(
                        div()
                            .id("overlay-ai-retry")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(t.bg_hover)
                            .text_size(px(sub_px))
                            .text_color(t.text_primary)
                            .on_click(|_, _, cx| crate::retry_ai_lookup(cx))
                            .child("重试"),
                    ),
            );
        }
        _ => {}
    }
    body
}

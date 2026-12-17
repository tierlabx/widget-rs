use crate::overlay::LookupOverlaySnapshot;
use crate::types::LoadState;
use gpui::*;

/// 渲染浮层中部可滚动释义区（本地词典 / 在线快译 + AI 语境精译 + 失败重试）
pub fn render_overlay_body(snap: &LookupOverlaySnapshot) -> Stateful<Div> {
    let mut body = div()
        .id("overlay-body-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(6.0))
        .overflow_y_scroll();

    match &snap.dict_state {
        LoadState::Ready(d) => {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(0xc9d1d9))
                    .child(d.translation.clone()),
            );
        }
        LoadState::Loading => {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x8b949e))
                    .child("正在获取释义..."),
            );
        }
        LoadState::Error(e) => {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(0xf85149))
                    .child(format!("基础查词失败：{e}")),
            );
        }
        LoadState::Idle => {}
    }

    match &snap.ai_state {
        LoadState::Loading => {
            body = body.child(
                div()
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(rgb(0x21262d))
                    .text_xs()
                    .text_color(rgb(0x58a6ff))
                    .child("AI 语境解析中..."),
            );
        }
        LoadState::Ready(ai) => {
            let mut ai_box = div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .pt(px(4.0))
                .border_t_1()
                .border_color(rgb(0x21262d))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x79c0ff))
                        .child(format!("语境：{}", ai.meaning_in_context)),
                );
            if let Some(line) = &ai.line_translation {
                ai_box = ai_box.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x8b949e))
                        .child(line.clone()),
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
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(rgb(0x21262d))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(rgb(0xf85149))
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
                            .bg(rgb(0x21262d))
                            .text_xs()
                            .text_color(rgb(0xe6edf3))
                            .on_click(|_, _, cx| crate::retry_ai_lookup(cx))
                            .child("重试"),
                    ),
            );
        }
        _ => {}
    }
    body
}

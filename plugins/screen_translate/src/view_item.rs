use crate::history;
use crate::types::HistoryItem;
use crate::view::TranslateWidget;
use gpui::*;
use gpui_component::{Icon, IconName};

/// 渲染桌面卡片中的单条查词历史项（支持点击展开语境、朗读、复制、收藏）
pub fn render_history_item(
    item: &HistoryItem,
    is_copied: bool,
    is_expanded: bool,
    cx: &mut Context<TranslateWidget>,
) -> Div {
    let id = item.id;
    let summary = if !item.ai_summary.is_empty() {
        item.ai_summary.clone()
    } else if !item.dict_summary.is_empty() {
        item.dict_summary.clone()
    } else {
        "暂无释义".to_string()
    };
    let word_copy = item.word.clone();
    let word_speak = item.word.clone();
    let is_starred = item.starred;

    let mut row = div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(rgba(0xffffff0a))
        .hover(|s| s.bg(rgba(0xffffff14)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .id(SharedString::from(format!("hist-open-{id}")))
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_expanded(id);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xf0f6fc))
                                .truncate()
                                .child(item.word.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .truncate()
                                .child(summary),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-speak-{id}")))
                                .px(px(4.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .hover(|s| s.bg(rgba(0xffffff18)).text_color(rgb(0xe6edf3)))
                                .on_click(move |_, _, _| {
                                    crate::tts::speak_word_async(word_speak.clone());
                                })
                                .child("读"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-copy-{id}")))
                                .p(px(3.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .text_color(if is_copied {
                                    rgb(0x3fb950)
                                } else {
                                    rgb(0x8b949e)
                                })
                                .hover(|s| s.bg(rgba(0xffffff18)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        word_copy.clone(),
                                    ));
                                    this.set_copied(id);
                                    cx.notify();
                                }))
                                .child(
                                    Icon::new(if is_copied {
                                        IconName::Check
                                    } else {
                                        IconName::Copy
                                    })
                                    .size(px(12.0)),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-star-{id}")))
                                .p(px(3.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .text_color(if is_starred {
                                    rgb(0xe3b341)
                                } else {
                                    rgb(0x8b949e)
                                })
                                .hover(|s| s.bg(rgba(0xffffff18)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let _ = history::toggle_starred(id);
                                    this.reload_items();
                                    cx.notify();
                                }))
                                .child(Icon::new(IconName::Star).size(px(12.0))),
                        ),
                ),
        );

    if is_expanded && !item.context_line.is_empty() {
        row = row.child(
            div()
                .pt(px(3.0))
                .border_t_1()
                .border_color(rgba(0xffffff12))
                .text_xs()
                .text_color(rgb(0x8b949e))
                .child(item.context_line.clone()),
        );
    }
    row
}

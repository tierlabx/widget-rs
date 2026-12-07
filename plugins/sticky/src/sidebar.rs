use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{Icon, IconName};

use crate::model::{StickyNote, STICKY_THEMES};

/// 便签拖拽排序载荷
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedNote {
    pub from_idx: usize,
}

/// 便签拖拽跟随预览
struct NoteDragPreview {
    text: String,
    bg_hex: u32,
    text_hex: u32,
}

impl Render for NoteDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.0))
            .py(px(5.0))
            .bg(rgb(self.bg_hex))
            .rounded(px(6.0))
            .border_1()
            .border_color(rgb(self.text_hex))
            .shadow_lg()
            .text_size(px(11.0))
            .text_color(rgb(self.text_hex))
            .child(self.text.clone())
    }
}

/// 渲染便签左侧外置实体索引耳签轨（宽度 58px，激活外凸 6px 晶蓝耳，休眠内缩透出壁纸）
pub fn render_sidebar<V: 'static>(
    notes: &[StickyNote],
    current_idx: usize,
    tab_scroll_handle: &ScrollHandle,
    on_select: impl Fn(&mut V, &mut Window, &mut Context<V>, usize) + 'static + Clone,
    on_new: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static + Clone,
    on_reorder: impl Fn(&mut V, &mut Window, &mut Context<V>, usize, usize) + 'static + Clone,
    cx: &mut Context<V>,
) -> impl IntoElement {
    div()
        .w(px(58.0))
        .h_full()
        .min_h_0()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(4.0))
        .pt(px(20.0))
        .pb(px(8.0))
        .overflow_hidden()
        // 各便签外置索引耳签独立滚动列表
        .child(
            div()
                .id("sticky-tabs-scroll")
                .flex_initial()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(4.0))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .track_scroll(tab_scroll_handle)
                .children(notes.iter().enumerate().map(|(idx, note)| {
                    let is_active = idx == current_idx;
                    let note_theme = &STICKY_THEMES[note.color_index.min(STICKY_THEMES.len() - 1)];
                    let tab_label = note.tab_label(idx);

                    let preview_text = note.tab_label(idx);
                    let preview_bg = note_theme.bg_hex;
                    let preview_text_hex = note_theme.text_hex;
                    let on_reorder = on_reorder.clone();
                    let on_select = on_select.clone();

                    div()
                        .relative()
                        .w(if is_active { px(58.0) } else { px(52.0) })
                        .h(if is_active { px(32.0) } else { px(30.0) })
                        .flex_shrink_0()
                        .rounded_l(if is_active { px(8.0) } else { px(7.0) })
                        .px(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .cursor_grab()
                        .text_size(px(11.0))
                        .font_weight(if is_active {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_active {
                            rgb(0xffffff)
                        } else {
                            rgb(0xdde6f2)
                        })
                        .bg(if is_active {
                            rgb(0x186ad0)
                        } else {
                            rgba(0x070d189e)
                        })
                        .border_t_1()
                        .border_l_1()
                        .border_b_1()
                        .border_color(if is_active {
                            rgba(0xa8e8ff72)
                        } else {
                            rgba(0xa8dcff33)
                        })
                        .hover(move |s| {
                            if is_active {
                                s.bg(rgb(0x1e74d8))
                            } else {
                                s.w(px(55.0)).bg(rgba(0x070d18c4)).text_color(rgb(0xf5f8fc))
                            }
                        })
                        .id(ElementId::Name(format!("sticky-tab-{idx}").into()))
                        .drag_over::<DraggedNote>(|s, _, _, _| {
                            s.border_color(rgb(0x56ccf2)).bg(rgba(0x56ccf238))
                        })
                        .on_drop(cx.listener(move |this, drag: &DraggedNote, window, cx| {
                            on_reorder(this, window, cx, drag.from_idx, idx);
                        }))
                        .on_drag(DraggedNote { from_idx: idx }, move |_, _, _, cx| {
                            cx.new(|_| NoteDragPreview {
                                text: preview_text.clone(),
                                bg_hex: preview_bg,
                                text_hex: preview_text_hex,
                            })
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_select(this, window, cx, idx);
                        }))
                        // 休眠耳左上角 5px 语义色点（和纸色识别）
                        .when(!is_active, |d: Stateful<Div>| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(5.0))
                                    .top(px(5.0))
                                    .w(px(5.0))
                                    .h(px(5.0))
                                    .rounded_full()
                                    .bg(rgb(note_theme.bg_hex)),
                            )
                        })
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_align(TextAlign::Center)
                                .child(tab_label),
                        )
                })),
        )
        // 底部新建便签耳签按钮（内缩轻透玻璃耳）
        .child({
            let on_new = on_new.clone();
            div()
                .w(px(52.0))
                .h(px(28.0))
                .flex_shrink_0()
                .rounded_l(px(7.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(rgba(0xe2ecf8cc))
                .bg(rgba(0x070d187a))
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(rgba(0xa8dcff24))
                .hover(|s| s.w(px(55.0)).bg(rgba(0x070d18bd)).text_color(rgb(0x8ce0fa)))
                .id("sticky-new-tab")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_new(this, window, cx);
                }))
                .child(Icon::new(IconName::Plus).size(px(12.0)))
        })
}

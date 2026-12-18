use gpui::*;
use gpui_component::{Icon, IconName};
use widget_core::theme::{rgb_u32, with_alpha};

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

/// 渲染便签左侧外置实体索引耳签轨（各耳签颜色直接跟随对应便签所选内容配色）
pub fn render_sidebar<V: 'static>(
    notes: &[StickyNote],
    current_idx: usize,
    tab_scroll_handle: &ScrollHandle,
    on_select: impl Fn(&mut V, &mut Window, &mut Context<V>, usize) + 'static + Clone,
    on_new: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static + Clone,
    on_reorder: impl Fn(&mut V, &mut Window, &mut Context<V>, usize, usize) + 'static + Clone,
    cx: &mut Context<V>,
) -> impl IntoElement {
    let active_note_theme = notes
        .get(current_idx)
        .or_else(|| notes.first())
        .map(|n| &STICKY_THEMES[n.color_index.min(STICKY_THEMES.len() - 1)])
        .unwrap_or(&STICKY_THEMES[0]);
    let add_bg = with_alpha(rgb_u32(active_note_theme.header_hex), 0.78);
    let add_hover_bg = rgb_u32(active_note_theme.bg_hex);
    let add_border = with_alpha(rgb_u32(active_note_theme.border_hex), 0.78);
    let add_text = rgb_u32(active_note_theme.muted_text_hex);
    let add_hover_text = rgb_u32(active_note_theme.text_hex);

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

                    let tab_bg = if is_active {
                        rgb_u32(note_theme.bg_hex)
                    } else {
                        with_alpha(rgb_u32(note_theme.header_hex), 0.82)
                    };
                    let tab_hover_bg = if is_active {
                        rgb_u32(note_theme.btn_hover_hex)
                    } else {
                        rgb_u32(note_theme.bg_hex)
                    };
                    let tab_text = if is_active {
                        rgb_u32(note_theme.text_hex)
                    } else {
                        rgb_u32(note_theme.muted_text_hex)
                    };
                    let tab_hover_text = rgb_u32(note_theme.text_hex);
                    let tab_border = if is_active {
                        rgb_u32(note_theme.border_hex)
                    } else {
                        with_alpha(rgb_u32(note_theme.border_hex), 0.78)
                    };
                    let drag_border = rgb_u32(note_theme.text_hex);
                    let drag_bg = with_alpha(rgb_u32(note_theme.bg_hex), 0.92);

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
                        .text_color(tab_text)
                        .bg(tab_bg)
                        .border_t_1()
                        .border_l_1()
                        .border_b_1()
                        .border_color(tab_border)
                        .hover(move |s| {
                            if is_active {
                                s.bg(tab_hover_bg)
                            } else {
                                s.w(px(55.0)).bg(tab_hover_bg).text_color(tab_hover_text)
                            }
                        })
                        .id(ElementId::Name(format!("sticky-tab-{idx}").into()))
                        .drag_over::<DraggedNote>(move |s, _, _, _| {
                            s.border_color(drag_border).bg(drag_bg)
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
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_align(TextAlign::Center)
                                .child(tab_label),
                        )
                })),
        )
        // 底部新建便签耳签按钮（跟随当前便签内容配色）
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
                .text_color(add_text)
                .bg(add_bg)
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(add_border)
                .hover(move |s| s.w(px(55.0)).bg(add_hover_bg).text_color(add_hover_text))
                .id("sticky-new-tab")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_new(this, window, cx);
                }))
                .child(Icon::new(IconName::Plus).size(px(12.0)))
        })
}

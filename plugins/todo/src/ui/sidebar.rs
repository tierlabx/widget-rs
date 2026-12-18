use gpui::prelude::FluentBuilder;
use gpui::*;
use widget_core::theme::{active_theme, contrast_text_on, rgb_u32, with_alpha};

use crate::model::{TodoTag, GANTT_COLORS};

/// 标签拖拽排序载荷
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedTag {
    pub from_idx: usize,
}

/// 标签拖拽跟随预览
struct TagDragPreview {
    text: String,
    color_hex: u32,
}

impl Render for TagDragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = active_theme(cx).widget;
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(4.0))
            .bg(if t.is_pure_transparent() {
                rgba(0x0a101ce6)
            } else {
                t.bg_base
            })
            .rounded(px(6.0))
            .border_1()
            .border_color(rgb(self.color_hex))
            .shadow_lg()
            .child(
                div()
                    .w(px(3.0))
                    .h(px(12.0))
                    .rounded_full()
                    .bg(rgb(self.color_hex)),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .child(self.text.clone()),
            )
    }
}

/// 左侧分类侧边栏渲染参数
pub struct SidebarProps<'a> {
    pub tags: &'a [TodoTag],
    pub active_tag_id: &'a str,
    pub scroll_handle: &'a ScrollHandle,
}

/// 渲染左侧外置实体索引耳签轨（休眠态跟随内容区主题，激活态跟随分类色/主题强调色）
pub fn render_sidebar<V: 'static>(
    props: SidebarProps<'_>,
    on_select_tag: impl Fn(&mut V, &mut Window, &mut Context<V>, String) + 'static + Clone,
    on_edit_tag: impl Fn(&mut V, &mut Window, &mut Context<V>, TodoTag) + 'static + Clone,
    on_add_tag_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static + Clone,
    on_reorder_tag: impl Fn(&mut V, &mut Window, &mut Context<V>, usize, usize) + 'static + Clone,
    cx: &mut Context<V>,
) -> impl IntoElement {
    let tags = props.tags;
    let active_tag_id = props.active_tag_id.to_string();
    let scroll_handle = props.scroll_handle;

    let t = active_theme(cx).widget;
    let is_pure = t.is_pure_transparent();
    let inactive_bg = if is_pure { t.bg_elevated } else { t.bg_base };
    let inactive_hover_bg = t.bg_hover;
    let inactive_border = if is_pure { t.border_subtle } else { t.border };
    let inactive_text = if is_pure {
        t.text_primary
    } else {
        t.text_secondary
    };
    let hover_text = t.text_primary;
    let all_active_bg = t.accent;
    let all_active_hover_bg = with_alpha(t.accent, 0.88);
    let all_active_text = t.text_on_accent;
    let all_active_border = with_alpha(t.text_on_accent, 0.30);
    let drag_accent = t.accent;
    let drag_soft = t.accent_soft;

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
        // 1. "全部" 分类耳签（固定在顶部，跟随内容区主题色）
        .child({
            let is_active = active_tag_id == "all";
            let on_select = on_select_tag.clone();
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
                .cursor_pointer()
                .text_size(px(11.0))
                .font_weight(if is_active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if is_active {
                    all_active_text
                } else {
                    inactive_text
                })
                .bg(if is_active {
                    all_active_bg
                } else {
                    inactive_bg
                })
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(if is_active {
                    all_active_border
                } else {
                    inactive_border
                })
                .hover(move |s| {
                    if is_active {
                        s.bg(all_active_hover_bg)
                    } else {
                        s.w(px(55.0))
                            .bg(inactive_hover_bg)
                            .text_color(hover_text)
                    }
                })
                .drag_over::<DraggedTag>(move |s, _, _, _| {
                    s.border_color(drag_accent).bg(drag_soft)
                })
                .id("todo-tab-all")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_select(this, window, cx, "all".to_string());
                }))
                .child("全部")
        })
        // 2. 各自定义分类耳签（激活态跟随分类自选色，休眠态跟随内容区主题）
        .child(
            div()
                .id("todo-tabs-scroll")
                .flex_initial()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(4.0))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .track_scroll(scroll_handle)
                .children(tags.iter().enumerate().map(|(tag_idx, tag)| {
                    let is_active = active_tag_id == tag.id;
                    let tag_clone = tag.clone();
                    let tag_id_clone = tag.id.clone();
                    let tag_color = &GANTT_COLORS[tag.gantt_color % GANTT_COLORS.len()];
                    let on_select = on_select_tag.clone();
                    let on_edit = on_edit_tag.clone();
                    let on_reorder = on_reorder_tag.clone();
                    let preview_text = tag.name.clone();
                    let preview_color = tag_color.hex;

                    let tag_bg = rgb_u32(tag_color.hex);
                    let tag_hover_bg = with_alpha(tag_bg, 0.88);
                    let tag_text = contrast_text_on(tag_bg);
                    let tag_border = with_alpha(tag_text, 0.30);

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
                        .text_color(if is_active { tag_text } else { inactive_text })
                        .bg(if is_active { tag_bg } else { inactive_bg })
                        .border_t_1()
                        .border_l_1()
                        .border_b_1()
                        .border_color(if is_active {
                            tag_border
                        } else {
                            inactive_border
                        })
                        .hover(move |s| {
                            if is_active {
                                s.bg(tag_hover_bg)
                            } else {
                                s.w(px(55.0))
                                    .bg(inactive_hover_bg)
                                    .text_color(hover_text)
                            }
                        })
                        .id(ElementId::Name(format!("todo-tab-{}", tag.id).into()))
                        .drag_over::<DraggedTag>(move |s, _, _, _| {
                            s.border_color(drag_accent).bg(drag_soft)
                        })
                        .on_drop(cx.listener(move |this, drag: &DraggedTag, window, cx| {
                            on_reorder(this, window, cx, drag.from_idx, tag_idx);
                        }))
                        .on_drag(DraggedTag { from_idx: tag_idx }, move |_, _, _, cx| {
                            cx.new(|_| TagDragPreview {
                                text: preview_text.clone(),
                                color_hex: preview_color,
                            })
                        })
                        .on_click(cx.listener({
                            let tag_id = tag_id_clone.clone();
                            let on_select = on_select.clone();
                            move |this, event: &ClickEvent, window, cx| {
                                if event.click_count() >= 2 {
                                    on_edit(this, window, cx, tag_clone.clone());
                                } else {
                                    on_select(this, window, cx, tag_id.clone());
                                }
                            }
                        }))
                        // 休眠耳左上角 5px 分类色小圆点
                        .when(!is_active, |d: Stateful<Div>| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(5.0))
                                    .top(px(5.0))
                                    .w(px(5.0))
                                    .h(px(5.0))
                                    .rounded_full()
                                    .bg(tag_bg),
                            )
                        })
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_align(TextAlign::Center)
                                .child(tag.name.clone()),
                        )
                })),
        )
        // 3. 底部"+"新建分类耳签按钮（跟随内容区主题）
        .child(
            div()
                .w(px(52.0))
                .h(px(28.0))
                .flex_shrink_0()
                .rounded_l(px(7.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(inactive_text)
                .bg(inactive_bg)
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(inactive_border)
                .hover(move |s| {
                    s.w(px(55.0))
                        .bg(inactive_hover_bg)
                        .text_color(drag_accent)
                })
                .id("todo-add-tag-btn")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_add_tag_click(this, window, cx);
                }))
                .child(gpui_component::Icon::new(gpui_component::IconName::Plus).size(px(12.0))),
        )
}

use gpui::prelude::FluentBuilder;
use gpui::*;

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
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(4.0))
            .bg(rgba(0x0a101ce6))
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
                    .text_color(rgb(0xf5f8fc))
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

/// 渲染左侧外置实体索引耳签轨（宽度 58px，激活外凸 6px 晶蓝耳，休眠内缩透出壁纸）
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
        // 1. "全部" 分类耳签（固定在顶部）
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
                .drag_over::<DraggedTag>(|s, _, _, _| {
                    s.border_color(rgb(0x56ccf2)).bg(rgba(0x56ccf238))
                })
                .id("todo-tab-all")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_select(this, window, cx, "all".to_string());
                }))
                .child("全部")
        })
        // 2. 各自定义分类耳签（独立滚动区，支持拖动排序）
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
                        .id(ElementId::Name(format!("todo-tab-{}", tag.id).into()))
                        .drag_over::<DraggedTag>(|s, _, _, _| {
                            s.border_color(rgb(0x56ccf2)).bg(rgba(0x56ccf238))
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
                                    .bg(rgb(tag_color.hex)),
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
        // 3. 底部"+"新建分类耳签按钮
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
                .text_color(rgba(0xe2ecf8cc))
                .bg(rgba(0x070d187a))
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(rgba(0xa8dcff24))
                .hover(|s| s.w(px(55.0)).bg(rgba(0x070d18bd)).text_color(rgb(0x8ce0fa)))
                .id("todo-add-tag-btn")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_add_tag_click(this, window, cx);
                }))
                .child(gpui_component::Icon::new(gpui_component::IconName::Plus).size(px(12.0))),
        )
}

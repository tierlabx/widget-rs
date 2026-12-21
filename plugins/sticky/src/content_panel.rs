use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Input, Textarea};
use gpui_component::{Icon, IconName};

use crate::model::STICKY_THEMES;
use crate::view::StickyWidget;

/// 渲染便签右侧晶莹外壳与和纸内容卡（标题栏、页码、调色板、图片预览、多行编辑区）
pub(crate) fn render_content_panel(
    view: &StickyWidget,
    cx: &mut Context<StickyWidget>,
) -> impl IntoElement {
    let current_color_index = view.data.current().color_index.min(STICKY_THEMES.len() - 1);
    let theme = &STICKY_THEMES[current_color_index];
    let alpha = if theme.is_dark { 0xe0 } else { 0xf0 };
    let bg_color = rgba((theme.bg_hex << 8) | alpha);
    let header_color = rgba((theme.header_hex << 8) | alpha);
    let text_color = rgb(theme.text_hex);
    let muted_color = rgb(theme.muted_text_hex);
    let border_color = rgb(theme.border_hex);
    let show_palette = view.show_palette;
    let images = &view.data.current().images;
    let note_count = view.data.notes.len();
    let current_idx = view.data.current_index;

    let widget_theme = widget_core::theme::active_theme(cx).widget;
    let is_pure_transparent =
        widget_theme.surface_mode == widget_core::theme::SurfaceMode::PureTransparent;
    let highlight_col = if widget_theme.is_dark {
        rgba(0xffffff28)
    } else {
        rgba(0xffffff66)
    };

    // 外壳跟随全局主题材质与圆角（纯透明模式下隐藏边框与顶部高光线），内部和纸保留便签多色卡
    div()
        .relative()
        .flex_1()
        .h_full()
        .min_h_0()
        .bg(widget_theme.bg_base)
        .rounded(px(widget_theme.shape.radius_widget))
        .when(!is_pure_transparent, |d| {
            d.border_1().border_color(widget_theme.border).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(1.0))
                    .bg(highlight_col),
            )
        })
        .p(px(6.0))
        .overflow_hidden()
        .child(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .rounded(px(10.0))
                .bg(bg_color)
                .border_1()
                .border_color(border_color)
                .overflow_hidden()
                // ── Header ────────────────────────────────────────────
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .h(px(32.0))
                        .px(px(10.0))
                        .bg(header_color)
                        .border_b_1()
                        .border_color(border_color)
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_color)
                                        .child(
                                            Input::new(&view.title_input)
                                                .appearance(false)
                                                .bordered(false)
                                                .text_color(text_color),
                                        ),
                                )
                                .when(note_count > 1, |d| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(11.0))
                                            .text_color(muted_color)
                                            .child(format!("{}/{}", current_idx + 1, note_count)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .flex_shrink_0()
                                .ml(px(4.0))
                                .child(
                                    div()
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .flex()
                                        .justify_center()
                                        .items_center()
                                        .rounded(px(5.0))
                                        .cursor_pointer()
                                        .text_color(muted_color)
                                        .hover(|s| s.bg(rgba(0x00000018)).text_color(text_color))
                                        .id("sticky-palette")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_palette = !this.show_palette;
                                            cx.notify();
                                        }))
                                        .child(Icon::new(IconName::Palette).size(px(13.0))),
                                )
                                .child(
                                    div()
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .flex()
                                        .justify_center()
                                        .items_center()
                                        .rounded(px(5.0))
                                        .cursor_pointer()
                                        .text_color(muted_color)
                                        .hover(|s| s.bg(rgba(0xf26b6b24)).text_color(rgb(0xf26b6b)))
                                        .id("sticky-del")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.data.delete_current();
                                            this.sync_inputs_from_current(window, cx);
                                            this.save_now(cx);
                                            cx.notify();
                                        }))
                                        .child(Icon::new(IconName::Delete).size(px(13.0))),
                                ),
                        ),
                )
                // ── 8 色档案和纸调色板 ─────────────────────────────────
                .when(show_palette, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .px(px(10.0))
                            .py(px(6.0))
                            .bg(header_color)
                            .border_b_1()
                            .border_color(border_color)
                            .flex_shrink_0()
                            .children(STICKY_THEMES.iter().enumerate().map(|(i, t)| {
                                let is_active = i == current_color_index;
                                div()
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(rgb(t.bg_hex))
                                    .border_2()
                                    .border_color(if is_active {
                                        rgb(0x56ccf2)
                                    } else {
                                        rgb(t.border_hex)
                                    })
                                    .id(ElementId::Name(format!("sticky-color-{i}").into()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.data.current_mut().color_index = i;
                                        this.show_palette = false;
                                        this.save_now(cx);
                                        cx.notify();
                                    }))
                            })),
                    )
                })
                // ── 图片预览区 ────────────────────────────────────────
                .when(!images.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.0))
                            .p(px(6.0))
                            .border_b_1()
                            .border_color(border_color)
                            .flex_shrink_0()
                            .children(images.iter().enumerate().map(|(img_idx, path)| {
                                div()
                                    .relative()
                                    .w(px(60.0))
                                    .h(px(60.0))
                                    .rounded(px(5.0))
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(border_color)
                                    .child(
                                        img(std::path::PathBuf::from(path))
                                            .w_full()
                                            .h_full()
                                            .object_fit(ObjectFit::Cover),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(2.0))
                                            .right(px(2.0))
                                            .w(px(15.0))
                                            .h(px(15.0))
                                            .rounded_full()
                                            .bg(rgba(0x00000088))
                                            .text_color(rgb(0xffffff))
                                            .flex()
                                            .justify_center()
                                            .items_center()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(0xf26b6bc0)))
                                            .id(ElementId::Name(
                                                format!("sticky-del-img-{img_idx}").into(),
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let imgs = &mut this.data.current_mut().images;
                                                if img_idx < imgs.len() {
                                                    imgs.remove(img_idx);
                                                }
                                                this.save_now(cx);
                                                cx.notify();
                                            }))
                                            .child(Icon::new(IconName::Close).size(px(8.0))),
                                    )
                            })),
                    )
                })
                // ── 文本编辑区 ────────────────────────────────────────
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(text_color)
                        .child(
                            Textarea::new(&view.input)
                                .appearance(false)
                                .bordered(false)
                                .size_full()
                                .text_color(text_color),
                        ),
                ),
        )
}

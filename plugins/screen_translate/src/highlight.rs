use crate::overlay_win32::apply_highlight_passthrough_style;
use gpui::*;

/// 覆盖在屏幕上目标词物理边界框上的实色荧光高亮层（无焦点、鼠标穿透、自动高对比原词重绘）
pub struct HighlightOverlay {
    styled: bool,
    target_phys: (i32, i32, i32, i32),
    logical_size: (f32, f32),
    word: String,
    bg_color: Rgba,
    font_size_px: f32,
}

impl HighlightOverlay {
    pub fn new(
        target_phys: (i32, i32, i32, i32),
        logical_size: (f32, f32),
        word: String,
        bg_color: Rgba,
        font_size_px: f32,
    ) -> Self {
        Self {
            styled: false,
            target_phys,
            logical_size,
            word,
            bg_color,
            font_size_px,
        }
    }
}

impl Render for HighlightOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.styled {
            self.styled = true;
            apply_highlight_passthrough_style(window, self.target_phys);
            // 同步 GPUI 逻辑视口尺寸，防止 Win32 最小窗口高度导致文字下沉或裁切
            window.resize(size(px(self.logical_size.0), px(self.logical_size.1)));
        }

        let t = widget_core::theme::active_theme(cx).widget;
        let fg_color = widget_core::theme::contrast_text_on(self.bg_color);
        div()
            .id("target-word-highlight")
            .w(px(self.logical_size.0))
            .h(px(self.logical_size.1))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(2.0))
            .bg(self.bg_color)
            .font_family(t.font_family())
            .overflow_hidden()
            .child(
                div()
                    .text_size(px(self.font_size_px))
                    .line_height(px(self.font_size_px * 1.1))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg_color)
                    .whitespace_nowrap()
                    .child(self.word.clone()),
            )
    }
}

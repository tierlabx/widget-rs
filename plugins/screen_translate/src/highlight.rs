use crate::overlay_win32::apply_highlight_passthrough_style;
use gpui::*;

/// 覆盖在屏幕上目标词物理边界框上的高亮框（无焦点、鼠标穿透、随查词浮层同生共灭）
pub struct HighlightOverlay {
    styled: bool,
    target_phys: (i32, i32, i32, i32),
}

impl HighlightOverlay {
    pub fn new(target_phys: (i32, i32, i32, i32)) -> Self {
        Self {
            styled: false,
            target_phys,
        }
    }
}

impl Render for HighlightOverlay {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.styled {
            self.styled = true;
            apply_highlight_passthrough_style(window, self.target_phys);
        }

        div()
            .id("target-word-highlight")
            .size_full()
            .rounded(px(5.0))
            .bg(rgba(0x388bfd33))
            .border_2()
            .border_color(rgba(0x58a6ffee))
    }
}

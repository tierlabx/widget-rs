use gpui::*;
use gpui_component::{Icon, IconName};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Default, // primary
    Secondary,
    Destructive,
    Outline,
    Ghost,
}

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct Button {
    variant: ButtonVariant,
    label: SharedString,
    icon: Option<IconName>,
    id: ElementId,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Default,
            icon: None,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// 设置点击回调，回调参数为 (&ClickEvent, &mut Window, &mut App)
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl IntoElement for Button {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        let t = widget_core::theme::current_panel_palette();
        let (bg_color, text_color, border_color, hover_bg) = match self.variant {
            ButtonVariant::Default => (
                t.accent,
                t.text_on_accent,
                rgba(0x00000000),
                widget_core::theme::with_alpha(t.accent, 0.85),
            ),
            ButtonVariant::Secondary => (
                t.bg_elevated,
                t.text_primary,
                t.border,
                t.bg_hover,
            ),
            ButtonVariant::Destructive => (
                t.danger,
                rgb(0xffffff),
                rgba(0x00000000),
                widget_core::theme::with_alpha(t.danger, 0.85),
            ),
            ButtonVariant::Outline => (rgba(0x00000000), t.text_primary, t.border, t.bg_hover),
            ButtonVariant::Ghost => (
                rgba(0x00000000),
                t.text_primary,
                rgba(0x00000000),
                t.bg_hover,
            ),
        };

        let mut container = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .px(px(16.0))
            .py(px(8.0))
            .rounded(px(t.shape.radius_control))
            .bg(bg_color)
            .text_color(text_color)
            .cursor_pointer()
            .hover(|s| s.bg(hover_bg));

        if self.variant == ButtonVariant::Outline {
            container = container.border_1().border_color(border_color);
        }

        if let Some(handler) = self.on_click {
            container = container.on_click(move |evt, window, cx| {
                handler(evt, window, cx);
            });
        }

        let mut content = div().flex().items_center().gap(px(6.0));

        if let Some(icon) = self.icon {
            content = content.child(Icon::new(icon));
        }

        content = content.child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(self.label),
        );

        container.child(content).into_any_element()
    }
}

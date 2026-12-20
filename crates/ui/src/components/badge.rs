use gpui::*;
use std::time::Duration;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
}

pub struct Badge {
    variant: BadgeVariant,
    label: SharedString,
    show_dot: bool,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Default,
            show_dot: false,
        }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn show_dot(mut self, show: bool) -> Self {
        self.show_dot = show;
        self
    }
}

impl IntoElement for Badge {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        let t = widget_core::theme::current_panel_palette();
        let (bg_color, text_color, border_color, dot_color) = match self.variant {
            BadgeVariant::Default => (t.accent_soft, t.accent, rgba(0x00000000), t.accent),
            BadgeVariant::Secondary => (
                widget_core::theme::with_alpha(t.text_secondary, 0.12),
                t.text_secondary,
                rgba(0x00000000),
                t.text_secondary,
            ),
            BadgeVariant::Destructive => (
                widget_core::theme::with_alpha(t.danger, 0.14),
                t.danger,
                rgba(0x00000000),
                t.danger,
            ),
            BadgeVariant::Outline => (rgba(0x00000000), t.text_primary, t.border, t.text_primary),
        };

        // 胶囊徽章保持标准全圆角（符合连续圆角规范：胶囊不套 squircle 避免捏扁感）
        let mut container = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(9.0))
            .py(px(3.0))
            .rounded_full()
            .bg(bg_color);

        if self.variant == BadgeVariant::Outline {
            container = container.border_1().border_color(border_color);
        }

        if self.show_dot {
            let dot = div().w(px(6.0)).h(px(6.0)).rounded_full().bg(dot_color);
            if self.variant == BadgeVariant::Default && t.animations_enabled {
                let anim_id = ElementId::Name(format!("badge-dot-{}", self.label).into());
                container = container.child(dot.with_animation(
                    anim_id,
                    Animation::new(Duration::from_millis(2400)).repeat(),
                    |el, delta| {
                        let pulse = 0.48 + 0.52 * (delta * std::f32::consts::TAU).sin().abs();
                        el.opacity(pulse)
                    },
                ));
            } else {
                container = container.child(dot);
            }
        }

        container
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(text_color)
                    .child(self.label),
            )
            .into_any_element()
    }
}

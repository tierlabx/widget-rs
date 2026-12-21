use gpui::*;
use widget_core::theme::{
    rgb_u32, update_and_apply_theme, AccentChoice, ThemeConfig, ThemeMode, ThemePalette,
    ACCENT_PRESETS,
};

pub fn row_label(
    title: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    t: ThemePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(t.text_secondary)
                .child(desc.into()),
        )
}

pub fn mode_pill(
    id: &'static str,
    label: &'static str,
    target: ThemeMode,
    current: ThemeMode,
    t: ThemePalette,
) -> impl IntoElement {
    step_pill(
        SharedString::from(id),
        label.to_string(),
        target == current,
        t,
        move |cx| {
            update_and_apply_theme(cx, |c| c.mode = target);
        },
    )
}

pub fn step_pill(
    id: SharedString,
    label: String,
    active: bool,
    t: ThemePalette,
    on_select: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = t.bg_hover;
    div()
        .id(id)
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(t.shape.radius_control))
        .text_xs()
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .bg(if active { t.accent } else { t.bg_elevated })
        .text_color(if active {
            t.text_on_accent
        } else {
            t.text_secondary
        })
        .border_1()
        .border_color(if active { t.accent } else { t.border })
        .cursor_pointer()
        .hover(move |s| if active { s } else { s.bg(hover_bg) })
        .on_click(move |_, _, cx| on_select(cx))
        .child(label)
}

pub fn render_accent_picker(cfg: &ThemeConfig, t: ThemePalette) -> impl IntoElement {
    let is_follow_skin = cfg.accent_override.is_none();
    let is_system = matches!(cfg.accent_override, Some(AccentChoice::System));

    let mut row = div().flex().items_center().gap(px(8.0));
    row = row.child(step_pill(
        SharedString::from("accent-follow-skin"),
        "跟随皮肤".to_string(),
        is_follow_skin,
        t,
        |cx| {
            update_and_apply_theme(cx, |c| c.accent_override = None);
        },
    ));

    for preset in &ACCENT_PRESETS {
        let selected = matches!(
            &cfg.accent_override,
            Some(AccentChoice::Preset(id)) if id == preset.id
        );
        let swatch_color = rgb_u32(preset.hex);
        let preset_id = preset.id.to_string();
        row = row.child(
            div()
                .id(SharedString::from(format!("accent-preset-{}", preset.id)))
                .w(px(22.0))
                .h(px(22.0))
                .rounded_full()
                .bg(swatch_color)
                .border_2()
                .border_color(if selected {
                    t.text_primary
                } else {
                    rgba(0x00000000)
                })
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let pid = preset_id.clone();
                    update_and_apply_theme(cx, |c| {
                        c.accent_override = Some(AccentChoice::Preset(pid));
                    });
                }),
        );
    }

    row.child(step_pill(
        SharedString::from("accent-system"),
        "系统色".to_string(),
        is_system,
        t,
        |cx| {
            update_and_apply_theme(cx, |c| c.accent_override = Some(AccentChoice::System));
        },
    ))
}

pub fn action_button(id: &'static str, label: &'static str, t: ThemePalette) -> Stateful<Div> {
    let hover_bg = t.bg_hover;
    div()
        .id(id)
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(t.shape.radius_control))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.text_primary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(label)
}

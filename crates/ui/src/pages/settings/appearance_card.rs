use gpui::prelude::FluentBuilder;
use gpui::*;
use widget_core::theme::{
    pick_variant, rgb_u32, with_alpha, SkinDecoration, SkinSpec, SurfaceMode, ThemeConfig,
    ThemePalette,
};

const BAR_HEIGHTS: [f32; 12] = [
    10.0, 18.0, 26.0, 15.0, 30.0, 22.0, 13.0, 20.0, 28.0, 16.0, 24.0, 12.0,
];

/// 渲染 4 列皮肤画廊网格
pub fn render_skin_gallery(
    skins: &[SkinSpec],
    cfg: &ThemeConfig,
    panel: ThemePalette,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let sys_dark = widget_core::theme::read_windows_apps_use_dark_theme();
    let mut rows = Vec::new();
    for chunk in skins.chunks(4) {
        let mut row = div().flex().w_full().gap(px(14.0));
        for spec in chunk {
            let is_selected = spec.id == cfg.skin_id;
            row = row.child(render_skin_card(spec, cfg, is_selected, sys_dark, panel, cx));
        }
        // 不足 4 列时补齐占位，保持卡片等宽对齐
        for _ in chunk.len()..4 {
            row = row.child(div().flex_1());
        }
        rows.push(row);
    }

    div().flex().flex_col().w_full().gap(px(16.0)).children(rows)
}

fn render_skin_card(
    spec: &SkinSpec,
    cfg: &ThemeConfig,
    is_selected: bool,
    sys_dark: bool,
    panel: ThemePalette,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let variant = pick_variant(spec, cfg.mode, sys_dark);
    let accent = rgb_u32(variant.accent);
    let text_primary = rgb_u32(variant.text_primary);
    let text_muted = rgb_u32(variant.text_muted);
    let skin_id_click = spec.id.clone();
    let skin_id_hover = spec.id.clone();
    let card_id = SharedString::from(format!("skin-card-{}", spec.id));

    let preview_bg = match spec.default_surface {
        SurfaceMode::PureTransparent if variant.is_dark => rgb_u32(0x14333a),
        SurfaceMode::PureTransparent => rgb_u32(0xdbeafe),
        _ => rgb_u32(variant.bg_base),
    };

    let border_col = if is_selected {
        accent
    } else {
        panel.border
    };

    let on_click = cx.listener(move |this, _: &ClickEvent, _, cx| {
        let target_id = skin_id_click.clone();
        this.theme_export_notice = None;
        widget_core::theme::update_and_apply_theme(cx, |theme_cfg| {
            if target_id == "abyss_glass" && theme_cfg.widget_opacity > 0.72 {
                theme_cfg.widget_opacity = 0.66;
            }
            theme_cfg.skin_id = target_id;
            // 切换皮肤时默认跟随皮肤自带强调色
            theme_cfg.accent_override = None;
        });
        cx.notify();
    });

    let on_hover = cx.listener(move |this, hovered: &bool, _, cx| {
        if *hovered {
            if this.hovered_skin_id.as_deref() != Some(skin_id_hover.as_str()) {
                this.hovered_skin_id = Some(skin_id_hover.clone());
                cx.notify();
            }
        } else if this.hovered_skin_id.as_deref() == Some(skin_id_hover.as_str()) {
            this.hovered_skin_id = None;
            cx.notify();
        }
    });

    let decoration_layer = render_decoration(spec.decoration, rgb_u32(variant.decoration_tint));

    let preview_box = div()
        .relative()
        .w_full()
        .h(px(96.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .bg(preview_bg)
        .when(is_selected, |d| d.border_2().border_color(border_col))
        .when(!is_selected, |d| d.border_1().border_color(border_col))
        .p(px(10.0))
        .flex()
        .flex_col()
        .justify_between()
        .children(decoration_layer)
        .child(
            // 顶部状态胶囊
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .child(div().w(px(22.0)).h(px(5.0)).rounded_full().bg(accent))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .w(px(12.0))
                                .h(px(4.0))
                                .rounded_full()
                                .bg(with_alpha(text_muted, 0.45)),
                        )
                        .child(
                            div()
                                .w(px(8.0))
                                .h(px(4.0))
                                .rounded_full()
                                .bg(with_alpha(text_muted, 0.30)),
                        ),
                ),
        )
        .child(
            // 中部紧凑标题
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .w_full()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_primary)
                        .child(if spec.default_surface == SurfaceMode::PureTransparent {
                            "19:45"
                        } else {
                            "Widget"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(with_alpha(text_primary, 0.72))
                        .child(if spec.default_surface == SurfaceMode::PureTransparent {
                            "浮空"
                        } else {
                            "86%"
                        }),
                ),
        )
        .child(
            // 底部 12 根多色微缩数据条
            div()
                .flex()
                .items_end()
                .justify_between()
                .w_full()
                .h(px(30.0))
                .gap(px(3.0))
                .children(BAR_HEIGHTS.iter().enumerate().map(|(idx, &h)| {
                    let bar_color = rgb_u32(variant.chart[idx % 5]);
                    div()
                        .flex_1()
                        .h(px(h))
                        .rounded(px(2.0))
                        .bg(bar_color)
                })),
        );

    let badge_bg = with_alpha(panel.text_secondary, 0.14);

    div()
        .id(card_id)
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .cursor_pointer()
        .on_click(on_click)
        .on_hover(on_hover)
        .child(preview_box)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .w_full()
                .child(
                    div()
                        .text_xs()
                        .font_weight(if is_selected {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_selected {
                            panel.accent
                        } else {
                            panel.text_primary
                        })
                        .child(spec.name.clone()),
                )
                .child(
                    div()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(badge_bg)
                        .text_xs()
                        .text_color(panel.text_secondary)
                        .child(spec.badge.label()),
                ),
        )
}

fn render_decoration(decoration: SkinDecoration, tint: Rgba) -> Option<AnyElement> {
    match decoration {
        SkinDecoration::None => None,
        SkinDecoration::Scanline => {
            let line_col = with_alpha(tint, 0.14);
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .py(px(8.0))
                    .children((0..5).map(move |_| div().w_full().h(px(1.0)).bg(line_col)))
                    .into_any_element(),
            )
        }
        SkinDecoration::BlueprintGrid => {
            let grid_col = with_alpha(tint, 0.16);
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .py(px(16.0))
                    .children((0..3).map(move |_| div().w_full().h(px(1.0)).bg(grid_col)))
                    .into_any_element(),
            )
        }
        SkinDecoration::CornerFrame => {
            let corner_col = with_alpha(tint, 0.55);
            Some(
                div()
                    .absolute()
                    .inset(px(4.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(corner_col)
                    .into_any_element(),
            )
        }
        SkinDecoration::AmbientGlow => {
            let glow_col = with_alpha(tint, 0.18);
            Some(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(26.0))
                    .bg(glow_col)
                    .into_any_element(),
            )
        }
        SkinDecoration::Snowfall => {
            let snow_col = with_alpha(tint, 0.72);
            let lights = [0xdc2626u32, 0xf59e0b, 0x10b981, 0x38bdf8];
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .absolute()
                            .top(px(3.0))
                            .left(px(6.0))
                            .right(px(6.0))
                            .flex()
                            .justify_between()
                            .children((0..6).map(|i| {
                                div()
                                    .w(px(3.5))
                                    .h(px(3.5))
                                    .rounded_full()
                                    .bg(rgb_u32(lights[i % lights.len()]))
                            })),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(22.0))
                            .left(px(18.0))
                            .w(px(3.0))
                            .h(px(3.0))
                            .rounded_full()
                            .bg(snow_col),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(38.0))
                            .right(px(22.0))
                            .w(px(4.0))
                            .h(px(4.0))
                            .rounded_full()
                            .bg(snow_col),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(54.0))
                            .left(px(42.0))
                            .w(px(2.5))
                            .h(px(2.5))
                            .rounded_full()
                            .bg(snow_col),
                    )
                    .into_any_element(),
            )
        }
        SkinDecoration::SakuraPetals => {
            let petal_col = with_alpha(tint, 0.45);
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(22.0))
                            .bg(with_alpha(tint, 0.14)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(24.0))
                            .left(px(22.0))
                            .w(px(6.0))
                            .h(px(3.5))
                            .rounded_full()
                            .bg(petal_col),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(44.0))
                            .right(px(24.0))
                            .w(px(5.0))
                            .h(px(3.0))
                            .rounded_full()
                            .bg(petal_col),
                    )
                    .into_any_element(),
            )
        }
        SkinDecoration::NeonPulse => Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(2.0))
                        .bg(tint),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(24.0))
                        .bg(with_alpha(tint, 0.16)),
                )
                .into_any_element(),
        ),
    }
}

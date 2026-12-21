use gpui::*;
use widget_core::theme::{rgb_u32, with_alpha, SkinDecoration};

pub(super) fn render_decoration(
    decoration: SkinDecoration,
    tint: Rgba,
    is_dark: bool,
    card_radius: f32,
) -> Option<AnyElement> {
    match decoration {
        SkinDecoration::None => None,
        SkinDecoration::Scanline => {
            let line_col = with_alpha(tint, 0.15);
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
                            .h(px(28.0))
                            .bg(with_alpha(tint, 0.12)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .py(px(6.0))
                            .children((0..7).map(move |_| div().w_full().h(px(1.0)).bg(line_col))),
                    )
                    .into_any_element(),
            )
        }
        SkinDecoration::BlueprintGrid => {
            let grid_col = with_alpha(tint, 0.16);
            let brk = with_alpha(tint, 0.72);
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .py(px(14.0))
                            .children((0..4).map(move |_| div().w_full().h(px(1.0)).bg(grid_col))),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .px(px(18.0))
                            .children((0..6).map(move |_| div().h_full().w(px(1.0)).bg(grid_col))),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .left(px(4.0))
                            .w(px(8.0))
                            .h(px(8.0))
                            .border_t_1()
                            .border_l_1()
                            .border_color(brk),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .right(px(4.0))
                            .w(px(8.0))
                            .h(px(8.0))
                            .border_t_1()
                            .border_r_1()
                            .border_color(brk),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(4.0))
                            .left(px(4.0))
                            .w(px(8.0))
                            .h(px(8.0))
                            .border_b_1()
                            .border_l_1()
                            .border_color(brk),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(4.0))
                            .right(px(4.0))
                            .w(px(8.0))
                            .h(px(8.0))
                            .border_b_1()
                            .border_r_1()
                            .border_color(brk),
                    )
                    .into_any_element(),
            )
        }
        SkinDecoration::CornerFrame => Some(
            div()
                .absolute()
                .inset(px(4.0))
                .rounded(px((card_radius - 2.0).max(0.0)))
                .border_1()
                .border_color(with_alpha(tint, 0.55))
                .into_any_element(),
        ),
        SkinDecoration::AmbientGlow => Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(28.0))
                .bg(with_alpha(tint, 0.18))
                .into_any_element(),
        ),
        SkinDecoration::StarryTwilight => Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(30.0))
                        .bg(with_alpha(rgb_u32(0xe87b56), 0.22)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(14.0))
                        .left(px(22.0))
                        .w(px(2.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(rgb_u32(0xfef3c7)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(24.0))
                        .right(px(26.0))
                        .w(px(2.5))
                        .h(px(2.5))
                        .rounded_full()
                        .bg(rgb_u32(0xfef3c7)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(10.0))
                        .right(px(52.0))
                        .w(px(2.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(rgb_u32(0xfef3c7)),
                )
                .into_any_element(),
        ),
        SkinDecoration::Snowfall => {
            let lights = [0xdc2626u32, 0xf59e0b, 0x16a34a, 0x38bdf8];
            let snow_bg = if is_dark {
                with_alpha(rgb_u32(0xe2e8f0), 0.16)
            } else {
                with_alpha(rgb_u32(0xffffff), 0.85)
            };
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
                            .h(px(2.0))
                            .bg(with_alpha(rgb_u32(0x1f6f43), 0.72)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .left(px(8.0))
                            .right(px(8.0))
                            .flex()
                            .justify_between()
                            .children((0..6).map(|i| {
                                div()
                                    .w(px(4.0))
                                    .h(px(4.0))
                                    .rounded_full()
                                    .bg(rgb_u32(lights[i % lights.len()]))
                            })),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(7.0))
                            .bg(snow_bg),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(3.0))
                            .right(px(8.0))
                            .w(px(8.0))
                            .h(px(9.0))
                            .rounded(px(1.5))
                            .bg(rgb_u32(0xc81e3a)),
                    )
                    .into_any_element(),
            )
        }
        SkinDecoration::SakuraPetals => {
            let petal_col = with_alpha(tint, 0.48);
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
                        .w(px(72.0))
                        .h(px(44.0))
                        .bg(with_alpha(rgb_u32(0xec4899), 0.18)),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .right_0()
                        .w(px(72.0))
                        .h(px(40.0))
                        .bg(with_alpha(rgb_u32(0x06b6d4), 0.16)),
                )
                .into_any_element(),
        ),
    }
}

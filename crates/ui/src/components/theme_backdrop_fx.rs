use gpui::*;
use std::time::Duration;
use widget_core::theme::{rgb_u32, with_alpha, ThemePalette};

/// 圣诞主题：顶部松枝花环 + 悬挂彩灯 + 飘落雪花 + 底部雪坡与礼盒
pub fn render_snowfall_backdrop(panel: ThemePalette) -> AnyElement {
    let animated = panel.animations_enabled;
    let lights = [0xdc2626u32, 0xf59e0b, 0x16a34a, 0x38bdf8];
    let pine_col = rgb_u32(0x1f6f43);
    let ribbon_col = rgb_u32(0xc81e3a);
    let snow_tint = if panel.is_dark {
        with_alpha(rgb_u32(0xe2e8f0), 0.62)
    } else {
        with_alpha(rgb_u32(0x94a3b8), 0.42)
    };

    let garland = div()
        .absolute()
        .top(px(30.0))
        .left(px(196.0))
        .right(px(96.0))
        .h(px(28.0))
        .child(
            div()
                .absolute()
                .top(px(4.0))
                .left_0()
                .right_0()
                .h(px(4.0))
                .rounded_full()
                .bg(with_alpha(pine_col, 0.78)),
        )
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left_0()
                .right_0()
                .flex()
                .items_start()
                .justify_between()
                .px(px(10.0))
                .children((0..14).map(|idx| {
                    let color = rgb_u32(lights[idx % lights.len()]);
                    let drop_h = if idx % 3 == 0 { 12.0 } else { 6.0 };
                    let bulb_sz = if idx % 3 == 0 { 8.0 } else { 5.5 };
                    let ornament = div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .w(px(1.5))
                                .h(px(drop_h))
                                .bg(with_alpha(pine_col, 0.55)),
                        )
                        .child(div().w(px(bulb_sz)).h(px(bulb_sz)).rounded_full().bg(color));
                    if animated {
                        let phase = (idx as f32) * 0.48;
                        ornament
                            .with_animation(
                                ElementId::Name(format!("xmas-light-{}", idx).into()),
                                Animation::new(Duration::from_millis(2400)).repeat(),
                                move |el, delta| {
                                    let p = 0.50
                                        + 0.50
                                            * (delta * std::f32::consts::TAU + phase).sin().abs();
                                    el.opacity(p)
                                },
                            )
                            .into_any_element()
                    } else {
                        ornament.into_any_element()
                    }
                })),
        );

    let snowbank = div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(16.0))
        .bg(if panel.is_dark {
            with_alpha(rgb_u32(0xe2e8f0), 0.14)
        } else {
            with_alpha(rgb_u32(0xffffff), 0.82)
        })
        .border_t_1()
        .border_color(with_alpha(rgb_u32(0xcbd5e1), 0.35));

    let gifts = div()
        .absolute()
        .bottom(px(8.0))
        .right(px(22.0))
        .flex()
        .items_end()
        .gap(px(5.0))
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded(px(2.0))
                .bg(with_alpha(rgb_u32(0xf59e0b), 0.85))
                .border_1()
                .border_color(ribbon_col),
        )
        .child(
            div()
                .w(px(20.0))
                .h(px(24.0))
                .rounded(px(3.0))
                .bg(with_alpha(ribbon_col, 0.88))
                .flex()
                .justify_center()
                .child(div().w(px(4.0)).h_full().bg(rgb_u32(0xfde047))),
        )
        .child(
            div()
                .w(px(16.0))
                .h(px(18.0))
                .rounded(px(3.0))
                .bg(with_alpha(pine_col, 0.88))
                .flex()
                .justify_center()
                .child(div().w(px(3.0)).h_full().bg(ribbon_col)),
        );

    let flakes: [(f32, f32, f32, u64, f32); 12] = [
        (0.08, 0.14, 4.0, 7200, 0.00),
        (0.18, 0.38, 3.0, 9100, 0.22),
        (0.28, 0.20, 5.0, 6800, 0.48),
        (0.37, 0.62, 3.5, 8400, 0.15),
        (0.46, 0.30, 4.5, 7600, 0.67),
        (0.55, 0.52, 3.0, 9600, 0.35),
        (0.64, 0.16, 5.0, 6500, 0.81),
        (0.73, 0.44, 3.5, 8800, 0.12),
        (0.82, 0.26, 4.0, 7400, 0.54),
        (0.91, 0.66, 4.5, 6900, 0.29),
        (0.33, 0.80, 3.5, 8600, 0.88),
        (0.76, 0.78, 4.0, 7900, 0.61),
    ];

    let mut container = div()
        .absolute()
        .inset_0()
        .child(garland)
        .child(snowbank)
        .child(gifts);

    for (idx, (x_pct, static_y, size, dur_ms, phase)) in flakes.into_iter().enumerate() {
        let flake = div()
            .absolute()
            .left(relative(x_pct))
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .bg(snow_tint);

        if animated {
            container = container.child(flake.with_animation(
                ElementId::Name(format!("xmas-snow-{}", idx).into()),
                Animation::new(Duration::from_millis(dur_ms)).repeat(),
                move |el, delta| {
                    let y = (delta + phase) % 1.0;
                    let sway = (y * std::f32::consts::TAU * 2.0 + phase * 6.0).sin() * 14.0;
                    let fade = if y < 0.08 {
                        y / 0.08
                    } else if y > 0.88 {
                        (1.0 - y) / 0.12
                    } else {
                        1.0
                    };
                    el.top(relative(y))
                        .ml(px(sway))
                        .opacity((0.35 + fade * 0.55).clamp(0.0, 0.9))
                },
            ));
        } else {
            container = container.child(flake.top(relative(static_y)).opacity(0.45));
        }
    }

    container.into_any_element()
}

/// 暮色主题：深靛紫星空 + 底部暖橙霞光地平线 + 闪烁星辰
pub fn render_starry_twilight_backdrop(panel: ThemePalette) -> AnyElement {
    let animated = panel.animations_enabled;
    let stars: [(f32, f32, f32, u64, f32); 14] = [
        (0.06, 0.12, 2.5, 3200, 0.0),
        (0.15, 0.28, 2.0, 4100, 0.4),
        (0.24, 0.08, 3.0, 2900, 0.8),
        (0.35, 0.22, 2.0, 3800, 1.3),
        (0.44, 0.14, 2.5, 3500, 2.1),
        (0.56, 0.09, 3.0, 4400, 0.6),
        (0.66, 0.26, 2.0, 3100, 1.8),
        (0.75, 0.15, 2.5, 3900, 2.6),
        (0.84, 0.21, 3.0, 3300, 0.9),
        (0.92, 0.11, 2.0, 4200, 1.5),
        (0.12, 0.48, 2.0, 3600, 2.2),
        (0.49, 0.36, 2.0, 4500, 0.3),
        (0.79, 0.42, 2.5, 3400, 1.1),
        (0.90, 0.38, 2.0, 3700, 2.9),
    ];

    let mut container = div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(140.0))
                .bg(with_alpha(rgb_u32(0xe87b56), 0.13)),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(56.0))
                .bg(with_alpha(rgb_u32(0xf59e6c), 0.16)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(90.0))
                .bg(with_alpha(rgb_u32(0x6366f1), 0.10)),
        );

    for (idx, (x_pct, y_pct, sz, dur_ms, phase)) in stars.into_iter().enumerate() {
        let star = div()
            .absolute()
            .left(relative(x_pct))
            .top(relative(y_pct))
            .w(px(sz))
            .h(px(sz))
            .rounded_full()
            .bg(rgb_u32(0xfef3c7));
        if animated {
            container = container.child(star.with_animation(
                ElementId::Name(format!("twilight-star-{}", idx).into()),
                Animation::new(Duration::from_millis(dur_ms)).repeat(),
                move |el, delta| {
                    let twinkle = 0.22 + 0.72 * (delta * std::f32::consts::TAU + phase).sin().abs();
                    el.opacity(twinkle)
                },
            ));
        } else {
            container = container.child(star.opacity(0.55));
        }
    }

    container.into_any_element()
}

/// 樱花主题：顶部柔粉霞光 + 缓落花瓣
pub fn render_sakura_backdrop(panel: ThemePalette) -> AnyElement {
    let animated = panel.animations_enabled;
    let petal_color = with_alpha(panel.decoration_tint, 0.42);
    let petals: [(f32, f32, u64, f32); 10] = [
        (0.09, 0.16, 8200, 0.05),
        (0.19, 0.42, 9400, 0.31),
        (0.30, 0.22, 7600, 0.58),
        (0.42, 0.58, 8900, 0.18),
        (0.53, 0.28, 7900, 0.74),
        (0.64, 0.48, 9100, 0.42),
        (0.75, 0.18, 7400, 0.86),
        (0.84, 0.62, 8700, 0.25),
        (0.92, 0.36, 8100, 0.63),
        (0.48, 0.78, 9500, 0.50),
    ];

    let mut container = div().absolute().inset_0().child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(58.0))
            .bg(with_alpha(panel.decoration_tint, 0.11)),
    );

    for (idx, (x_pct, static_y, dur_ms, phase)) in petals.into_iter().enumerate() {
        let petal = div()
            .absolute()
            .left(relative(x_pct))
            .w(px(7.0))
            .h(px(4.5))
            .rounded_full()
            .bg(petal_color);

        if animated {
            container = container.child(petal.with_animation(
                ElementId::Name(format!("sakura-petal-{}", idx).into()),
                Animation::new(Duration::from_millis(dur_ms)).repeat(),
                move |el, delta| {
                    let y = (delta + phase) % 1.0;
                    let drift = (y * std::f32::consts::TAU + phase * 4.0).sin() * 22.0;
                    el.top(relative(y)).ml(px(drift)).opacity(0.62)
                },
            ));
        } else {
            container = container.child(petal.top(relative(static_y)).opacity(0.45));
        }
    }

    container.into_any_element()
}

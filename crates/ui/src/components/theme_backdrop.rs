use gpui::*;
use std::path::PathBuf;
use std::time::Duration;
use widget_core::theme::{active_theme, rgb_u32, with_alpha, SkinDecoration, ThemePalette};

/// 控制面板全局主题背景层：渲染用户自定义壁纸、皮肤装饰纹路与 GPU 氛围动画
pub fn render_theme_backdrop(cx: &App) -> AnyElement {
    let active = active_theme(cx);
    let panel = active.panel;
    let cfg = cx
        .try_global::<widget_core::AppConfig>()
        .map(|c| c.theme.clone())
        .unwrap_or_default();

    let mut layer = div()
        .absolute()
        .inset_0()
        .overflow_hidden();

    let trimmed_wallpaper = cfg.wallpaper_path.trim();
    if !trimmed_wallpaper.is_empty() {
        let wp_path = PathBuf::from(trimmed_wallpaper);
        if wp_path.is_file() {
            let wp_opacity = cfg.wallpaper_opacity.clamp(0.05, 0.90);
            layer = layer
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .opacity(wp_opacity)
                        .child(img(wp_path).size_full().object_fit(ObjectFit::Cover)),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(with_alpha(panel.bg_base, 0.32)),
                );
        }
    }

    if cfg.decorations_enabled {
        if let Some(deco) = render_skin_decoration(panel) {
            layer = layer.child(deco);
        }
    }

    layer.into_any_element()
}

fn render_skin_decoration(panel: ThemePalette) -> Option<AnyElement> {
    match panel.decoration {
        SkinDecoration::None => None,
        SkinDecoration::Snowfall => Some(render_snowfall_backdrop(panel)),
        SkinDecoration::SakuraPetals => Some(render_sakura_backdrop(panel)),
        SkinDecoration::NeonPulse => Some(render_neon_backdrop(panel)),
        SkinDecoration::Scanline => Some(render_scanline_backdrop(panel)),
        SkinDecoration::BlueprintGrid => Some(render_blueprint_backdrop(panel)),
        SkinDecoration::CornerFrame => Some(render_corner_frame_backdrop(panel)),
        SkinDecoration::AmbientGlow => Some(render_ambient_glow_backdrop(panel)),
    }
}

fn render_snowfall_backdrop(panel: ThemePalette) -> AnyElement {
    let animated = panel.animations_enabled;
    let lights = [0xdc2626u32, 0xf59e0b, 0x10b981, 0x38bdf8];

    // 顶部冬夜柔光 + 圣诞彩灯串
    let fairy_bar = div()
        .absolute()
        .top(px(34.0))
        .left(px(16.0))
        .right(px(16.0))
        .h(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .children((0..16).map(|idx| {
            let color = rgb_u32(lights[idx % lights.len()]);
            let dot = div()
                .w(px(5.0))
                .h(px(5.0))
                .rounded_full()
                .bg(with_alpha(color, 0.72));
            if animated {
                let phase = (idx as f32) * 0.45;
                dot.with_animation(
                    ElementId::Name(format!("xmas-light-{}", idx).into()),
                    Animation::new(Duration::from_millis(2400)).repeat(),
                    move |el, delta| {
                        let pulse = 0.45 + 0.55 * (delta * std::f32::consts::TAU + phase).sin().abs();
                        el.opacity(pulse)
                    },
                )
                .into_any_element()
            } else {
                dot.into_any_element()
            }
        }));

    // 14 片飘落雪花（位置/大小/速度交错）
    let flakes: [(f32, f32, f32, u64, f32); 14] = [
        (0.06, 0.10, 4.0, 7200, 0.00),
        (0.14, 0.35, 3.0, 9100, 0.22),
        (0.22, 0.18, 5.0, 6800, 0.48),
        (0.31, 0.62, 3.5, 8400, 0.15),
        (0.39, 0.28, 4.5, 7600, 0.67),
        (0.47, 0.50, 3.0, 9600, 0.35),
        (0.55, 0.14, 5.5, 6500, 0.81),
        (0.63, 0.44, 3.5, 8800, 0.12),
        (0.71, 0.24, 4.0, 7400, 0.54),
        (0.79, 0.68, 5.0, 6900, 0.29),
        (0.86, 0.32, 3.0, 9200, 0.73),
        (0.93, 0.56, 4.5, 7800, 0.41),
        (0.27, 0.78, 3.5, 8600, 0.88),
        (0.68, 0.82, 4.0, 7900, 0.61),
    ];

    let snow_color = with_alpha(panel.decoration_tint, 0.55);
    let mut container = div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(64.0))
                .bg(with_alpha(rgb_u32(0xc81e3a), 0.10)),
        )
        .child(fairy_bar);

    for (idx, (x_pct, static_y, size, dur_ms, phase)) in flakes.into_iter().enumerate() {
        let flake = div()
            .absolute()
            .left(relative(x_pct))
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .bg(snow_color);

        if animated {
            container = container.child(flake.with_animation(
                ElementId::Name(format!("xmas-snow-{}", idx).into()),
                Animation::new(Duration::from_millis(dur_ms)).repeat(),
                move |el, delta| {
                    let y = (delta + phase) % 1.0;
                    let sway = (y * std::f32::consts::TAU * 2.0 + phase * 6.0).sin() * 14.0;
                    let edge_fade = if y < 0.08 {
                        y / 0.08
                    } else if y > 0.88 {
                        (1.0 - y) / 0.12
                    } else {
                        1.0
                    };
                    el.top(relative(y))
                        .ml(px(sway))
                        .opacity((0.35 + edge_fade * 0.55).clamp(0.0, 0.9))
                },
            ));
        } else {
            container = container.child(flake.top(relative(static_y)).opacity(0.45));
        }
    }

    container.into_any_element()
}

fn render_sakura_backdrop(panel: ThemePalette) -> AnyElement {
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
            .h(px(52.0))
            .bg(with_alpha(panel.decoration_tint, 0.10)),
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

fn render_neon_backdrop(panel: ThemePalette) -> AnyElement {
    let glow_col = with_alpha(panel.decoration_tint, 0.22);
    let top_bar = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(3.0))
        .bg(panel.accent);
    let top_glow = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(44.0))
        .bg(glow_col);

    let animated_glow = if panel.animations_enabled {
        top_glow
            .with_animation(
                ElementId::Name("neon-pulse-glow".into()),
                Animation::new(Duration::from_millis(3200)).repeat(),
                |el, delta| {
                    let pulse = 0.45 + 0.55 * (delta * std::f32::consts::TAU).sin().abs();
                    el.opacity(pulse)
                },
            )
            .into_any_element()
    } else {
        top_glow.into_any_element()
    };

    div()
        .absolute()
        .inset_0()
        .child(animated_glow)
        .child(top_bar)
        .into_any_element()
}

fn render_scanline_backdrop(panel: ThemePalette) -> AnyElement {
    let line_col = with_alpha(panel.decoration_tint, 0.06);
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .justify_between()
        .py(px(12.0))
        .children((0..28).map(move |_| div().w_full().h(px(1.0)).bg(line_col)))
        .into_any_element()
}

fn render_blueprint_backdrop(panel: ThemePalette) -> AnyElement {
    let line_col = with_alpha(panel.decoration_tint, 0.08);
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .justify_between()
        .py(px(24.0))
        .children((0..14).map(move |_| div().w_full().h(px(1.0)).bg(line_col)))
        .into_any_element()
}

fn render_corner_frame_backdrop(panel: ThemePalette) -> AnyElement {
    div()
        .absolute()
        .inset(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(with_alpha(panel.decoration_tint, 0.24))
        .into_any_element()
}

fn render_ambient_glow_backdrop(panel: ThemePalette) -> AnyElement {
    let glow = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(56.0))
        .bg(with_alpha(panel.decoration_tint, 0.11));

    if panel.animations_enabled {
        glow.with_animation(
            ElementId::Name("ambient-glow-pulse".into()),
            Animation::new(Duration::from_millis(4800)).repeat(),
            |el, delta| {
                let pulse = 0.65 + 0.35 * (delta * std::f32::consts::TAU).sin().abs();
                el.opacity(pulse)
            },
        )
        .into_any_element()
    } else {
        glow.into_any_element()
    }
}

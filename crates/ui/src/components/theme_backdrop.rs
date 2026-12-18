use gpui::*;
use std::path::PathBuf;
use std::time::Duration;
use widget_core::theme::{active_theme, rgb_u32, with_alpha, SkinDecoration, ThemePalette};

use super::theme_backdrop_fx::{
    render_sakura_backdrop, render_snowfall_backdrop, render_starry_twilight_backdrop,
};

/// 控制面板全局主题背景层：渲染用户自定义壁纸、皮肤装饰纹路与 GPU 氛围动画
pub fn render_theme_backdrop(cx: &App) -> AnyElement {
    let active = active_theme(cx);
    let panel = active.panel;
    let cfg = cx
        .try_global::<widget_core::AppConfig>()
        .map(|c| c.theme.clone())
        .unwrap_or_default();

    let mut layer = div().absolute().inset_0().overflow_hidden();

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
        SkinDecoration::StarryTwilight => Some(render_starry_twilight_backdrop(panel)),
        SkinDecoration::Scanline => Some(render_scanline_backdrop(panel)),
        SkinDecoration::BlueprintGrid => Some(render_blueprint_backdrop(panel)),
        SkinDecoration::CornerFrame => Some(render_corner_frame_backdrop(panel)),
        SkinDecoration::AmbientGlow => Some(render_ambient_glow_backdrop(panel)),
    }
}

fn render_neon_backdrop(panel: ThemePalette) -> AnyElement {
    let magenta_glow = div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(360.0))
        .h(px(220.0))
        .rounded_br(px(220.0))
        .bg(with_alpha(rgb_u32(0xec4899), 0.16));

    let cyan_glow = div()
        .absolute()
        .bottom_0()
        .right_0()
        .w(px(380.0))
        .h(px(220.0))
        .rounded_tl(px(220.0))
        .bg(with_alpha(rgb_u32(0x06b6d4), 0.14));

    let top_bar = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(2.5))
        .bg(panel.accent);

    let animated_magenta = if panel.animations_enabled {
        magenta_glow
            .with_animation(
                ElementId::Name("neon-pulse-glow".into()),
                Animation::new(Duration::from_millis(3400)).repeat(),
                |el, delta| {
                    let pulse = 0.55 + 0.45 * (delta * std::f32::consts::TAU).sin().abs();
                    el.opacity(pulse)
                },
            )
            .into_any_element()
    } else {
        magenta_glow.into_any_element()
    };

    div()
        .absolute()
        .inset_0()
        .child(animated_magenta)
        .child(cyan_glow)
        .child(top_bar)
        .into_any_element()
}

fn render_scanline_backdrop(panel: ThemePalette) -> AnyElement {
    let line_col = with_alpha(panel.decoration_tint, 0.08);
    let crt_glow = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(96.0))
        .bg(with_alpha(panel.decoration_tint, 0.09));
    let scanlines = div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .justify_between()
        .py(px(6.0))
        .children((0..44).map(move |_| div().w_full().h(px(1.0)).bg(line_col)));

    div()
        .absolute()
        .inset_0()
        .child(crt_glow)
        .child(scanlines)
        .into_any_element()
}

fn render_blueprint_backdrop(panel: ThemePalette) -> AnyElement {
    let line_col = with_alpha(panel.decoration_tint, 0.10);
    let bracket_col = with_alpha(panel.decoration_tint, 0.55);

    let h_lines = div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .justify_between()
        .py(px(24.0))
        .children((0..16).map(move |_| div().w_full().h(px(1.0)).bg(line_col)));

    let v_lines = div()
        .absolute()
        .inset_0()
        .flex()
        .flex_row()
        .justify_between()
        .px(px(24.0))
        .children((0..24).map(move |_| div().h_full().w(px(1.0)).bg(line_col)));

    div()
        .absolute()
        .inset_0()
        .child(h_lines)
        .child(v_lines)
        .child(
            div()
                .absolute()
                .top(px(40.0))
                .left(px(10.0))
                .w(px(16.0))
                .h(px(16.0))
                .border_t_2()
                .border_l_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .top(px(40.0))
                .right(px(10.0))
                .w(px(16.0))
                .h(px(16.0))
                .border_t_2()
                .border_r_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .bottom(px(10.0))
                .left(px(10.0))
                .w(px(16.0))
                .h(px(16.0))
                .border_b_2()
                .border_l_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .bottom(px(10.0))
                .right(px(10.0))
                .w(px(16.0))
                .h(px(16.0))
                .border_b_2()
                .border_r_2()
                .border_color(bracket_col),
        )
        .into_any_element()
}

fn render_corner_frame_backdrop(panel: ThemePalette) -> AnyElement {
    div()
        .absolute()
        .inset(px(6.0))
        .rounded(px(panel.shape.radius_card))
        .border_1()
        .border_color(with_alpha(panel.decoration_tint, 0.28))
        .into_any_element()
}

fn render_ambient_glow_backdrop(panel: ThemePalette) -> AnyElement {
    let glow = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(72.0))
        .bg(with_alpha(panel.decoration_tint, 0.13));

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

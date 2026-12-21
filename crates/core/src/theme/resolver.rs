use super::skins_dark::builtin_dark_skins;
use super::skins_light::builtin_light_and_transparent_skins;
use super::types::{
    AccentChoice, ActiveTheme, PluginThemeOverride, SkinDecoration, SkinShape, SkinSpec,
    SkinVariant, SurfaceMode, ThemeConfig, ThemeMode, ThemePalette, ACCENT_PRESETS,
};
use gpui::{Rgba, SharedString};

pub fn rgb_u32(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub fn with_alpha(mut c: Rgba, alpha: f32) -> Rgba {
    c.a = alpha.clamp(0.0, 1.0);
    c
}

pub fn parse_hex_color(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() != 6 {
        return None;
    }
    u32::from_str_radix(trimmed, 16).ok()
}

pub fn format_hex_color(c: Rgba) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

pub fn contrast_text_on(bg: Rgba) -> Rgba {
    let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
    if luminance > 0.56 {
        rgb_u32(0x0b0f14)
    } else {
        rgb_u32(0xffffff)
    }
}

/// 返回按画廊展示顺序排列的 16 套内置皮肤
pub fn builtin_skins() -> Vec<SkinSpec> {
    let mut dark_map = builtin_dark_skins();
    let mut light_map = builtin_light_and_transparent_skins();

    let order = [
        "abyss_glass",
        "christmas",
        "pure_transparent",
        "pure_transparent_ink",
        "github_dark",
        "paper_ink",
        "newspaper",
        "sakura",
        "phosphor",
        "neon",
        "blueprint",
        "shanshui",
        "celadon",
        "dunhuang",
        "twilight",
        "obsidian",
    ];

    let mut result = Vec::with_capacity(order.len());
    for id in order {
        if let Some(pos) = dark_map.iter().position(|s| s.id == id) {
            result.push(dark_map.remove(pos));
        } else if let Some(pos) = light_map.iter().position(|s| s.id == id) {
            result.push(light_map.remove(pos));
        }
    }
    result.extend(dark_map);
    result.extend(light_map);
    result
}

pub fn pick_variant(spec: &SkinSpec, mode: ThemeMode, system_is_dark: bool) -> SkinVariant {
    if let Some(light) = spec.light {
        let use_dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_is_dark,
        };
        if use_dark {
            spec.dark
        } else {
            light
        }
    } else {
        spec.dark
    }
}

fn resolve_accent(
    default_hex: u32,
    choice: Option<&AccentChoice>,
    system_accent: Option<Rgba>,
) -> Rgba {
    match choice {
        None => rgb_u32(default_hex),
        Some(AccentChoice::Preset(id)) => ACCENT_PRESETS
            .iter()
            .find(|p| p.id == id)
            .map(|p| rgb_u32(p.hex))
            .unwrap_or_else(|| rgb_u32(default_hex)),
        Some(AccentChoice::System) => system_accent.unwrap_or_else(|| rgb_u32(default_hex)),
        Some(AccentChoice::CustomHex(hex)) => parse_hex_color(hex)
            .map(rgb_u32)
            .unwrap_or_else(|| rgb_u32(default_hex)),
    }
}

fn build_palette(
    variant: SkinVariant,
    surface_mode: SurfaceMode,
    decoration: SkinDecoration,
    animations_enabled: bool,
    shape: SkinShape,
    accent: Rgba,
    opacity: f32,
    transparent_scrim: f32,
) -> ThemePalette {
    let text_on_accent = contrast_text_on(accent);
    let accent_soft = with_alpha(accent, if variant.is_dark { 0.16 } else { 0.14 });
    let chart = [
        rgb_u32(variant.chart[0]),
        rgb_u32(variant.chart[1]),
        rgb_u32(variant.chart[2]),
        rgb_u32(variant.chart[3]),
        rgb_u32(variant.chart[4]),
    ];

    match surface_mode {
        SurfaceMode::PureTransparent => {
            let scrim = transparent_scrim.clamp(0.0, 0.30);
            let scrim_base = if variant.is_dark {
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: scrim,
                }
            } else {
                Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: scrim,
                }
            };
            let hover_tint = if variant.is_dark {
                Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.12,
                }
            } else {
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.08,
                }
            };
            let subtle_line = if variant.is_dark {
                Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.16,
                }
            } else {
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.14,
                }
            };
            ThemePalette {
                is_dark: variant.is_dark,
                surface_mode,
                decoration: SkinDecoration::None,
                animations_enabled,
                shape,
                bg_base: scrim_base,
                bg_sidebar: scrim_base,
                bg_surface: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                bg_elevated: hover_tint,
                bg_hover: hover_tint,
                border: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                border_subtle: subtle_line,
                text_primary: rgb_u32(variant.text_primary),
                text_secondary: with_alpha(rgb_u32(variant.text_secondary), 0.86),
                text_muted: with_alpha(rgb_u32(variant.text_muted), 0.78),
                text_on_accent,
                accent,
                accent_soft,
                success: rgb_u32(variant.success),
                warning: rgb_u32(variant.warning),
                danger: rgb_u32(variant.danger),
                chart,
                decoration_tint: with_alpha(rgb_u32(variant.decoration_tint), 0.20),
                edit_bar_bg: accent,
                edit_border: accent,
            }
        }
        SurfaceMode::Blurred => {
            let op = opacity.clamp(0.25, 1.0);
            ThemePalette {
                is_dark: variant.is_dark,
                surface_mode,
                decoration,
                animations_enabled,
                shape,
                bg_base: with_alpha(rgb_u32(variant.bg_base), op),
                bg_sidebar: with_alpha(rgb_u32(variant.bg_sidebar), (op * 0.85).clamp(0.18, 0.95)),
                bg_surface: with_alpha(rgb_u32(variant.bg_surface), (op * 0.36).clamp(0.12, 0.48)),
                bg_elevated: with_alpha(
                    rgb_u32(variant.bg_elevated),
                    (op * 0.55).clamp(0.18, 0.72),
                ),
                bg_hover: with_alpha(rgb_u32(variant.bg_hover), (op * 0.68).clamp(0.22, 0.82)),
                border: with_alpha(rgb_u32(variant.border), 0.78),
                border_subtle: with_alpha(rgb_u32(variant.border_subtle), 0.65),
                text_primary: rgb_u32(variant.text_primary),
                text_secondary: rgb_u32(variant.text_secondary),
                text_muted: rgb_u32(variant.text_muted),
                text_on_accent,
                accent,
                accent_soft,
                success: rgb_u32(variant.success),
                warning: rgb_u32(variant.warning),
                danger: rgb_u32(variant.danger),
                chart,
                decoration_tint: with_alpha(rgb_u32(variant.decoration_tint), 0.16),
                edit_bar_bg: accent,
                edit_border: accent,
            }
        }
        SurfaceMode::Solid => {
            let op = opacity.clamp(0.25, 1.0);
            ThemePalette {
                is_dark: variant.is_dark,
                surface_mode,
                decoration,
                animations_enabled,
                shape,
                bg_base: with_alpha(rgb_u32(variant.bg_base), op),
                bg_sidebar: with_alpha(rgb_u32(variant.bg_sidebar), op),
                bg_surface: with_alpha(rgb_u32(variant.bg_surface), op),
                bg_elevated: with_alpha(rgb_u32(variant.bg_elevated), op),
                bg_hover: with_alpha(rgb_u32(variant.bg_hover), op),
                border: rgb_u32(variant.border),
                border_subtle: rgb_u32(variant.border_subtle),
                text_primary: rgb_u32(variant.text_primary),
                text_secondary: rgb_u32(variant.text_secondary),
                text_muted: rgb_u32(variant.text_muted),
                text_on_accent,
                accent,
                accent_soft,
                success: rgb_u32(variant.success),
                warning: rgb_u32(variant.warning),
                danger: rgb_u32(variant.danger),
                chart,
                decoration_tint: with_alpha(rgb_u32(variant.decoration_tint), 0.14),
                edit_bar_bg: accent,
                edit_border: accent,
            }
        }
    }
}

/// 纯函数：将配置 + 皮肤表 + 系统深浅色/强调色解析为双态 ActiveTheme
pub fn resolve_theme(
    cfg: &ThemeConfig,
    skins: &[SkinSpec],
    system_is_dark: bool,
    system_accent: Option<Rgba>,
) -> ActiveTheme {
    let fallback = builtin_skins().into_iter().next();
    let spec = skins
        .iter()
        .find(|s| s.id == cfg.skin_id)
        .or_else(|| skins.iter().find(|s| s.id == "abyss_glass"))
        .or(fallback.as_ref())
        .expect("builtin_skins must contain at least abyss_glass");

    let variant = pick_variant(spec, cfg.mode, system_is_dark);
    let accent = resolve_accent(variant.accent, cfg.accent_override.as_ref(), system_accent);
    let decoration = if cfg.decorations_enabled {
        spec.decoration
    } else {
        SkinDecoration::None
    };
    let anim = cfg.animations_enabled && cfg.decorations_enabled;

    // 控制面板保持高可读性，有氛围装饰的皮肤让侧栏/标题栏微微透出全局氛围光晕
    let mut panel = build_palette(
        variant,
        SurfaceMode::Solid,
        decoration,
        anim,
        spec.shape,
        accent,
        1.0,
        0.0,
    );
    if spec.id == "abyss_glass" {
        panel.bg_base = with_alpha(rgb_u32(0x050507), 0.95);
    } else if decoration != SkinDecoration::None {
        panel.bg_sidebar = with_alpha(panel.bg_sidebar, 0.84);
        panel.bg_surface = with_alpha(panel.bg_surface, 0.90);
    }

    // 桌面小组件完整承载 PureTransparent / Blurred / Solid 与透明度
    let widget_surface = match spec.default_surface {
        SurfaceMode::PureTransparent => SurfaceMode::PureTransparent,
        SurfaceMode::Blurred if cfg.blur_enabled => SurfaceMode::Blurred,
        SurfaceMode::Blurred => SurfaceMode::Solid,
        SurfaceMode::Solid => SurfaceMode::Solid,
    };
    let mut widget = build_palette(
        variant,
        widget_surface,
        decoration,
        anim,
        spec.shape,
        accent,
        cfg.widget_opacity,
        cfg.transparent_scrim,
    );
    if spec.id == "abyss_glass" && widget_surface != SurfaceMode::PureTransparent {
        let op = cfg.widget_opacity.clamp(0.25, 1.0);
        widget.bg_base = with_alpha(rgb_u32(0x070d18), op);
        widget.bg_surface = with_alpha(rgb_u32(0x040912), (op * 0.34).clamp(0.10, 0.35));
        widget.border = with_alpha(rgb_u32(0xa8dcff), 0.22);
        widget.border_subtle = with_alpha(rgb_u32(0xffffff), 0.20);
    }

    ActiveTheme {
        skin_id: SharedString::from(spec.id.clone()),
        skin_name: SharedString::from(spec.name.clone()),
        is_dark: variant.is_dark,
        panel,
        widget,
    }
}

/// 解析单个插件覆写后的最终材质（供宿主同步单个插件 HWND 的 DWM 状态）
pub fn resolve_plugin_surface_mode(
    cfg: &ThemeConfig,
    skins: &[SkinSpec],
    plugin_override: Option<&PluginThemeOverride>,
) -> SurfaceMode {
    if let Some(ov) = plugin_override {
        if let Some(mode) = ov.surface_mode {
            return match mode {
                SurfaceMode::Blurred if !cfg.blur_enabled => SurfaceMode::Solid,
                other => other,
            };
        }
        if let Some(skin_id) = &ov.skin_id {
            if let Some(spec) = skins.iter().find(|s| &s.id == skin_id) {
                return match spec.default_surface {
                    SurfaceMode::Blurred if !cfg.blur_enabled => SurfaceMode::Solid,
                    other => other,
                };
            }
        }
    }
    resolve_theme(cfg, skins, true, None).widget.surface_mode
}

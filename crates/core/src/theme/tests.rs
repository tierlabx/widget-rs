use super::resolver::{builtin_skins, format_hex_color, resolve_theme};
use super::types::{AccentChoice, SurfaceMode, ThemeConfig, ThemeMode};
use std::collections::HashSet;

#[test]
fn builtin_catalog_has_16_unique_skins() {
    let skins = builtin_skins();
    assert_eq!(skins.len(), 16);
    let ids: HashSet<&str> = skins.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids.len(), 16);
}

#[test]
fn pure_transparent_keeps_panel_solid_and_widget_transparent() {
    let skins = builtin_skins();
    let cfg = ThemeConfig {
        skin_id: "pure_transparent".to_string(),
        transparent_scrim: 0.0,
        ..Default::default()
    };
    let active = resolve_theme(&cfg, &skins, true, None);
    assert_eq!(active.panel.surface_mode, SurfaceMode::Solid);
    assert_eq!(active.panel.bg_base.a, 1.0);
    assert_eq!(active.widget.surface_mode, SurfaceMode::PureTransparent);
    assert_eq!(active.widget.bg_base.a, 0.0);
    assert_eq!(active.widget.bg_surface.a, 0.0);
    assert_eq!(active.widget.border.a, 0.0);
}

#[test]
fn dual_skin_respects_theme_mode() {
    let skins = builtin_skins();
    let light_cfg = ThemeConfig {
        skin_id: "paper_ink".to_string(),
        mode: ThemeMode::Light,
        ..Default::default()
    };
    let light = resolve_theme(&light_cfg, &skins, true, None);
    assert!(!light.is_dark);

    let sys_cfg = ThemeConfig {
        skin_id: "paper_ink".to_string(),
        mode: ThemeMode::System,
        ..Default::default()
    };
    let sys_dark = resolve_theme(&sys_cfg, &skins, true, None);
    let sys_light = resolve_theme(&sys_cfg, &skins, false, None);
    assert!(sys_dark.is_dark);
    assert!(!sys_light.is_dark);
}

#[test]
fn unknown_skin_falls_back_to_abyss_glass() {
    let skins = builtin_skins();
    let cfg = ThemeConfig {
        skin_id: "non_existent_skin".to_string(),
        ..Default::default()
    };
    let active = resolve_theme(&cfg, &skins, true, None);
    assert_eq!(active.skin_id.as_ref(), "abyss_glass");
}

#[test]
fn accent_override_updates_accent_and_contrast_text() {
    let skins = builtin_skins();
    let cfg = ThemeConfig {
        skin_id: "github_dark".to_string(),
        accent_override: Some(AccentChoice::CustomHex("#ffffff".to_string())),
        ..Default::default()
    };
    let active = resolve_theme(&cfg, &skins, true, None);
    assert_eq!(format_hex_color(active.panel.accent), "#ffffff");
    // 白底强调色上应自动采用深色文字
    assert!(active.panel.text_on_accent.r < 0.2);
}

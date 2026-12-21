pub mod custom_loader;
pub mod dwm;
pub mod resolver;
pub mod skins_dark;
pub mod skins_light;
#[cfg(test)]
mod tests;
pub mod types;

pub use custom_loader::{export_skin_template, get_themes_dir, load_custom_skins};
pub use dwm::{
    apply_window_surface_mode, read_windows_accent_color, read_windows_apps_use_dark_theme,
};
pub use resolver::{
    builtin_skins, contrast_text_on, format_hex_color, parse_hex_color, pick_variant,
    resolve_plugin_surface_mode, resolve_theme, rgb_u32, with_alpha,
};
pub use types::{
    AccentChoice, AccentPreset, ActiveTheme, PluginThemeOverride, SkinBadge, SkinDecoration,
    SkinSpec, SkinVariant, SurfaceMode, ThemeConfig, ThemeMode, ThemePalette, ACCENT_PRESETS,
};

use gpui::{App, BorrowAppContext};
use std::sync::RwLock;

static CUSTOM_SKINS_CACHE: RwLock<Option<Vec<SkinSpec>>> = RwLock::new(None);
static ACTIVE_THEME_CACHE: RwLock<Option<ActiveTheme>> = RwLock::new(None);

/// 重新扫描 `themes/*.json` 刷新自定义皮肤缓存
pub fn reload_custom_skins() -> Vec<SkinSpec> {
    let loaded = load_custom_skins();
    if let Ok(mut guard) = CUSTOM_SKINS_CACHE.write() {
        *guard = Some(loaded.clone());
    }
    loaded
}

/// 返回全部可用皮肤（14 套内置皮肤 + 本地自定义 JSON 皮肤）
pub fn all_skins() -> Vec<SkinSpec> {
    let mut skins = builtin_skins();
    let custom = {
        let cached = CUSTOM_SKINS_CACHE.read().ok().and_then(|g| g.clone());
        match cached {
            Some(list) => list,
            None => reload_custom_skins(),
        }
    };
    skins.extend(custom);
    skins
}

/// 根据 ID 查找皮肤规格
pub fn find_skin_by_id(id: &str) -> Option<SkinSpec> {
    all_skins().into_iter().find(|s| s.id == id)
}

fn default_active_theme() -> ActiveTheme {
    let skins = builtin_skins();
    resolve_theme(&ThemeConfig::default(), &skins, true, None)
}

/// 读取当前全局激活主题快照（零 panic 兜底）
pub fn active_theme(cx: &App) -> ActiveTheme {
    if let Some(theme) = cx.try_global::<ActiveTheme>() {
        return theme.clone();
    }
    if let Ok(guard) = ACTIVE_THEME_CACHE.read() {
        if let Some(theme) = guard.as_ref() {
            return theme.clone();
        }
    }
    default_active_theme()
}

/// 无 `cx` 场景下读取当前控制面板色板（供纯视图原语函数使用）
pub fn current_panel_palette() -> ThemePalette {
    if let Ok(guard) = ACTIVE_THEME_CACHE.read() {
        if let Some(theme) = guard.as_ref() {
            return theme.panel;
        }
    }
    default_active_theme().panel
}

/// 无 `cx` 场景下读取当前桌面小组件色板
pub fn current_widget_palette() -> ThemePalette {
    if let Ok(guard) = ACTIVE_THEME_CACHE.read() {
        if let Some(theme) = guard.as_ref() {
            return theme.widget;
        }
    }
    default_active_theme().widget
}

/// 应用主题配置到全局（启动初始化、外观设置页交互、系统主题变更回调调用；严禁在 render() 中调用）
pub fn apply_theme(cx: &mut App, cfg: &ThemeConfig) {
    let sys_dark = read_windows_apps_use_dark_theme();
    let sys_accent = read_windows_accent_color();
    let skins = all_skins();
    let active = resolve_theme(cfg, &skins, sys_dark, sys_accent);

    // 1. 仅在明暗模式实际变更时同步 gpui_component 模式，避免切同明暗皮肤时无谓重载与重置透明底板
    let gpui_mode = if active.panel.is_dark {
        gpui_component::ThemeMode::Dark
    } else {
        gpui_component::ThemeMode::Light
    };
    if gpui_component::Theme::global(cx).mode != gpui_mode {
        gpui_component::Theme::change(gpui_mode, None, cx);
    }

    // 2. 透明底板重刷守卫：确保切主题后透明小组件不会被刷出不透明背景块
    gpui_component::Theme::update(cx, |theme| {
        theme.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);
        theme.tokens.background = gpui::hsla(0.0, 0.0, 0.0, 0.0).into();
    });
    gpui_base::Theme::global_mut(cx).tokens.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);

    // 3. 更新全局语义主题快照与只读缓存
    if let Ok(mut guard) = ACTIVE_THEME_CACHE.write() {
        *guard = Some(active.clone());
    }
    cx.set_global(active.clone());

    // 4. 通知宿主同步全部桌面小组件窗口的 Win32 DWM 材质
    if let Some(cb) = cx.try_global::<crate::SyncWidgetSurfacesCallback>() {
        let cb = cb.0.clone();
        cb(cx, active.widget.surface_mode, cfg.blur_enabled);
    }

    // 5. 触发全部窗口重绘
    cx.refresh_windows();
}

/// 更新 AppConfig.theme、立即应用并后台落盘
pub fn update_and_apply_theme(cx: &mut App, updater: impl FnOnce(&mut ThemeConfig)) {
    let new_cfg = if let Some(app_cfg) = cx.try_global::<crate::AppConfig>() {
        let mut cloned = app_cfg.theme.clone();
        updater(&mut cloned);
        cloned
    } else {
        let mut cloned = ThemeConfig::default();
        updater(&mut cloned);
        cloned
    };

    if cx.try_global::<crate::AppConfig>().is_some() {
        cx.update_global::<crate::AppConfig, _>(|cfg, _| {
            cfg.theme = new_cfg.clone();
        });
    }

    apply_theme(cx, &new_cfg);
    crate::save_config_now(cx);
}

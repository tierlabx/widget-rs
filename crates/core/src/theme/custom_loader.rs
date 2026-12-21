use super::resolver::{builtin_skins, format_hex_color, parse_hex_color, rgb_u32};
use super::types::{SkinBadge, SkinDecoration, SkinSpec, SkinVariant, SurfaceMode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_SKIN_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomSkinColors {
    #[serde(default)]
    bg_base: Option<String>,
    #[serde(default)]
    bg_sidebar: Option<String>,
    #[serde(default)]
    bg_surface: Option<String>,
    #[serde(default)]
    bg_elevated: Option<String>,
    #[serde(default)]
    bg_hover: Option<String>,
    #[serde(default)]
    border: Option<String>,
    #[serde(default)]
    border_subtle: Option<String>,
    #[serde(default)]
    text_primary: Option<String>,
    #[serde(default)]
    text_secondary: Option<String>,
    #[serde(default)]
    text_muted: Option<String>,
    #[serde(default)]
    accent: Option<String>,
    #[serde(default)]
    success: Option<String>,
    #[serde(default)]
    warning: Option<String>,
    #[serde(default)]
    danger: Option<String>,
    #[serde(default)]
    chart: Option<Vec<String>>,
    #[serde(default)]
    decoration_tint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomSkinFile {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    id: String,
    name: String,
    #[serde(default)]
    tagline: String,
    #[serde(default = "default_base_skin")]
    base_skin: String,
    #[serde(default)]
    is_dark: Option<bool>,
    #[serde(default)]
    surface_mode: Option<SurfaceMode>,
    #[serde(default)]
    decoration: Option<SkinDecoration>,
    #[serde(default)]
    colors: Option<CustomSkinColors>,
}

fn default_schema_version() -> u32 {
    1
}

fn default_base_skin() -> String {
    "github_dark".to_string()
}

/// 获取用户自定义皮肤目录（`get_data_dir()/themes`）
pub fn get_themes_dir() -> PathBuf {
    crate::get_data_dir().join("themes")
}

fn apply_override(base: u32, raw: &Option<String>) -> u32 {
    raw.as_deref().and_then(parse_hex_color).unwrap_or(base)
}

fn merge_variant(
    mut base: SkinVariant,
    is_dark_override: Option<bool>,
    colors: &CustomSkinColors,
) -> SkinVariant {
    if let Some(dark) = is_dark_override {
        base.is_dark = dark;
    }
    base.bg_base = apply_override(base.bg_base, &colors.bg_base);
    base.bg_sidebar = apply_override(base.bg_sidebar, &colors.bg_sidebar);
    base.bg_surface = apply_override(base.bg_surface, &colors.bg_surface);
    base.bg_elevated = apply_override(base.bg_elevated, &colors.bg_elevated);
    base.bg_hover = apply_override(base.bg_hover, &colors.bg_hover);
    base.border = apply_override(base.border, &colors.border);
    base.border_subtle = apply_override(base.border_subtle, &colors.border_subtle);
    base.text_primary = apply_override(base.text_primary, &colors.text_primary);
    base.text_secondary = apply_override(base.text_secondary, &colors.text_secondary);
    base.text_muted = apply_override(base.text_muted, &colors.text_muted);
    base.accent = apply_override(base.accent, &colors.accent);
    base.success = apply_override(base.success, &colors.success);
    base.warning = apply_override(base.warning, &colors.warning);
    base.danger = apply_override(base.danger, &colors.danger);
    base.decoration_tint = apply_override(base.decoration_tint, &colors.decoration_tint);
    if let Some(chart_list) = &colors.chart {
        for (idx, hex_str) in chart_list.iter().take(5).enumerate() {
            if let Some(c) = parse_hex_color(hex_str) {
                base.chart[idx] = c;
            }
        }
    }
    base
}

/// 扫描 `get_data_dir()/themes/*.json` 加载自定义皮肤（单文件限制 64KB，非法文件自动忽略）
pub fn load_custom_skins() -> Vec<SkinSpec> {
    let dir = get_themes_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let builtins = builtin_skins();
    let mut loaded = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.len() > MAX_SKIN_FILE_BYTES {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<CustomSkinFile>(&raw) else {
            continue;
        };
        if parsed.id.trim().is_empty() || parsed.name.trim().is_empty() {
            continue;
        }
        if builtins.iter().any(|b| b.id == parsed.id) {
            continue;
        }

        let base = builtins
            .iter()
            .find(|b| b.id == parsed.base_skin)
            .or_else(|| builtins.first())
            .cloned();
        let Some(base_spec) = base else {
            continue;
        };

        let variant = match &parsed.colors {
            Some(c) => merge_variant(base_spec.dark, parsed.is_dark, c),
            None => {
                let mut v = base_spec.dark;
                if let Some(dark) = parsed.is_dark {
                    v.is_dark = dark;
                }
                v
            }
        };

        loaded.push(SkinSpec {
            id: parsed.id,
            name: parsed.name,
            tagline: if parsed.tagline.is_empty() {
                "本地自定义 JSON 皮肤".to_string()
            } else {
                parsed.tagline
            },
            badge: SkinBadge::Custom,
            default_surface: parsed.surface_mode.unwrap_or(base_spec.default_surface),
            decoration: parsed.decoration.unwrap_or(base_spec.decoration),
            shape: base_spec.shape,
            dark: variant,
            light: None,
            is_custom: true,
        });
    }

    loaded
}

/// 将指定皮肤导出为可编辑的 JSON 模板至 `themes/` 目录
pub fn export_skin_template(spec: &SkinSpec) -> Result<PathBuf, String> {
    let dir = get_themes_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建皮肤目录失败: {}", e))?;

    let v = spec.dark;
    let export_id = format!("custom_{}", spec.id);
    let template = CustomSkinFile {
        schema_version: 1,
        id: export_id.clone(),
        name: format!("{} 副本", spec.name),
        tagline: spec.tagline.clone(),
        base_skin: spec.id.clone(),
        is_dark: Some(v.is_dark),
        surface_mode: Some(spec.default_surface),
        decoration: Some(spec.decoration),
        colors: Some(CustomSkinColors {
            bg_base: Some(format_hex_color(rgb_u32(v.bg_base))),
            bg_sidebar: Some(format_hex_color(rgb_u32(v.bg_sidebar))),
            bg_surface: Some(format_hex_color(rgb_u32(v.bg_surface))),
            bg_elevated: Some(format_hex_color(rgb_u32(v.bg_elevated))),
            bg_hover: Some(format_hex_color(rgb_u32(v.bg_hover))),
            border: Some(format_hex_color(rgb_u32(v.border))),
            border_subtle: Some(format_hex_color(rgb_u32(v.border_subtle))),
            text_primary: Some(format_hex_color(rgb_u32(v.text_primary))),
            text_secondary: Some(format_hex_color(rgb_u32(v.text_secondary))),
            text_muted: Some(format_hex_color(rgb_u32(v.text_muted))),
            accent: Some(format_hex_color(rgb_u32(v.accent))),
            success: Some(format_hex_color(rgb_u32(v.success))),
            warning: Some(format_hex_color(rgb_u32(v.warning))),
            danger: Some(format_hex_color(rgb_u32(v.danger))),
            chart: Some(
                v.chart
                    .iter()
                    .map(|c| format_hex_color(rgb_u32(*c)))
                    .collect(),
            ),
            decoration_tint: Some(format_hex_color(rgb_u32(v.decoration_tint))),
        }),
    };

    let target = dir.join(format!("{}.json", export_id));
    let json = serde_json::to_string_pretty(&template)
        .map_err(|e| format!("序列化皮肤模板失败: {}", e))?;
    std::fs::write(&target, json).map_err(|e| format!("写入皮肤模板失败: {}", e))?;
    Ok(target)
}

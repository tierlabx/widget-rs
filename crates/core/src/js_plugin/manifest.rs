use gpui_component::IconName;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// JS 小部件扩展窗口配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsWindowConfig {
    #[serde(default = "default_width")]
    pub width: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default, alias = "blur")]
    pub blurred: bool,
    #[serde(default)]
    pub always_on_top: bool,
}

fn default_width() -> f32 {
    280.0
}

fn default_height() -> f32 {
    140.0
}

impl Default for JsWindowConfig {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            blurred: false,
            always_on_top: false,
        }
    }
}

/// JS 插件自动设置表单字段类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JsSettingFieldType {
    #[default]
    Text,
    Number,
    Boolean,
    Select,
    Secret,
}

/// JS 插件自动设置表单字段声明（对应 manifest.json 中的 `settings_schema` 数组项）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsSettingField {
    pub key: String,
    pub label: String,
    #[serde(default, rename = "type")]
    pub field_type: JsSettingFieldType,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub default: serde_json::Value,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
}

/// JS 小部件清单配置（对应 manifest.json / widget.json / gpui-shell.json）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsWidgetManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_author")]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default = "default_entry", alias = "main")]
    pub entry: String,
    #[serde(default)]
    pub window: JsWindowConfig,
    #[serde(default)]
    pub has_settings: bool,
    /// 可选的声明式设置表单 Schema（非空时宿主自动在控制面板「设置 → 小组件」生成原生表单）
    #[serde(default)]
    pub settings_schema: Vec<JsSettingField>,
    /// 插件分类标签
    #[serde(default)]
    pub tags: Vec<String>,
    /// 插件权限声明（如 network:<host> / desktop:open_url / desktop:clipboard_write / desktop:notify / system:stats）
    #[serde(default)]
    pub permissions: Vec<String>,
    /// 插件主页或文档链接
    #[serde(default)]
    pub homepage: Option<String>,
    /// 插件私有用户自定义配置默认值
    #[serde(default)]
    pub settings: serde_json::Value,
    /// 插件根目录的绝对路径（运行时填充）
    #[serde(skip)]
    pub root_dir: PathBuf,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

fn default_author() -> String {
    "社区开发者".to_string()
}

fn default_icon() -> String {
    "Clock".to_string()
}

fn default_entry() -> String {
    "main.js".to_string()
}

impl JsWidgetManifest {
    /// 从插件目录加载 manifest.json，并向下兼容 widget.json 或 gpui-shell.json
    pub fn load_from_dir<P: AsRef<Path>>(dir: P) -> anyhow::Result<Self> {
        let dir = dir.as_ref();
        let manifest_path = if dir.join("manifest.json").exists() {
            dir.join("manifest.json")
        } else if dir.join("widget.json").exists() {
            dir.join("widget.json")
        } else if dir.join("gpui-shell.json").exists() {
            dir.join("gpui-shell.json")
        } else {
            return Err(anyhow::anyhow!(
                "在目录 {:?} 中未找到 manifest.json、widget.json 或 gpui-shell.json",
                dir
            ));
        };

        let content = std::fs::read_to_string(&manifest_path)?;
        let mut manifest: Self = serde_json::from_str(&content)?;
        manifest.root_dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        Ok(manifest)
    }

    /// 是否具备可在控制面板渲染的有效自动设置表单
    pub fn has_effective_settings(&self) -> bool {
        !self.settings_schema.is_empty()
    }

    /// 解析图标名称为 GPUI Component 的 IconName
    pub fn parse_icon(&self) -> IconName {
        crate::marketplace::parse_icon_name(&self.icon)
    }

    /// 获取脚本入口文件的绝对路径
    pub fn entry_path(&self) -> PathBuf {
        self.root_dir.join(&self.entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_deserialization_with_entry() {
        let json = r#"{
            "id": "test_clock",
            "name": "测试时钟",
            "entry": "index.js"
        }"#;
        let manifest: JsWidgetManifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.id, "test_clock");
        assert_eq!(manifest.entry, "index.js");
        assert!(!manifest.has_effective_settings());
    }

    #[test]
    fn test_manifest_deserialization_with_settings_schema() {
        let json = r#"{
            "id": "weather_demo",
            "name": "天气示例",
            "has_settings": true,
            "settings_schema": [
                { "key": "city", "label": "城市", "type": "text", "default": "上海" },
                { "key": "api_key", "label": "API Key", "type": "secret", "default": "" },
                { "key": "unit", "label": "单位", "type": "select", "options": ["C", "F"], "default": "C" },
                { "key": "show_sec", "label": "显示秒数", "type": "boolean", "default": true },
                { "key": "interval", "label": "刷新秒数", "type": "number", "default": 60, "min": 10, "max": 3600 }
            ]
        }"#;
        let manifest: JsWidgetManifest = serde_json::from_str(json).unwrap();
        assert!(manifest.has_effective_settings());
        assert_eq!(manifest.settings_schema.len(), 5);
        assert_eq!(
            manifest.settings_schema[1].field_type,
            JsSettingFieldType::Secret
        );
        assert_eq!(manifest.settings_schema[2].options, vec!["C", "F"]);
    }

    #[test]
    fn test_load_clock_manifest() {
        let clock_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("extensions")
            .join("clock");
        if clock_dir.exists() {
            let manifest = JsWidgetManifest::load_from_dir(&clock_dir).unwrap();
            assert_eq!(manifest.id, "clock");
            assert_eq!(manifest.name, "时钟");
            assert_eq!(manifest.entry, "main.js");
            assert!(manifest.window.blurred);
        }
    }
}

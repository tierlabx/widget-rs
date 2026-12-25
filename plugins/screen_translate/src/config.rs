use gpui::{App, BorrowAppContext};
use serde::{Deserialize, Serialize};
use widget_core::AppConfig;

pub const PLUGIN_ID: &str = "screen_translate_widget";

fn default_true() -> bool {
    true
}

fn default_hotkey_modifiers() -> Vec<String> {
    vec!["Alt".to_string()]
}

fn default_hotkey_key() -> String {
    "D".to_string()
}

fn default_ocr_engine() -> String {
    "winrt".to_string()
}

fn default_ocr_language() -> String {
    "auto".to_string()
}

fn default_capture_preset() -> String {
    "standard".to_string()
}

fn default_popup_font_size() -> String {
    "default".to_string()
}

fn default_popup_position() -> String {
    "auto".to_string()
}

fn default_ai_base_url() -> String {
    "https://api.openai.com/v1".to_string()
}

fn default_ai_model() -> String {
    "gpt-4o-mini".to_string()
}

fn default_auto_close_delay() -> u64 {
    600
}

fn default_overlay_max_width() -> f32 {
    380.0
}

fn default_highlight_color() -> String {
    "#fde047".to_string()
}

/// 原词高亮背景色预设色板（默认经典亮黄，类似荧光笔效果）
pub const HIGHLIGHT_COLOR_PRESETS: &[(&str, &str)] = &[
    ("经典亮黄", "#fde047"),
    ("暖阳金黄", "#facc15"),
    ("柔和琥珀", "#fbbf24"),
    ("薄荷荧光", "#6ee7b7"),
    ("晴空浅蓝", "#7dd3fc"),
    ("樱花粉红", "#fda4af"),
];

/// 屏幕指词翻译插件配置（持久化在 AppConfig.plugin_data["screen_translate_widget"]）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScreenTranslateConfig {
    #[serde(default = "default_true")]
    pub hotkey_enabled: bool,
    #[serde(default = "default_true")]
    pub keep_hotkey_when_hidden: bool,
    #[serde(default = "default_hotkey_modifiers")]
    pub hotkey_modifiers: Vec<String>,
    #[serde(default = "default_hotkey_key")]
    pub hotkey_key: String,
    /// OCR 识别引擎：`winrt` | `paddle_onnx` | `ai_vision`
    #[serde(default = "default_ocr_engine")]
    pub ocr_engine: String,
    /// 开启后优先通过 Windows UI Automation 抓取光标处文本，失败自动回退 OCR
    #[serde(default)]
    pub uia_first: bool,
    #[serde(default = "default_ocr_language")]
    pub ocr_language: String,
    #[serde(default = "default_capture_preset")]
    pub capture_preset: String,
    #[serde(default)]
    pub dict_db_path: String,
    #[serde(default)]
    pub ai_enabled: bool,
    #[serde(default = "default_ai_base_url")]
    pub ai_base_url: String,
    #[serde(default = "default_ai_model")]
    pub ai_model: String,
    /// 视觉模型名称（留空时回退至 `ai_model`）
    #[serde(default)]
    pub ai_vision_model: String,
    /// AI 语境精译时附带当前局部截图以增强多模态理解
    #[serde(default)]
    pub ai_include_screenshot: bool,
    #[serde(default)]
    pub ai_api_key: String,
    #[serde(default)]
    pub auto_close_on_leave: bool,
    #[serde(default = "default_auto_close_delay")]
    pub auto_close_delay_ms: u64,
    #[serde(default = "default_overlay_max_width")]
    pub overlay_max_width: f32,
    #[serde(default = "default_highlight_color")]
    pub highlight_color: String,
    /// 浮层字号档位：`compact` | `default` | `large`
    #[serde(default = "default_popup_font_size")]
    pub popup_font_size: String,
    /// 浮层弹出位置偏好：`auto` | `below` | `above`
    #[serde(default = "default_popup_position")]
    pub popup_position: String,
    /// 是否保存查词上下文截图供历史复习与 Anki 卡片导出
    #[serde(default = "default_true")]
    pub save_screenshots: bool,
}

impl Default for ScreenTranslateConfig {
    fn default() -> Self {
        Self {
            hotkey_enabled: true,
            keep_hotkey_when_hidden: true,
            hotkey_modifiers: default_hotkey_modifiers(),
            hotkey_key: default_hotkey_key(),
            ocr_engine: default_ocr_engine(),
            uia_first: false,
            ocr_language: default_ocr_language(),
            capture_preset: default_capture_preset(),
            dict_db_path: String::new(),
            ai_enabled: false,
            ai_base_url: default_ai_base_url(),
            ai_model: default_ai_model(),
            ai_vision_model: String::new(),
            ai_include_screenshot: false,
            ai_api_key: String::new(),
            auto_close_on_leave: false,
            auto_close_delay_ms: default_auto_close_delay(),
            overlay_max_width: default_overlay_max_width(),
            highlight_color: default_highlight_color(),
            popup_font_size: default_popup_font_size(),
            popup_position: default_popup_position(),
            save_screenshots: true,
        }
    }
}

impl ScreenTranslateConfig {
    /// 获取当前 OCR 引擎中文显示名
    pub fn ocr_engine_label(&self) -> &'static str {
        match self.ocr_engine.as_str() {
            "paddle_onnx" => "PaddleOCR (ONNX)",
            "ai_vision" => "AI 视觉识图",
            _ => "WinRT 原生",
        }
    }

    /// 获取浮层字号缩放倍率
    pub fn popup_font_scale(&self) -> f32 {
        match self.popup_font_size.as_str() {
            "compact" => 0.9,
            "large" => 1.15,
            _ => 1.0,
        }
    }

    /// 获取浮层字号档位中文名
    pub fn popup_font_size_label(&self) -> &'static str {
        match self.popup_font_size.as_str() {
            "compact" => "紧凑 (90%)",
            "large" => "大号 (115%)",
            _ => "默认 (100%)",
        }
    }

    /// 获取浮层弹出位置偏好中文名
    pub fn popup_position_label(&self) -> &'static str {
        match self.popup_position.as_str() {
            "below" => "下方优先",
            "above" => "上方优先",
            _ => "自动防遮挡",
        }
    }

    /// 返回生效中的视觉模型名（留空时回退普通 `ai_model`）
    pub fn effective_vision_model(&self) -> &str {
        let v = self.ai_vision_model.trim();
        if v.is_empty() {
            self.ai_model.trim()
        } else {
            v
        }
    }

    /// 将配置的高亮 HEX 颜色解析为不透明 `Rgba`，非法值回退默认亮黄 `#fde047`
    pub fn highlight_rgba(&self) -> gpui::Rgba {
        let hex = widget_core::theme::parse_hex_color(&self.highlight_color).unwrap_or(0xfde047);
        widget_core::theme::rgb_u32(hex)
    }

    /// 规范化用户输入的 HEX 颜色字符串为小写 `#rrggbb`，非法输入返回 `None`
    pub fn normalize_hex_color(raw: &str) -> Option<String> {
        widget_core::theme::parse_hex_color(raw).map(|hex| format!("#{hex:06x}"))
    }

    /// 获取当前截屏逻辑尺寸 `(width, height)`
    pub fn capture_logical_size(&self) -> (f32, f32) {
        match self.capture_preset.as_str() {
            "compact" => (480.0, 140.0),
            "wide" => (800.0, 220.0),
            _ => (640.0, 180.0),
        }
    }

    /// 格式化热键展示文本（例如 `Alt+D`）
    pub fn hotkey_label(&self) -> String {
        if self.hotkey_modifiers.is_empty() {
            self.hotkey_key.clone()
        } else {
            format!("{}+{}", self.hotkey_modifiers.join("+"), self.hotkey_key)
        }
    }

    /// 解析为 Win32 `RegisterHotKey` 所需的 `(modifiers, vk)`
    pub fn parse_win32_hotkey(&self) -> (u32, u32) {
        const MOD_ALT: u32 = 0x0001;
        const MOD_CONTROL: u32 = 0x0002;
        const MOD_SHIFT: u32 = 0x0004;
        const MOD_WIN: u32 = 0x0008;
        const MOD_NOREPEAT: u32 = 0x4000;

        let mut mods = MOD_NOREPEAT;
        for m in &self.hotkey_modifiers {
            match m.to_ascii_lowercase().as_str() {
                "alt" => mods |= MOD_ALT,
                "ctrl" | "control" => mods |= MOD_CONTROL,
                "shift" => mods |= MOD_SHIFT,
                "win" | "super" => mods |= MOD_WIN,
                _ => {}
            }
        }
        if mods == MOD_NOREPEAT {
            mods |= MOD_ALT;
        }

        let key = self.hotkey_key.trim().to_ascii_uppercase();
        let vk = match key.as_str() {
            "SPACE" => 0x20,
            "TAB" => 0x09,
            "INSERT" => 0x2D,
            "DELETE" => 0x2E,
            "HOME" => 0x24,
            "END" => 0x23,
            "PAGEUP" => 0x21,
            "PAGEDOWN" => 0x22,
            "LEFT" => 0x25,
            "UP" => 0x26,
            "RIGHT" => 0x27,
            "DOWN" => 0x28,
            "`" => 0xC0,
            "-" => 0xBD,
            "=" => 0xBB,
            "[" => 0xDB,
            "]" => 0xDD,
            ";" => 0xBA,
            "'" => 0xDE,
            "," => 0xBC,
            "." => 0xBE,
            "/" => 0xBF,
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s.as_bytes()[0] as u32,
            "F1" => 0x70,
            "F2" => 0x71,
            "F3" => 0x72,
            "F4" => 0x73,
            "F5" => 0x74,
            "F6" => 0x75,
            "F7" => 0x76,
            "F8" => 0x77,
            "F9" => 0x78,
            "F10" => 0x79,
            "F11" => 0x7A,
            "F12" => 0x7B,
            _ => b'D' as u32,
        };
        (mods, vk)
    }

    pub fn load_from_app(cx: &App) -> Self {
        cx.try_global::<AppConfig>()
            .and_then(|cfg| cfg.get_plugin_data::<Self>(PLUGIN_ID))
            .unwrap_or_default()
    }

    pub fn save_to_app(&self, cx: &mut App) {
        if cx.try_global::<AppConfig>().is_some() {
            cx.update_global::<AppConfig, _>(|cfg, _| {
                cfg.set_plugin_data(PLUGIN_ID, self);
            });
            widget_core::save_config_now(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_highlight_color_and_new_fields() {
        let cfg = ScreenTranslateConfig::default();
        assert_eq!(cfg.highlight_color, "#fde047");
        assert_eq!(cfg.ocr_engine, "winrt");
        assert!(!cfg.uia_first);
        assert_eq!(cfg.popup_font_size, "default");
        assert_eq!(cfg.popup_position, "auto");
        assert!(cfg.save_screenshots);
        assert_eq!(cfg.popup_font_scale(), 1.0);
        let c = cfg.highlight_rgba();
        assert!((c.a - 1.0).abs() < f32::EPSILON);
        assert_eq!(widget_core::theme::format_hex_color(c), "#fde047");
    }

    #[test]
    fn test_custom_highlight_color_and_hotkey_parsing() {
        let mut cfg = ScreenTranslateConfig {
            highlight_color: "#6EE7B7".to_string(),
            hotkey_modifiers: vec!["Ctrl".to_string(), "Alt".to_string()],
            hotkey_key: "Space".to_string(),
            ..Default::default()
        };
        assert_eq!(
            widget_core::theme::format_hex_color(cfg.highlight_rgba()),
            "#6ee7b7"
        );
        let (mods, vk) = cfg.parse_win32_hotkey();
        assert_eq!(mods & 0x0003, 0x0003);
        assert_eq!(vk, 0x20);

        cfg.hotkey_key = "`".to_string();
        assert_eq!(cfg.parse_win32_hotkey().1, 0xC0);

        cfg.highlight_color = "invalid".to_string();
        assert_eq!(
            widget_core::theme::format_hex_color(cfg.highlight_rgba()),
            "#fde047"
        );
        assert_eq!(ScreenTranslateConfig::normalize_hex_color("zzz"), None);
    }
}

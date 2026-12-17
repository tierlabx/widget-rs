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

fn default_ocr_language() -> String {
    "auto".to_string()
}

fn default_capture_preset() -> String {
    "standard".to_string()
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
    340.0
}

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
    #[serde(default)]
    pub ai_api_key: String,
    #[serde(default)]
    pub auto_close_on_leave: bool,
    #[serde(default = "default_auto_close_delay")]
    pub auto_close_delay_ms: u64,
    #[serde(default = "default_overlay_max_width")]
    pub overlay_max_width: f32,
}

impl Default for ScreenTranslateConfig {
    fn default() -> Self {
        Self {
            hotkey_enabled: true,
            keep_hotkey_when_hidden: true,
            hotkey_modifiers: default_hotkey_modifiers(),
            hotkey_key: default_hotkey_key(),
            ocr_language: default_ocr_language(),
            capture_preset: default_capture_preset(),
            dict_db_path: String::new(),
            ai_enabled: false,
            ai_base_url: default_ai_base_url(),
            ai_model: default_ai_model(),
            ai_api_key: String::new(),
            auto_close_on_leave: false,
            auto_close_delay_ms: default_auto_close_delay(),
            overlay_max_width: default_overlay_max_width(),
        }
    }
}

impl ScreenTranslateConfig {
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
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    b as u32
                } else {
                    b'D' as u32
                }
            }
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

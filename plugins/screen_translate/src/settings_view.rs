use crate::config::{ScreenTranslateConfig, HIGHLIGHT_COLOR_PRESETS};
use crate::dict_installer;
use crate::ocr::available_ocr_languages;
use crate::ocr_assets;
use crate::settings_data_section::render_data_and_export_sections;
use crate::settings_ocr_section::render_ocr_section;
use crate::settings_view_widgets::{
    cycle_row, highlight_color_picker, hotkey_recorder_row, toggle_row,
};
use gpui::*;
use gpui_component::input::InputState;
use widget_core::{settings_card, settings_page_header, settings_section_header};

pub struct TranslateSettingsView {
    pub(crate) config: ScreenTranslateConfig,
    pub(crate) ocr_languages: Vec<String>,
    pub(crate) highlight_color_input: Entity<InputState>,
    pub(crate) dict_path_input: Entity<InputState>,
    pub(crate) ai_url_input: Entity<InputState>,
    pub(crate) ai_model_input: Entity<InputState>,
    pub(crate) ai_vision_model_input: Entity<InputState>,
    pub(crate) ai_key_input: Entity<InputState>,
    pub(crate) recording_hotkey: bool,
    pub(crate) hotkey_focus: FocusHandle,
    pub(crate) export_starred_only: bool,
    pub(crate) export_notice: Option<String>,
    pub(crate) saved_notice: Option<String>,
    pub(crate) polling_downloads: bool,
}

impl TranslateSettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = ScreenTranslateConfig::load_from_app(cx);
        let highlight_color_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("#fde047");
            s.set_value(&config.highlight_color, window, cx);
            s
        });
        let dict_path_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("留空默认读取数据目录下 dict.db");
            s.set_value(&config.dict_db_path, window, cx);
            s
        });
        let ai_url_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("https://api.openai.com/v1");
            s.set_value(&config.ai_base_url, window, cx);
            s
        });
        let ai_model_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("gpt-4o-mini");
            s.set_value(&config.ai_model, window, cx);
            s
        });
        let ai_vision_model_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("留空默认复用文本模型");
            s.set_value(&config.ai_vision_model, window, cx);
            s
        });
        let ai_key_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("sk-...（本地 Ollama 可留空）");
            s.set_value(&config.ai_api_key, window, cx);
            s
        });

        let mut this = Self {
            config,
            ocr_languages: available_ocr_languages(),
            highlight_color_input,
            dict_path_input,
            ai_url_input,
            ai_model_input,
            ai_vision_model_input,
            ai_key_input,
            recording_hotkey: false,
            hotkey_focus: cx.focus_handle(),
            export_starred_only: false,
            export_notice: None,
            saved_notice: None,
            polling_downloads: false,
        };
        if ocr_assets::is_paddle_downloading() || dict_installer::is_dict_downloading() {
            this.ensure_download_poll(cx);
        }
        this
    }
}

impl Render for TranslateSettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = widget_core::theme::active_theme(cx).panel;
        let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);
        let hotkey_label = self.config.hotkey_label();

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(14.0))
            .child(settings_page_header(
                "屏幕查词",
                "切换 OCR 引擎（WinRT / PaddleOCR / AI 视觉）、管理离线词典、录制自由热键与导出 Anki",
            ))
            .child(settings_section_header("热键与浮层外观"))
            .child(
                settings_card()
                    .child(toggle_row(
                        "st-hotkey-enabled",
                        "启用全局热键查词",
                        format!("当前组合键：{hotkey_label}"),
                        self.config.hotkey_enabled,
                        false,
                        |this, cx| {
                            this.config.hotkey_enabled = !this.config.hotkey_enabled;
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(hotkey_recorder_row(
                        &hotkey_label,
                        self.recording_hotkey,
                        &self.hotkey_focus,
                        cx,
                    ))
                    .child(toggle_row(
                        "st-keep-hidden",
                        "隐藏卡片后保持热键生效",
                        "关闭桌面小组件卡片时仍可使用全局热键查词",
                        self.config.keep_hotkey_when_hidden,
                        true,
                        |this, cx| {
                            this.config.keep_hotkey_when_hidden =
                                !this.config.keep_hotkey_when_hidden;
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(toggle_row(
                        "st-auto-leave",
                        "鼠标移出浮层自动关闭",
                        "进入浮层后移出 600ms 自动收起（钉住时除外）",
                        self.config.auto_close_on_leave,
                        true,
                        |this, cx| {
                            this.config.auto_close_on_leave = !this.config.auto_close_on_leave;
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(cycle_row(
                        "st-popup-font-size",
                        "浮层字号档位",
                        None,
                        self.config.popup_font_size_label(),
                        true,
                        |this, cx| {
                            this.config.popup_font_size =
                                match this.config.popup_font_size.as_str() {
                                    "compact" => "default".to_string(),
                                    "default" => "large".to_string(),
                                    _ => "compact".to_string(),
                                };
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(cycle_row(
                        "st-popup-position",
                        "浮层弹出位置偏好",
                        None,
                        self.config.popup_position_label(),
                        true,
                        |this, cx| {
                            this.config.popup_position =
                                match this.config.popup_position.as_str() {
                                    "auto" => "below".to_string(),
                                    "below" => "above".to_string(),
                                    _ => "auto".to_string(),
                                };
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(highlight_color_picker(
                        &self.config.highlight_color,
                        self.config.highlight_rgba(),
                        HIGHLIGHT_COLOR_PRESETS,
                        &self.highlight_color_input,
                        |this, hex, window, cx| {
                            this.config.highlight_color = hex.to_string();
                            this.highlight_color_input.update(cx, |s, cx| {
                                s.set_value(hex, window, cx);
                            });
                            this.config.save_to_app(cx);
                            this.saved_notice = Some("高亮颜色已更新".to_string());
                            cx.notify();
                        },
                        cx,
                    )),
            )
            .child(render_ocr_section(&self.config, &self.ocr_languages, cx))
            .child(render_data_and_export_sections(
                &self.config,
                &self.dict_path_input,
                &self.ai_url_input,
                &self.ai_model_input,
                &self.ai_vision_model_input,
                &self.ai_key_input,
                self.export_starred_only,
                self.export_notice.as_deref(),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(10.0))
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.success)
                            .child(self.saved_notice.clone().unwrap_or_default()),
                    )
                    .child(
                        div()
                            .id("st-save-all-btn")
                            .px(px(18.0))
                            .py(px(8.0))
                            .rounded(px(t.shape.radius_control))
                            .cursor_pointer()
                            .bg(t.accent)
                            .hover(move |s| s.bg(accent_hover))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_on_accent)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_and_apply(cx);
                                cx.notify();
                            }))
                            .child("保存配置"),
                    ),
            )
    }
}

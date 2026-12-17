use crate::config::ScreenTranslateConfig;
use crate::dict::resolve_dict_path;
use crate::ocr::available_ocr_languages;
use gpui::*;
use gpui_component::input::{Input, InputState};
use widget_core::{render_settings_shell, settings_card, settings_section_header};

const HOTKEY_PRESETS: &[(&[&str], &str)] = &[
    (&["Alt"], "D"),
    (&["Alt"], "Q"),
    (&["Ctrl", "Shift"], "D"),
    (&["Ctrl", "Shift"], "T"),
];

pub struct TranslateSettingsView {
    config: ScreenTranslateConfig,
    ocr_languages: Vec<String>,
    dict_path_input: Entity<InputState>,
    ai_url_input: Entity<InputState>,
    ai_model_input: Entity<InputState>,
    ai_key_input: Entity<InputState>,
    saved_notice: Option<String>,
}

impl TranslateSettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = ScreenTranslateConfig::load_from_app(cx);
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
        let ai_key_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("sk-...（本地 Ollama 可留空）");
            s.set_value(&config.ai_api_key, window, cx);
            s
        });

        Self {
            config,
            ocr_languages: available_ocr_languages(),
            dict_path_input,
            ai_url_input,
            ai_model_input,
            ai_key_input,
            saved_notice: None,
        }
    }

    fn save_and_apply(&mut self, cx: &mut Context<Self>) {
        self.config.dict_db_path = self.dict_path_input.read(cx).value().trim().to_string();
        self.config.ai_base_url = self.ai_url_input.read(cx).value().trim().to_string();
        self.config.ai_model = self.ai_model_input.read(cx).value().trim().to_string();
        self.config.ai_api_key = self.ai_key_input.read(cx).value().trim().to_string();
        self.config.save_to_app(cx);
        crate::reload_hotkey(cx);
        self.saved_notice = Some("配置已保存并生效".to_string());
    }
}

fn toggle_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    value: bool,
    on_toggle: impl Fn(&mut TranslateSettingsView, &mut Context<TranslateSettingsView>) + 'static,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xe6edf3))
                        .child(label.into()),
                )
                .child(div().text_xs().text_color(rgb(0x8b949e)).child(desc.into())),
        )
        .child(
            div()
                .id(id.into())
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(999.0))
                .cursor_pointer()
                .text_xs()
                .bg(if value { rgb(0x238636) } else { rgb(0x21262d) })
                .text_color(if value { rgb(0xffffff) } else { rgb(0x8b949e) })
                .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, cx)))
                .child(if value { "已开启" } else { "已关闭" }),
        )
}

fn input_field(label: &str, input: &Entity<InputState>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(14.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(rgb(0x21262d))
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x8b949e))
                .child(label.to_string()),
        )
        .child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(rgb(0x0d1117))
                .border_1()
                .border_color(rgb(0x30363d))
                .child(Input::new(input).appearance(false).bordered(false)),
        )
}

impl Render for TranslateSettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dict_path = resolve_dict_path(&self.config.dict_db_path);
        let dict_status = if dict_path.is_file() {
            format!("本地词典已就绪：{}", dict_path.display())
        } else {
            "未配置本地 dict.db 时将自动使用免费在线双语快译 + 本地缓存".to_string()
        };
        let lang_options: Vec<String> = std::iter::once("auto".to_string())
            .chain(self.ocr_languages.iter().cloned())
            .collect();
        let current_lang = self.config.ocr_language.clone();
        let preset_label = match self.config.capture_preset.as_str() {
            "compact" => "紧凑 (480x140)",
            "wide" => "宽语境 (800x220)",
            _ => "标准 (640x180)",
        };
        let hotkey_label = self.config.hotkey_label();

        let content = div()
            .flex()
            .flex_col()
            .p(px(16.0))
            .gap(px(10.0))
            .child(settings_section_header("热键与浮层行为"))
            .child(
                settings_card()
                    .child(toggle_row(
                        "st-hotkey-enabled",
                        "启用全局热键查词",
                        format!("当前组合键：{hotkey_label}"),
                        self.config.hotkey_enabled,
                        |this, cx| {
                            this.config.hotkey_enabled = !this.config.hotkey_enabled;
                            this.save_and_apply(cx);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(14.0))
                            .py(px(10.0))
                            .border_t_1()
                            .border_color(rgb(0x21262d))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0xe6edf3))
                                    .child("切换组合键"),
                            )
                            .child(
                                div()
                                    .id("st-hotkey-cycle")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(rgb(0x21262d))
                                    .text_color(rgb(0xe6edf3))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let cur = this.config.hotkey_label();
                                        let idx = HOTKEY_PRESETS
                                            .iter()
                                            .position(|(m, k)| {
                                                format!("{}+{k}", m.join("+")) == cur
                                            })
                                            .map(|i| (i + 1) % HOTKEY_PRESETS.len())
                                            .unwrap_or(0);
                                        let (mods, key) = HOTKEY_PRESETS[idx];
                                        this.config.hotkey_modifiers =
                                            mods.iter().map(|s| s.to_string()).collect();
                                        this.config.hotkey_key = key.to_string();
                                        this.save_and_apply(cx);
                                        cx.notify();
                                    }))
                                    .child(hotkey_label),
                            ),
                    )
                    .child(
                        div()
                            .border_t_1()
                            .border_color(rgb(0x21262d))
                            .child(toggle_row(
                                "st-keep-hidden",
                                "隐藏卡片后保持热键生效",
                                "关闭桌面小组件卡片时仍可使用全局热键查词",
                                self.config.keep_hotkey_when_hidden,
                                |this, cx| {
                                    this.config.keep_hotkey_when_hidden =
                                        !this.config.keep_hotkey_when_hidden;
                                    this.save_and_apply(cx);
                                    cx.notify();
                                },
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .border_t_1()
                            .border_color(rgb(0x21262d))
                            .child(toggle_row(
                                "st-auto-leave",
                                "鼠标移出浮层自动关闭",
                                "进入浮层后移出 600ms 自动收起（钉住时除外）",
                                self.config.auto_close_on_leave,
                                |this, cx| {
                                    this.config.auto_close_on_leave =
                                        !this.config.auto_close_on_leave;
                                    this.save_and_apply(cx);
                                    cx.notify();
                                },
                                cx,
                            )),
                    ),
            )
            .child(settings_section_header("OCR 识别引擎（2x 高清增强）"))
            .child(
                settings_card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(14.0))
                            .py(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xe6edf3))
                                            .child("识别语言包"),
                                    )
                                    .child(div().text_xs().text_color(rgb(0x8b949e)).child(
                                        if self.ocr_languages.is_empty() {
                                            "未检测到语言包，请在 Windows 设置中添加".to_string()
                                        } else {
                                            format!("已安装：{}", self.ocr_languages.join(", "))
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id("st-ocr-lang-cycle")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(rgb(0x21262d))
                                    .text_color(rgb(0xe6edf3))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let idx = lang_options
                                            .iter()
                                            .position(|l| l == &this.config.ocr_language)
                                            .map(|i| (i + 1) % lang_options.len())
                                            .unwrap_or(0);
                                        this.config.ocr_language = lang_options[idx].clone();
                                        this.save_and_apply(cx);
                                        cx.notify();
                                    }))
                                    .child(current_lang),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(14.0))
                            .py(px(10.0))
                            .border_t_1()
                            .border_color(rgb(0x21262d))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0xe6edf3))
                                    .child("截屏范围档位"),
                            )
                            .child(
                                div()
                                    .id("st-capture-preset")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(rgb(0x21262d))
                                    .text_color(rgb(0xe6edf3))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.config.capture_preset =
                                            match this.config.capture_preset.as_str() {
                                                "compact" => "standard".to_string(),
                                                "standard" => "wide".to_string(),
                                                _ => "compact".to_string(),
                                            };
                                        this.save_and_apply(cx);
                                        cx.notify();
                                    }))
                                    .child(preset_label),
                            ),
                    ),
            )
            .child(settings_section_header("离线词典与 AI 语境"))
            .child(
                settings_card()
                    .child(
                        div()
                            .px(px(14.0))
                            .py(px(8.0))
                            .text_xs()
                            .text_color(rgb(0x8b949e))
                            .child(dict_status),
                    )
                    .child(input_field(
                        "本地 ECDICT dict.db 路径（可选）",
                        &self.dict_path_input,
                    ))
                    .child(
                        div()
                            .border_t_1()
                            .border_color(rgb(0x21262d))
                            .child(toggle_row(
                                "st-ai-enabled",
                                "启用 AI 语境精译",
                                "结合 OCR 整行上下文解释词义并翻译整句",
                                self.config.ai_enabled,
                                |this, cx| {
                                    this.config.ai_enabled = !this.config.ai_enabled;
                                    this.save_and_apply(cx);
                                    cx.notify();
                                },
                                cx,
                            )),
                    )
                    .child(input_field("OpenAI 兼容接口 Base URL", &self.ai_url_input))
                    .child(input_field("模型名称 (Model)", &self.ai_model_input))
                    .child(input_field(
                        "API Key（本地 Ollama 可留空）",
                        &self.ai_key_input,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x3fb950))
                            .child(self.saved_notice.clone().unwrap_or_default()),
                    )
                    .child(
                        div()
                            .id("st-save-all-btn")
                            .px(px(16.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .cursor_pointer()
                            .bg(rgb(0x238636))
                            .hover(|s| s.bg(rgb(0x2ea043)))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_and_apply(cx);
                                cx.notify();
                            }))
                            .child("保存配置"),
                    ),
            );

        render_settings_shell("屏幕查词设置", content)
    }
}

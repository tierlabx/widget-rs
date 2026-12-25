use crate::config::ScreenTranslateConfig;
use crate::dict::resolve_dict_path;
use crate::dict_installer::{self, DictDownloadStatus};
use crate::settings_view::TranslateSettingsView;
use crate::settings_view_widgets::{input_field, toggle_row};
use gpui::*;
use gpui_component::input::InputState;
use widget_core::{settings_card, settings_section_header};

/// 渲染设置页「离线词典与 AI 语境」以及「历史截图与生词导出」两张卡片
pub(crate) fn render_data_and_export_sections(
    config: &ScreenTranslateConfig,
    dict_path_input: &Entity<InputState>,
    ai_url_input: &Entity<InputState>,
    ai_model_input: &Entity<InputState>,
    ai_vision_model_input: &Entity<InputState>,
    ai_key_input: &Entity<InputState>,
    export_starred_only: bool,
    export_notice: Option<&str>,
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let accent = t.accent;
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);

    let dict_path = resolve_dict_path(&config.dict_db_path);
    let dict_exists = dict_path.is_file();
    let dl_status = dict_installer::get_dict_download_status();
    let downloading = matches!(dl_status, DictDownloadStatus::Downloading { .. });
    let dict_status_text = match &dl_status {
        DictDownloadStatus::Downloading { stage, percent } => {
            format!("{stage} ({percent}%)")
        }
        DictDownloadStatus::Error(err) => format!("词典下载失败：{err}"),
        _ if dict_exists => format!("离线词典已就绪：{}", dict_path.display()),
        _ => "未安装本地 dict.db（点击右侧一键下载开源 ECDICT，平时自动使用在线快译+缓存）"
            .to_string(),
    };

    let dict_ai_card = settings_card()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(20.0))
                .py(px(12.0))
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
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child("ECDICT 离线词典 (SQLite)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(match &dl_status {
                                    DictDownloadStatus::Error(_) => t.danger,
                                    _ if dict_exists => t.success,
                                    _ => t.text_secondary,
                                })
                                .truncate()
                                .child(dict_status_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("st-dict-download-btn")
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(if downloading { t.bg_elevated } else { accent })
                                .border_1()
                                .border_color(if downloading { t.border } else { accent })
                                .hover(move |s| if downloading { s } else { s.bg(accent_hover) })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if downloading {
                                    t.text_secondary
                                } else {
                                    t.text_on_accent
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_dict_download(cx);
                                }))
                                .child(if downloading {
                                    "下载中..."
                                } else if dict_exists {
                                    "重新下载"
                                } else {
                                    "一键下载"
                                }),
                        )
                        .child(
                            div()
                                .id("st-dict-clean-btn")
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .hover(move |s| s.bg(hover_bg))
                                .text_xs()
                                .text_color(t.text_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.delete_default_dict(cx);
                                }))
                                .child("删除"),
                        ),
                ),
        )
        .child(input_field(
            "自定义 ECDICT dict.db 路径（可选）",
            dict_path_input,
            cx,
        ))
        .child(toggle_row(
            "st-ai-enabled",
            "启用 AI 语境精译",
            "结合前后多行上下文解释当前词义并翻译目标句",
            config.ai_enabled,
            true,
            |this, cx| this.toggle_ai_enabled(cx),
            cx,
        ))
        .child(toggle_row(
            "st-ai-include-shot",
            "AI 精译附带局部截图",
            "多模态模型可结合画面排版与语境消歧（可能略增耗流）",
            config.ai_include_screenshot,
            true,
            |this, cx| this.toggle_ai_include_screenshot(cx),
            cx,
        ))
        .child(input_field("OpenAI 兼容接口 Base URL", ai_url_input, cx))
        .child(input_field("文本模型名称 (Model)", ai_model_input, cx))
        .child(input_field(
            "视觉模型名称（留空默认复用文本模型）",
            ai_vision_model_input,
            cx,
        ))
        .child(input_field(
            "API Key（本地 Ollama 可留空）",
            ai_key_input,
            cx,
        ));

    let export_card = settings_card()
        .child(toggle_row(
            "st-save-screenshots",
            "保存查词上下文截图",
            "将命中词周边画面存为 PNG，随 Anki .apkg 一并导出用于记忆回顾",
            config.save_screenshots,
            false,
            |this, cx| this.toggle_save_screenshots(cx),
            cx,
        ))
        .child(toggle_row(
            "st-export-starred-only",
            "仅导出星标生词",
            "关闭则导出全部查词历史记录",
            export_starred_only,
            true,
            |this, cx| this.toggle_export_starred_only(cx),
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(20.0))
                .py(px(14.0))
                .border_t_1()
                .border_color(t.border_subtle)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("st-export-anki")
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(accent)
                                .hover(move |s| s.bg(accent_hover))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_on_accent)
                                .on_click(cx.listener(|this, _, _, cx| this.run_export("apkg", cx)))
                                .child("导出 Anki (.apkg)"),
                        )
                        .child(
                            div()
                                .id("st-export-csv")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .hover(move |s| s.bg(hover_bg))
                                .text_xs()
                                .text_color(t.text_primary)
                                .on_click(cx.listener(|this, _, _, cx| this.run_export("csv", cx)))
                                .child("导出 CSV"),
                        )
                        .child(
                            div()
                                .id("st-export-json")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .hover(move |s| s.bg(hover_bg))
                                .text_xs()
                                .text_color(t.text_primary)
                                .on_click(cx.listener(|this, _, _, cx| this.run_export("json", cx)))
                                .child("导出 JSON"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.success)
                        .child(export_notice.unwrap_or("").to_string()),
                ),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(settings_section_header("离线词典与 AI 语境"))
                .child(dict_ai_card),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(settings_section_header("历史留存与生词导出"))
                .child(export_card),
        )
}

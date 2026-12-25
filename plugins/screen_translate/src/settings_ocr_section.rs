use crate::config::ScreenTranslateConfig;
use crate::ocr_assets::{self, PaddleDownloadStatus};
use crate::settings_view::TranslateSettingsView;
use crate::settings_view_widgets::{cycle_row, toggle_row};
use gpui::*;
use widget_core::{settings_card, settings_section_header};

const OCR_ENGINES: &[(&str, &str, &str)] = &[
    ("winrt", "WinRT 原生", "零额外内存"),
    ("paddle_onnx", "PaddleOCR", "ONNX 本地"),
    ("ai_vision", "AI 视觉识图", "多模态直译"),
];

/// 渲染设置页「OCR 识别引擎」卡片（3 引擎切换 + UIA 优先 + PaddleOCR 资源下载管理）
pub(crate) fn render_ocr_section(
    config: &ScreenTranslateConfig,
    ocr_languages: &[String],
    cx: &mut Context<TranslateSettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let accent = t.accent;
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);

    let lang_options: Vec<String> = std::iter::once("auto".to_string())
        .chain(ocr_languages.iter().cloned())
        .collect();
    let current_lang = config.ocr_language.clone();
    let lang_desc = if ocr_languages.is_empty() {
        "未检测到系统语言包，请在 Windows 设置中添加".to_string()
    } else {
        format!("已安装：{}", ocr_languages.join(", "))
    };
    let preset_label = match config.capture_preset.as_str() {
        "compact" => "紧凑 (480x140)",
        "wide" => "宽语境 (800x220)",
        _ => "标准 (640x180)",
    };

    let engine_buttons = OCR_ENGINES.iter().map(|&(id, label, sub)| {
        let active = config.ocr_engine == id;
        let id_owned = id.to_string();
        div()
            .id(SharedString::from(format!("st-engine-{id}")))
            .flex()
            .flex_col()
            .items_center()
            .flex_1()
            .min_w_0()
            .px(px(10.0))
            .py(px(8.0))
            .gap(px(2.0))
            .rounded(px(t.shape.radius_control))
            .cursor_pointer()
            .bg(if active {
                widget_core::theme::with_alpha(accent, 0.14)
            } else {
                t.bg_elevated
            })
            .border_1()
            .border_color(if active { accent } else { t.border })
            .hover(move |s| if active { s } else { s.bg(hover_bg) })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_ocr_engine(id_owned.clone(), cx);
            }))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { accent } else { t.text_primary })
                    .child(label),
            )
            .child(div().text_xs().text_color(t.text_muted).child(sub))
    });

    let dl_status = ocr_assets::get_paddle_download_status();
    let ready = ocr_assets::paddle_assets_ready();
    let downloading = matches!(dl_status, PaddleDownloadStatus::Downloading { .. });
    let status_text = match &dl_status {
        PaddleDownloadStatus::Downloading { stage, percent } => {
            format!("{stage} ({percent}%)")
        }
        PaddleDownloadStatus::Error(err) => format!("下载失败：{err}"),
        PaddleDownloadStatus::Done => ocr_assets::paddle_assets_summary(),
        PaddleDownloadStatus::Idle => ocr_assets::paddle_assets_summary(),
    };

    let mut card = settings_card()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(20.0))
                .py(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child("识别引擎切换"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child(format!(
                                    "当前引擎：{}。默认 WinRT 零额外内存；PaddleOCR 支持中英混排与艺术字；AI 视觉直读游戏/漫画",
                                    config.ocr_engine_label()
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .children(engine_buttons),
                ),
        )
        .child(toggle_row(
            "st-uia-first",
            "优先 UIA 文本抓取",
            "对浏览器、编辑器与原生控件直接取词（零 OCR 误差），失败自动回退所选引擎",
            config.uia_first,
            true,
            |this, cx| {
                this.toggle_uia_first(cx);
            },
            cx,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(20.0))
                .py(px(12.0))
                .border_t_1()
                .border_color(t.border_subtle)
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
                                .child("PaddleOCR PP-OCRv6 (ONNX) 本地资源"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(match &dl_status {
                                    PaddleDownloadStatus::Error(_) => t.danger,
                                    _ if ready => t.success,
                                    _ => t.text_secondary,
                                })
                                .truncate()
                                .child(status_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("st-paddle-download-btn")
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(t.shape.radius_control))
                                .cursor_pointer()
                                .bg(if downloading { t.bg_elevated } else { accent })
                                .border_1()
                                .border_color(if downloading { t.border } else { accent })
                                .hover(move |s| {
                                    if downloading {
                                        s
                                    } else {
                                        s.bg(accent_hover)
                                    }
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if downloading {
                                    t.text_secondary
                                } else {
                                    t.text_on_accent
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_paddle_download(cx);
                                }))
                                .child(if downloading {
                                    "下载中..."
                                } else if ready {
                                    "校验补全"
                                } else {
                                    "一键下载"
                                }),
                        )
                        .child(
                            div()
                                .id("st-paddle-clean-btn")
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
                                    this.clean_paddle_assets(cx);
                                }))
                                .child("清理"),
                        ),
                ),
        )
        .child(cycle_row(
            "st-ocr-lang-cycle",
            "WinRT 语言包",
            Some(lang_desc.into()),
            current_lang,
            true,
            move |this, cx| {
                this.cycle_ocr_language(&lang_options, cx);
            },
            cx,
        ))
        .child(cycle_row(
            "st-capture-preset",
            "截屏范围档位",
            None,
            preset_label,
            true,
            |this, cx| {
                this.cycle_capture_preset(cx);
            },
            cx,
        ));

    if config.ocr_engine == "ai_vision" {
        card = card.child(
            div()
                .px(px(20.0))
                .py(px(10.0))
                .border_t_1()
                .border_color(t.border_subtle)
                .text_xs()
                .text_color(t.warning)
                .child("提示：AI 视觉识图需要在下方「AI 语境」区填写支持图片输入的模型（如 gpt-4o-mini / gemini-2.5-flash）。"),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(settings_section_header("OCR 识别引擎"))
        .child(card)
}

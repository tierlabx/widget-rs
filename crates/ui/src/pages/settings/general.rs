use crate::components::button::{Button, ButtonVariant};
use crate::components::toggle::toggle_switch;
use crate::layout::{page_header, section_title, settings_card, settings_row};
use crate::marketplace::{clear_cache_with_notice, fetch_marketplace_index};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Input, InputState};

pub fn render_general_settings(
    marketplace_url_input: &Option<Entity<InputState>>,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> Vec<gpui::AnyElement> {
    let auto_start = cx
        .try_global::<widget_core::AppConfig>()
        .is_some_and(|c| c.auto_start);
    let silent_start = cx
        .try_global::<widget_core::AppConfig>()
        .is_some_and(|c| c.silent_start);

    let url_input_for_save = marketplace_url_input.clone();
    let reset_handler = cx.listener(|this, _: &ClickEvent, window, cx| {
        cx.update_global::<widget_core::AppConfig, _>(|c, _| {
            c.marketplace_url.clear();
        });
        widget_core::save_config_now(cx);
        if let Some(input) = &this.marketplace_url_input {
            input.update(cx, |state, cx| {
                state.set_value("", window, cx);
            });
        }
        cx.defer(|cx| {
            fetch_marketplace_index(true, cx);
        });
        cx.notify();
    });

    let t = widget_core::theme::active_theme(cx).panel;
    vec![
        div()
            .flex()
            .justify_between()
            .items_center()
            .w_full()
            .child(page_header("通用设置", "配置开机自启动与桌面行为"))
            .into_any_element(),
        settings_card()
            .child(
                settings_row(true)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child("开机自启动"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .child("系统启动时自动在后台运行 Widget-RS"),
                            ),
                    )
                    .child(toggle_switch("auto-start", auto_start, move |val, cx| {
                        cx.update_global::<widget_core::AppConfig, _>(|c, _| {
                            c.auto_start = val;
                        });
                        if let Ok(exe_path) = std::env::current_exe() {
                            if let Some(exe_str) = exe_path.to_str() {
                                let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
                                if let Ok(run_key) = hkcu.open_subkey_with_flags(
                                    "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                                    winreg::enums::KEY_ALL_ACCESS,
                                ) {
                                    if val {
                                        let exe_path_quoted = format!("\"{}\"", exe_str);
                                        let _ = run_key.set_value("WidgetRS", &exe_path_quoted);
                                    } else {
                                        let _ = run_key.delete_value("WidgetRS");
                                    }
                                    let _ = run_key.delete_value("Widget RS");
                                }
                            }
                        }
                        widget_core::save_config_now(cx);
                    })),
            )
            .child(
                settings_row(false)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child("静默启动"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .child("应用启动时在后台静默运行，不主动打开控制面板"),
                            ),
                    )
                    .child(toggle_switch(
                        "silent-start",
                        silent_start,
                        move |val, cx| {
                            cx.update_global::<widget_core::AppConfig, _>(|c, _| {
                                c.silent_start = val;
                            });
                            widget_core::save_config_now(cx);
                        },
                    )),
            )
            .into_any_element(),
        section_title("插件市场").into_any_element(),
        settings_card()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(12.0))
                    .p(px(20.0))
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child("自定义插件市场索引源"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .child("支持 HTTP/HTTPS 地址或本地 file:// 索引文件，留空使用官方源及加速镜像"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .w_full()
                            .px(px(10.0))
                            .py(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border)
                            .rounded(px(6.0))
                            .when_some(marketplace_url_input.clone(), |d, input| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .child(Input::new(&input).appearance(false).bordered(false)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                Button::new("btn-save-marketplace-url", "保存并刷新")
                                    .variant(ButtonVariant::Default)
                                    .icon(gpui_component::IconName::Check)
                                    .on_click(move |_, _, cx| {
                                        let next_url = url_input_for_save
                                            .as_ref()
                                            .map(|i| i.read(cx).value().trim().to_string())
                                            .unwrap_or_default();
                                        cx.update_global::<widget_core::AppConfig, _>(|c, _| {
                                            c.marketplace_url = next_url;
                                        });
                                        widget_core::save_config_now(cx);
                                        fetch_marketplace_index(true, cx);
                                    }),
                            )
                            .child(
                                Button::new("btn-reset-marketplace-url", "恢复默认")
                                    .variant(ButtonVariant::Outline)
                                    .on_click(reset_handler),
                            ),
                    ),
            )
            .child(
                settings_row(false)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child("市场索引缓存"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .child("本地缓存有效期为 12 小时，清除后将在下次访问市场时重新拉取"),
                            ),
                    )
                    .child(
                        Button::new("btn-clear-marketplace-cache", "清除缓存")
                            .variant(ButtonVariant::Secondary)
                            .on_click(|_, _, cx| {
                                clear_cache_with_notice(cx);
                            }),
                    ),
            )
            .into_any_element(),
    ]
}

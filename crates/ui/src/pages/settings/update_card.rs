use crate::components::toggle::toggle_switch;
use crate::layout::{section_title, settings_card, settings_row};
use crate::update::{
    apply_update_and_restart, check_for_update, download_update, MainWindowUpdateBridge,
    UpdateStatus,
};
use gpui::*;
use gpui_component::IconName;

pub fn render_update_section(cx: &mut Context<crate::main_window::MainWindow>) -> impl IntoElement {
    let auto_check_update = cx
        .try_global::<widget_core::AppConfig>()
        .is_some_and(|c| c.auto_check_update);

    let update_status = cx
        .try_global::<MainWindowUpdateBridge>()
        .map(|bridge| &bridge.status)
        .unwrap_or(&UpdateStatus::Idle);

    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    let accent_border = widget_core::theme::with_alpha(t.accent, 0.35);
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.24);
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(section_title("更新"))
        .child(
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
                                        .child("自动检查更新"),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(t.text_secondary)
                                        .child("启动时自动联网检查是否有新版本可用"),
                                ),
                        )
                        .child(toggle_switch(
                            "auto-check-update",
                            auto_check_update,
                            |val, cx| {
                                cx.update_global::<widget_core::AppConfig, _>(|c, _| {
                                    c.auto_check_update = val;
                                });
                                cx.refresh_windows();
                            },
                        )),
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
                                        .child("检查更新"),
                                )
                                .child(rarest_status_label(update_status)),
                        )
                        .child(match update_status {
                            UpdateStatus::Idle
                            | UpdateStatus::UpToDate
                            | UpdateStatus::Error(_) => div()
                                .id("check-update-btn")
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(|_, _, cx| {
                                    check_for_update(cx);
                                })
                                .child(
                                    div()
                                        .text_color(t.text_secondary)
                                        .child(gpui_component::Icon::new(IconName::LoaderCircle)),
                                )
                                .child(mention_button_label("检查更新"))
                                .into_any_element(),
                            UpdateStatus::Checking => div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .child(
                                    div()
                                        .text_color(t.accent)
                                        .child(gpui_component::Icon::new(IconName::LoaderCircle)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(t.text_secondary)
                                        .child("检查中..."),
                                )
                                .into_any_element(),
                            UpdateStatus::Available {
                                download_url,
                                is_installer,
                                ..
                            } => {
                                let url = download_url.clone();
                                let installer_flag = *is_installer;
                                div()
                                    .id("download-update-btn")
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(t.accent_soft)
                                    .border_1()
                                    .border_color(accent_border)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(accent_hover))
                                    .on_click(move |_, _, cx| {
                                        download_update(url.clone(), installer_flag, cx);
                                    })
                                    .child(
                                        div()
                                            .text_color(t.accent)
                                            .child(gpui_component::Icon::new(IconName::ArrowDown)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(t.accent)
                                            .font_weight(FontWeight::BOLD)
                                            .child("立即更新"),
                                    )
                                    .into_any_element()
                            }
                            UpdateStatus::Downloading(percent) => div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(t.accent_soft)
                                .border_1()
                                .border_color(accent_border)
                                .child(
                                    div()
                                        .text_color(t.accent)
                                        .child(gpui_component::Icon::new(IconName::ArrowDown)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(t.accent)
                                        .font_weight(FontWeight::BOLD)
                                        .child(format!("下载中 {}%", percent)),
                                )
                                .into_any_element(),
                            UpdateStatus::ReadyToRestart {
                                new_exe_path,
                                is_installer,
                            } => {
                                let path_clone = new_exe_path.clone();
                                let installer_flag = *is_installer;
                                div()
                                    .id("install-update-btn")
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(t.accent_soft)
                                    .border_1()
                                    .border_color(accent_border)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(accent_hover))
                                    .on_click(move |_, _, cx| {
                                        apply_update_and_restart(&path_clone, installer_flag, cx);
                                    })
                                    .child(
                                        div()
                                            .text_color(t.accent)
                                            .child(gpui_component::Icon::new(IconName::ArrowRight)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(t.accent)
                                            .font_weight(FontWeight::BOLD)
                                            .child("重启并更新"),
                                    )
                                    .into_any_element()
                            }
                        }),
                ),
        )
}

fn mention_button_label(text: &'static str) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(widget_core::theme::current_panel_palette().text_primary)
        .child(text)
}

fn rarest_status_label(status: &UpdateStatus) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    match status {
        UpdateStatus::Idle | UpdateStatus::Checking | UpdateStatus::Downloading(_) => div()
            .text_sm()
            .text_color(t.text_secondary)
            .child("立即手动检查"),
        UpdateStatus::Available { version, .. } => div()
            .text_sm()
            .text_color(t.accent)
            .child(format!("发现新版本: v{}", version)),
        UpdateStatus::ReadyToRestart { .. } => div()
            .text_sm()
            .text_color(t.accent)
            .child("新版本已准备就绪"),
        UpdateStatus::UpToDate => div()
            .text_sm()
            .text_color(t.text_secondary)
            .child("已是最新版本"),
        UpdateStatus::Error(e) => div()
            .text_sm()
            .text_color(t.danger)
            .child(format!("检查失败: {}", e)),
    }
}

use gpui::prelude::FluentBuilder;
use gpui::*;
use widget_core::{settings_card, settings_row};

use crate::model::StretchlyStats;
use crate::settings_view::{StretchlyLiveStats, StretchlySettingsView};

pub(super) fn stat_chip(label: &str, value: u32, color: Rgba) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.0))
        .child(
            div()
                .text_xs()
                .text_color(t.text_muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(value.to_string()),
        )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_number_input(
    id_prefix: &'static str,
    label: &str,
    unit_desc: &str,
    value: u64,
    multiplier: u64,
    min_display: u64,
    max_display: u64,
    step_display: u64,
    has_border_bottom: bool,
    cx: &mut Context<StretchlySettingsView>,
    on_change: impl Fn(&mut StretchlySettingsView, u64, &mut Context<StretchlySettingsView>) + 'static,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let display_val = value / multiplier;
    let on_minus = std::rc::Rc::new(on_change);
    let on_plus = on_minus.clone();
    let hover_bg = t.bg_hover;

    settings_row(has_border_bottom)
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
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(unit_desc.to_string()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_shrink_0()
                .child(
                    div()
                        .id(SharedString::from(format!("{}-minus", id_prefix)))
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(t.shape.radius_control))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border)
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .child(div().text_sm().text_color(t.text_primary).child("-"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if display_val > min_display {
                                let v = display_val.saturating_sub(step_display).max(min_display);
                                on_minus(this, v * multiplier, cx);
                            }
                        })),
                )
                .child(
                    div()
                        .w(px(40.0))
                        .flex()
                        .justify_center()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.accent)
                        .child(display_val.to_string()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{}-plus", id_prefix)))
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(t.shape.radius_control))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border)
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .child(div().text_sm().text_color(t.text_primary).child("+"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if display_val < max_display {
                                let v = display_val.saturating_add(step_display).min(max_display);
                                on_plus(this, v * multiplier, cx);
                            }
                        })),
                ),
        )
}

pub(super) fn render_toggle(
    id_prefix: &'static str,
    label: &str,
    desc: &str,
    value: bool,
    has_border_bottom: bool,
    cx: &mut Context<StretchlySettingsView>,
    on_change: impl Fn(&mut StretchlySettingsView, bool, &mut Context<StretchlySettingsView>) + 'static,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let on_toggle = std::rc::Rc::new(on_change);

    settings_row(has_border_bottom)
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
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(desc.to_string()),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("{}-toggle", id_prefix)))
                .cursor_pointer()
                .w(px(40.0))
                .h(px(22.0))
                .rounded_full()
                .bg(if value { t.accent } else { t.bg_elevated })
                .border_1()
                .border_color(if value { t.accent } else { t.border })
                .flex()
                .items_center()
                .px(px(2.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_toggle(this, !value, cx);
                }))
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded_full()
                        .bg(if value {
                            t.text_on_accent
                        } else {
                            t.text_secondary
                        })
                        .when(value, |d: gpui::Div| d.ml(px(18.0))),
                ),
        )
}

pub(super) fn render_stats_card(
    stats: &StretchlyStats,
    cx: &mut Context<StretchlySettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let danger_bg = widget_core::theme::with_alpha(t.danger, 0.16);
    settings_card()
        .p(px(16.0))
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .gap(px(20.0))
                        .child(stat_chip("微休", stats.mini_breaks_done, t.accent))
                        .child(stat_chip("长休", stats.long_breaks_done, t.chart[1]))
                        .child(stat_chip("跳过", stats.breaks_skipped, t.danger))
                        .child(stat_chip("推迟", stats.breaks_postponed, t.warning)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.accent)
                                .child(format!("{} 分钟", stats.focus_minutes)),
                        )
                        .child(div().text_xs().text_color(t.text_muted).child("专注时长")),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .pt(px(8.0))
                .border_t_1()
                .border_color(t.border_subtle)
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_muted)
                        .child(if stats.date.is_empty() {
                            "今天".to_string()
                        } else {
                            stats.date.clone()
                        }),
                )
                .child(
                    div()
                        .id("reset-stats-btn")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(t.shape.radius_control))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.bg_elevated)
                        .hover(move |s| s.bg(danger_bg).text_color(t.danger))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child("重置统计")
                        .on_click(cx.listener(|_this, _, _, cx| {
                            cx.set_global(StretchlyLiveStats(StretchlyStats::default()));
                            cx.notify();
                        })),
                ),
        )
}

pub(super) fn render_action_buttons(
    saved_notice: Option<&str>,
    cx: &mut Context<StretchlySettingsView>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);
    let warn_bg = widget_core::theme::with_alpha(t.warning, 0.10);
    let warn_hover = widget_core::theme::with_alpha(t.warning, 0.18);
    let warn_border = widget_core::theme::with_alpha(t.warning, 0.45);

    div()
        .pt(px(12.0))
        .border_t_1()
        .border_color(t.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_xs()
                .text_color(t.success)
                .child(saved_notice.unwrap_or("").to_string()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .id("stretchly-apply-now-btn")
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(px(t.shape.radius_control))
                        .border_1()
                        .border_color(warn_border)
                        .bg(warn_bg)
                        .hover(move |s| s.bg(warn_hover))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save(cx, "已保存并重置计时器");
                            cx.set_global(crate::StretchlyApplyNow(true));
                            cx.refresh_windows();
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.warning)
                                .child("立即生效（重置计时器）"),
                        ),
                )
                .child(
                    div()
                        .id("stretchly-save-btn")
                        .px(px(18.0))
                        .py(px(8.0))
                        .rounded(px(t.shape.radius_control))
                        .bg(t.accent)
                        .hover(move |s| s.bg(accent_hover))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save(cx, "配置已保存");
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_on_accent)
                                .child("保存配置"),
                        ),
                ),
        )
}

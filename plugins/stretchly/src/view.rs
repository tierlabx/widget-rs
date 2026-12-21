use gpui::prelude::FluentBuilder;
use gpui::*;
use std::time::Instant;

use crate::details::render_details_card;
use crate::model::{BreakState, StretchlyConfig, StretchlyModel};
use crate::timer::spawn_stretchly_timer;
use crate::view_controls::{
    extract_win32_hwnd, render_pill_controls, trigger_warning_notification, update_window_height,
};
use widget_core::AppConfig;

pub struct StretchlyWidget {
    was_working: bool,
    prev_warning: bool,
    model: StretchlyModel,
    break_started_at: Option<Instant>,
    cached_hwnd: isize,
    show_details: bool,
    collapsed_phys_h: Option<i32>,
    config_dirty: bool,
    _config_sub: gpui::Subscription,
    _timer: gpui::Task<()>,
}

impl StretchlyWidget {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = cx
            .try_global::<AppConfig>()
            .and_then(|cfg| cfg.get_plugin_data::<StretchlyConfig>("stretchly_widget"));

        let model = StretchlyModel::new(config);
        let config_sub = cx.observe_global::<AppConfig>(|this, _| {
            this.config_dirty = true;
        });
        let this = cx.weak_entity();
        let _timer = spawn_stretchly_timer(this, cx);

        Self {
            was_working: true,
            prev_warning: false,
            model,
            break_started_at: None,
            cached_hwnd: 0,
            show_details: false,
            collapsed_phys_h: None,
            config_dirty: false,
            _config_sub: config_sub,
            _timer,
        }
    }

    pub fn take_config_dirty(&mut self) -> bool {
        std::mem::replace(&mut self.config_dirty, false)
    }

    pub fn model(&self) -> &StretchlyModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut StretchlyModel {
        &mut self.model
    }

    pub fn was_working(&self) -> bool {
        self.was_working
    }

    pub fn set_was_working(&mut self, val: bool) {
        self.was_working = val;
    }

    pub fn break_started_at(&self) -> Option<Instant> {
        self.break_started_at
    }

    pub fn set_break_started_at(&mut self, val: Option<Instant>) {
        self.break_started_at = val;
    }

    pub fn cached_hwnd(&self) -> isize {
        self.cached_hwnd
    }

    pub(crate) fn toggle_show_details(&mut self, window: &Window) {
        self.show_details = !self.show_details;
        let hwnd = {
            let h = extract_win32_hwnd(window);
            if h != 0 {
                h
            } else {
                self.cached_hwnd
            }
        };
        update_window_height(hwnd, self.show_details, &mut self.collapsed_phys_h);
    }
}

impl widget_core::WidgetContent for StretchlyWidget {
    fn plugin_id(&self) -> &'static str {
        "stretchly_widget"
    }

    fn drag_label(&self) -> &'static str {
        "拖拽移动"
    }

    fn show_drag_handle(&self) -> bool {
        !self.model.is_on_break()
    }
}

impl Render for StretchlyWidget {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hwnd = extract_win32_hwnd(window);
        if hwnd != 0 {
            self.cached_hwnd = hwnd;
        }

        let is_on_break = self.model.is_on_break();
        let remaining = self.model.time_remaining();
        let progress = self.model.progress();
        let is_warning = self.model.is_warning();
        let is_paused = self.model.is_paused;
        let mini_taken = self.model.mini_breaks_taken;
        let mini_total = self.model.mini_breaks_in_cycle();

        let stats_mini = self.model.stats.mini_breaks_done;
        let stats_long = self.model.stats.long_breaks_done;
        let stats_skip = self.model.stats.breaks_skipped;
        let stats_focus = self.model.stats.focus_minutes;

        let allow_skip = self.model.config.allow_skip;
        let allow_postpone = self.model.config.allow_postpone;

        if is_warning && !self.prev_warning {
            trigger_warning_notification(hwnd);
        }
        self.prev_warning = is_warning;

        let rem_mins = remaining.as_secs() / 60;
        let rem_secs = remaining.as_secs() % 60;
        let time_str = if is_on_break {
            format!("{:02}:{:02}", rem_mins, rem_secs)
        } else if rem_mins >= 1 {
            format!("约 {} 分钟", rem_mins + if rem_secs >= 30 { 1 } else { 0 })
        } else {
            format!("{} 秒", rem_secs)
        };

        let (dot_color, progress_color, status_label) = if is_paused {
            (rgb(0xf0b44a), rgb(0xf0b44a), "已暂停")
        } else if is_warning {
            (rgb(0xf0b44a), rgb(0xf0b44a), "即将休息")
        } else if is_on_break {
            if matches!(self.model.state, BreakState::MiniBreak) {
                (rgb(0x56ccf2), rgb(0x56ccf2), "微休息中")
            } else {
                (rgb(0xb392f8), rgb(0xb392f8), "长休息中")
            }
        } else {
            (rgb(0x3ed69a), rgb(0x3ed69a), "专注中")
        };

        let show_details = self.show_details;
        let dots: Vec<bool> = (0..mini_total).map(|i| i < mini_taken).collect();

        let t = widget_core::theme::active_theme(cx).widget;
        let is_pure_transparent = t.is_pure_transparent();

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .bg(t.bg_base)
            .text_color(t.text_primary)
            .rounded(px(t.shape.radius_widget))
            .when(!is_pure_transparent, |d| {
                d.border_1().border_color(t.border)
            })
            .overflow_hidden()
            .when(!is_pure_transparent, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(1.0))
                        .bg(t.border_subtle),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(13.0))
                    .py(px(11.0))
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .w(px(8.0))
                                            .h(px(8.0))
                                            .rounded_full()
                                            .bg(dot_color)
                                            .flex_shrink_0(),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xf5f8fc))
                                            .child(status_label),
                                    )
                                    .when(!is_warning && !is_paused && mini_total > 1, |d| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(3.5))
                                                .ml(px(2.0))
                                                .children(dots.iter().map(|&done| {
                                                    div().w(px(4.5)).h(px(4.5)).rounded_full().bg(
                                                        if done {
                                                            rgb(0x3ed69a)
                                                        } else {
                                                            rgba(0xd6e2f22e)
                                                        },
                                                    )
                                                })),
                                        )
                                    }),
                            )
                            .child(render_pill_controls(
                                time_str,
                                is_warning,
                                is_paused,
                                is_on_break,
                                allow_postpone,
                                allow_skip,
                                show_details,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded_full()
                            .bg(rgba(0x03070f8f))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(progress_color)
                                    .w(relative(progress)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_between()
                            .items_center()
                            .pt(px(2.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(0xe2ecf8cc))
                                    .child(format!(
                                        "微休 {} · 长休 {} · 跳过 {}",
                                        stats_mini, stats_long, stats_skip
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(0xe2ecf8cc))
                                    .child(format!("专注 {} 分钟", stats_focus)),
                            ),
                    )
                    .when(show_details, |container| {
                        container.child(render_details_card(
                            mini_taken, mini_total, dot_color, is_warning, is_paused,
                        ))
                    }),
            )
    }
}

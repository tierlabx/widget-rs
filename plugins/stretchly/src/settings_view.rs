use crate::model::{StretchlyConfig, StretchlyStats};
use crate::settings_widgets::{
    render_action_buttons, render_number_input, render_stats_card, render_toggle, section_header,
};
use gpui::*;
use widget_core::AppConfig;

/// 设置页读取统计数据所用的全局信号
#[derive(Clone)]
pub struct StretchlyLiveStats(pub StretchlyStats);
impl Global for StretchlyLiveStats {}

pub struct StretchlySettingsView {
    pub config: StretchlyConfig,
    stats: StretchlyStats,
}

impl StretchlySettingsView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = cx
            .try_global::<AppConfig>()
            .and_then(|cfg| cfg.get_plugin_data::<StretchlyConfig>("stretchly_widget"))
            .unwrap_or_default();
        let stats = cx
            .try_global::<StretchlyLiveStats>()
            .map(|s| s.0.clone())
            .unwrap_or_default();
        Self { config, stats }
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        cx.update_global::<AppConfig, _>(|cfg, _| {
            cfg.set_plugin_data("stretchly_widget", &self.config);
        });
        widget_core::save_config_now(cx);
    }
}

impl Render for StretchlySettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mini_break_interval = self.config.mini_break_interval;
        let mini_break_duration = self.config.mini_break_duration;
        let long_break_interval = self.config.long_break_interval;
        let long_break_duration = self.config.long_break_duration;
        let warning_seconds = self.config.warning_seconds;
        let skip_delay_seconds = self.config.skip_delay_seconds;
        let postpone_minutes = self.config.postpone_minutes;
        let allow_skip = self.config.allow_skip;
        let allow_postpone = self.config.allow_postpone;

        if let Some(live) = cx.try_global::<StretchlyLiveStats>() {
            self.stats = live.0.clone();
        }
        let stats = self.stats.clone();

        let content = div()
            .flex()
            .flex_col()
            .p(px(16.0))
            .gap(px(6.0))
            .child(section_header("今日统计"))
            .child(render_stats_card(&stats, cx))
            .child(section_header("工作节奏"))
            .child(render_number_input(
                "mini-int",
                "微休间隔",
                "分钟",
                mini_break_interval,
                60,
                1,
                60,
                1,
                cx,
                |this, val, cx| {
                    this.config.mini_break_interval = val;
                    cx.notify();
                },
            ))
            .child(render_number_input(
                "mini-dur",
                "微休时长",
                "秒",
                mini_break_duration,
                1,
                5,
                120,
                5,
                cx,
                |this, val, cx| {
                    this.config.mini_break_duration = val;
                    cx.notify();
                },
            ))
            .child(render_number_input(
                "long-int",
                "长休间隔",
                "分钟",
                long_break_interval,
                60,
                10,
                240,
                10,
                cx,
                |this, val, cx| {
                    this.config.long_break_interval = val;
                    cx.notify();
                },
            ))
            .child(render_number_input(
                "long-dur",
                "长休时长",
                "分钟",
                long_break_duration,
                60,
                1,
                60,
                1,
                cx,
                |this, val, cx| {
                    this.config.long_break_duration = val;
                    cx.notify();
                },
            ))
            .child(section_header("交互行为"))
            .child(render_number_input(
                "warning",
                "预警时间",
                "秒（休息前多少秒显示预警）",
                warning_seconds,
                1,
                0,
                120,
                10,
                cx,
                |this, val, cx| {
                    this.config.warning_seconds = val;
                    cx.notify();
                },
            ))
            .child(render_number_input(
                "skip-delay",
                "跳过保护",
                "秒（休息开始后多少秒内禁止跳过）",
                skip_delay_seconds,
                1,
                0,
                30,
                1,
                cx,
                |this, val, cx| {
                    this.config.skip_delay_seconds = val;
                    cx.notify();
                },
            ))
            .child(render_number_input(
                "postpone",
                "推迟时长",
                "分钟（点击推迟后延后多久）",
                postpone_minutes,
                1,
                1,
                30,
                1,
                cx,
                |this, val, cx| {
                    this.config.postpone_minutes = val;
                    cx.notify();
                },
            ))
            .child(render_toggle(
                "allow-skip",
                "允许跳过",
                "是否允许手动跳过当前休息",
                allow_skip,
                cx,
                |this, val, cx| {
                    this.config.allow_skip = val;
                    cx.notify();
                },
            ))
            .child(render_toggle(
                "allow-postpone",
                "允许推迟",
                "是否允许推迟即将到来的休息",
                allow_postpone,
                cx,
                |this, val, cx| {
                    this.config.allow_postpone = val;
                    cx.notify();
                },
            ))
            .child(render_action_buttons(cx));

        widget_core::render_settings_shell("休息提醒 - 设置", content)
    }
}

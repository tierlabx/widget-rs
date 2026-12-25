use gpui::*;
use widget_core::settings_page_header;

use crate::model::{ReminderRule, TodoData, TodoModel};
use crate::settings::preset_editor::{render_add_card, render_preset_list};

/// 待办事项插件内嵌设置视图（渲染于控制面板「设置 → 小组件」）
pub struct TodoSettingsView {
    pub data: TodoData,
    pub new_preset_type: usize, // 0: 相对时间(分钟后), 1: 每日定时, 2: 间隔催办
    pub new_relative_mins: u32,
    pub new_daily_hour: u32,
    pub new_daily_min: u32,
    pub new_interval_mins: u32,
    pub saved_notice: Option<String>,
}

impl TodoSettingsView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data = TodoModel::load(cx);
        Self {
            data,
            new_preset_type: 0,
            new_relative_mins: 15,
            new_daily_hour: 9,
            new_daily_min: 0,
            new_interval_mins: 25,
            saved_notice: None,
        }
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        TodoModel::save(&self.data, cx);
        cx.set_global(crate::TodoDataReloadTrigger(true));
        self.saved_notice = Some("配置已保存并生效".to_string());
        cx.notify();
        cx.refresh_windows();
    }

    pub fn add_current_preset(&mut self, cx: &mut Context<Self>) {
        let (label, rule) = match self.new_preset_type {
            0 => {
                let mins = self.new_relative_mins.max(1);
                (
                    format!("{mins}分钟后"),
                    ReminderRule::Once {
                        target_time_secs: mins as u64 * 60,
                    },
                )
            }
            1 => {
                let h = self.new_daily_hour % 24;
                let m = self.new_daily_min % 60;
                (
                    format!("每天 {:02}:{:02}", h, m),
                    ReminderRule::Daily {
                        minute_of_day: h * 60 + m,
                    },
                )
            }
            _ => {
                let mins = self.new_interval_mins.max(5);
                (
                    format!("每{mins}分催办"),
                    ReminderRule::Interval {
                        interval_mins: mins,
                    },
                )
            }
        };

        self.data.add_preset(label, rule);
        self.save(cx);
    }
}

impl Render for TodoSettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = widget_core::theme::active_theme(cx).panel;
        let accent_hover = widget_core::theme::with_alpha(t.accent, 0.86);
        let notice = self.saved_notice.clone().unwrap_or_default();

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(16.0))
            .child(settings_page_header(
                "待办事项",
                "管理提醒预设规则并测试系统通知通道",
            ))
            .child(render_preset_list(self, cx))
            .child(render_add_card(self, cx))
            .child(
                div()
                    .pt(px(12.0))
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(div().text_xs().text_color(t.success).child(notice))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("todo-test-notification-btn")
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .rounded(px(t.shape.radius_control))
                                    .border_1()
                                    .border_color(t.border)
                                    .bg(t.bg_elevated)
                                    .hover({
                                        let h = t.bg_hover;
                                        move |s| s.bg(h)
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        crate::notification::send_todo_notification(
                                            "待办事项提醒测试",
                                            "这是一条测试提醒通知，系统通知通道工作正常！",
                                        );
                                        this.saved_notice =
                                            Some("已发送测试通知，请注意系统弹窗".to_string());
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text_primary)
                                            .child("发送测试通知"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("todo-save-btn")
                                    .px(px(18.0))
                                    .py(px(8.0))
                                    .rounded(px(t.shape.radius_control))
                                    .bg(t.accent)
                                    .hover(move |s| s.bg(accent_hover))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save(cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_on_accent)
                                            .child("保存配置"),
                                    ),
                            ),
                    ),
            )
    }
}

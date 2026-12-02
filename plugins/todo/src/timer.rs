use gpui::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::model::{ReminderRule, TodoModel};
use crate::view::TodoWidget;

pub fn get_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn get_now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

pub fn get_local_datetime() -> (u8, u8, u32) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;

        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        // SYSTEMTIME.wDayOfWeek: 0=周日..6=周六 → 转换为 1=周一..7=周日
        let weekday = if st.wDayOfWeek == 0 {
            7
        } else {
            st.wDayOfWeek as u8
        };
        let day_of_month = st.wDay as u8;
        let minute_of_day = st.wHour as u32 * 60 + st.wMinute as u32;
        (weekday, day_of_month, minute_of_day)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let secs = get_now_secs();
        let days = secs / 86400;
        // 1970-01-01 为周四 (4)
        let weekday = ((days + 3) % 7 + 1) as u8;
        let minute_of_day = ((secs % 86400) / 60) as u32;
        (weekday, 1, minute_of_day)
    }
}

pub fn get_simple_time_str() -> String {
    let (_, _, minute_of_day) = get_local_datetime();
    let hours = minute_of_day / 60;
    let mins = minute_of_day % 60;
    format!("{:02}:{:02}", hours, mins)
}

/// 启动待办事项智能定时提醒检查后台任务
pub fn spawn_todo_timer(
    this_weak: WeakEntity<TodoWidget>,
    cx: &mut Context<TodoWidget>,
) -> gpui::Task<()> {
    let app_cx: &mut App = cx;
    app_cx.spawn(async move |async_cx| {
        let mut sleep_secs = 2u64;
        loop {
            async_cx
                .background_executor()
                .timer(Duration::from_secs(sleep_secs))
                .await;

            let mut next_sleep_secs = 15u64;
            let is_active = async_cx.update(|cx| {
                this_weak
                    .update(cx, |this, cx| {
                        let now = get_now_secs();
                        let (curr_weekday, curr_day, curr_minute_of_day) = get_local_datetime();

                        let mut needs_save = false;
                        let mut has_active_reminder = false;
                        let mut pending_notices: Vec<(String, String)> = Vec::new();

                        for item in &mut this.data_mut().items {
                            if item.done {
                                continue;
                            }
                            if let Some(rule) = &item.reminder {
                                has_active_reminder = true;
                                let should_remind = match rule {
                                    ReminderRule::Once { target_time_secs } => {
                                        now >= *target_time_secs && item.last_reminded_at.is_none()
                                    }
                                    ReminderRule::Daily { minute_of_day } => {
                                        curr_minute_of_day == *minute_of_day
                                            && item
                                                .last_reminded_at
                                                .map(|t| now.saturating_sub(t) > 60)
                                                .unwrap_or(true)
                                    }
                                    ReminderRule::Weekly {
                                        weekday,
                                        minute_of_day,
                                    } => {
                                        curr_weekday == *weekday
                                            && curr_minute_of_day == *minute_of_day
                                            && item
                                                .last_reminded_at
                                                .map(|t| now.saturating_sub(t) > 60)
                                                .unwrap_or(true)
                                    }
                                    ReminderRule::Monthly {
                                        day_of_month,
                                        minute_of_day,
                                    } => {
                                        curr_day == *day_of_month
                                            && curr_minute_of_day == *minute_of_day
                                            && item
                                                .last_reminded_at
                                                .map(|t| now.saturating_sub(t) > 60)
                                                .unwrap_or(true)
                                    }
                                    ReminderRule::Interval { interval_mins } => item
                                        .last_reminded_at
                                        .map(|t| {
                                            now.saturating_sub(t) >= (*interval_mins as u64 * 60)
                                        })
                                        .unwrap_or(true),
                                };

                                if should_remind {
                                    item.last_reminded_at = Some(now);
                                    needs_save = true;
                                    pending_notices.push((item.tag_id.clone(), item.text.clone()));
                                }
                            }
                        }

                        if has_active_reminder {
                            next_sleep_secs = 2;
                        }

                        if !pending_notices.is_empty() {
                            let tags = &this.data().tags;
                            for (tag_id, body) in pending_notices {
                                let tag_name = tags
                                    .iter()
                                    .find(|t| t.id == tag_id)
                                    .map(|t| t.name.as_str());
                                let title = if let Some(tag) = tag_name {
                                    format!("待办事项提醒 · {tag}")
                                } else {
                                    "待办事项提醒".to_string()
                                };
                                crate::notification::send_todo_notification(&title, &body);
                            }
                        }

                        if needs_save {
                            TodoModel::save(this.data(), cx);
                            cx.notify();
                        }
                    })
                    .is_ok()
            });

            if !is_active {
                break;
            }
            sleep_secs = next_sleep_secs;
        }
    })
}

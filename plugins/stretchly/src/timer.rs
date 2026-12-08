use gpui::*;
use std::time::{Duration, Instant};

use crate::model::{BreakState, StretchlyConfig};
use crate::overlay::BreakOverlay;
use crate::tips::current_tip;
use crate::view::StretchlyWidget;
use widget_core::AppConfig;

/// 启动 Stretchly 智能自适应心跳后台任务
///
/// - 休息中 / 预警中 / 最后 10 秒：100ms 刷新率，保证动画与进度条丝滑
/// - 专注距休息 10~60 秒：500ms
/// - 正常专注工作期（> 60 秒）：降频至 1000ms，暂停期降频至 2000ms，减少主线程唤醒
pub fn spawn_stretchly_timer(
    this: WeakEntity<StretchlyWidget>,
    cx: &mut Context<StretchlyWidget>,
) -> gpui::Task<()> {
    let app_cx: &mut App = cx;
    app_cx.spawn(async move |async_cx| {
        let mut last_remaining_secs = u64::MAX;
        let mut last_progress_bucket = 0u32;
        let mut last_state = BreakState::Working;
        let mut last_paused = false;
        let mut last_stats: Option<crate::model::StretchlyStats> = None;
        let mut last_snapshot: Option<crate::StretchlyBreakSnapshot> = None;
        let mut interval_ms = 500u64;

        loop {
            async_cx
                .background_executor()
                .timer(Duration::from_millis(interval_ms))
                .await;

            let (is_active, next_interval_ms, break_ended) = async_cx.update(|cx| {
                let mut next_ms = 1000u64;
                let mut ended_break = false;
                let ok = this
                    .update(cx, |this, cx| {
                        // 1. 处理 BreakOverlay 按钮回调请求
                        if let Some(req) = cx
                            .try_global::<crate::StretchlyOverlayRequest>()
                            .and_then(|r| r.0.clone())
                        {
                            cx.set_global(crate::StretchlyOverlayRequest(None));
                            match req {
                                crate::StretchlyOverlayAction::Skip => this.model_mut().skip(),
                                crate::StretchlyOverlayAction::Postpone => {
                                    this.model_mut().skip_and_postpone()
                                }
                            }
                        }

                        // 2. 仅在配置发生变更或显式点击“立即应用”时反序列化 StretchlyConfig
                        let apply_now = cx
                            .try_global::<crate::StretchlyApplyNow>()
                            .is_some_and(|s| s.0);
                        let config_dirty = this.take_config_dirty();
                        if config_dirty || apply_now {
                            if let Some(cfg) = cx.try_global::<AppConfig>() {
                                if let Some(new_cfg) =
                                    cfg.get_plugin_data::<StretchlyConfig>("stretchly_widget")
                                {
                                    if apply_now {
                                        this.model_mut().apply_config_now(new_cfg);
                                        cx.set_global(crate::StretchlyApplyNow(false));
                                    } else if new_cfg != this.model().config {
                                        this.model_mut().queue_config_update(new_cfg);
                                    }
                                }
                            }
                        }

                        this.model_mut().tick();
                        if last_stats.as_ref() != Some(&this.model().stats) {
                            let stats_clone = this.model().stats.clone();
                            last_stats = Some(stats_clone.clone());
                            cx.set_global(crate::StretchlyLiveStats(stats_clone));
                        }

                        // 3. 仅在快照内容实质变化时发布休息快照，避免 10Hz 无意义重绘
                        if this.model().is_on_break() {
                            let remaining = this.model().time_remaining();
                            let rem_mins = remaining.as_secs() / 60;
                            let rem_secs = remaining.as_secs() % 60;
                            let time_str = format!("{:02}:{:02}", rem_mins, rem_secs);
                            let skip_delay = this.model().config.skip_delay_seconds;
                            let break_elapsed_secs = this
                                .break_started_at()
                                .map(|t| t.elapsed().as_secs())
                                .unwrap_or(0);
                            let skip_available = break_elapsed_secs >= skip_delay;
                            let skip_countdown = skip_delay.saturating_sub(break_elapsed_secs);
                            let (is_mini, break_label, break_duration_label) =
                                match this.model().state {
                                    BreakState::MiniBreak => (
                                        true,
                                        "微休",
                                        format!("{} 秒", this.model().config.mini_break_duration),
                                    ),
                                    BreakState::LongBreak => (
                                        false,
                                        "长休",
                                        format!(
                                            "{} 分钟",
                                            this.model().config.long_break_duration / 60
                                        ),
                                    ),
                                    BreakState::Working => (true, "", String::new()),
                                };
                            let quantized_progress =
                                ((this.model().progress() * 200.0).round() / 200.0).clamp(0.0, 1.0);
                            let snapshot = crate::StretchlyBreakSnapshot {
                                state: this.model().state,
                                time_str,
                                progress: quantized_progress,
                                break_label,
                                break_duration_label,
                                is_mini,
                                skip_available,
                                skip_label: if skip_available {
                                    "结束休息".to_string()
                                } else {
                                    format!("结束休息 ({}s)", skip_countdown)
                                },
                                postpone_mins: this.model().config.postpone_minutes,
                                tip: current_tip().to_string(),
                                allow_skip: this.model().config.allow_skip,
                                allow_postpone: this.model().config.allow_postpone,
                            };
                            if last_snapshot.as_ref() != Some(&snapshot) {
                                last_snapshot = Some(snapshot.clone());
                                cx.set_global(snapshot);
                            }
                        } else if last_snapshot.is_some() {
                            last_snapshot = None;
                        }

                        // 4. 状态切换与遮罩管理（遵循核心窗口规范，绝不误用 HWND_BOTTOM）
                        let is_on_break = this.model().is_on_break();
                        if this.was_working() != !is_on_break {
                            this.set_was_working(!is_on_break);
                            let hwnd = this.cached_hwnd();
                            let user_always_on_top = cx
                                .try_global::<AppConfig>()
                                .and_then(|c| c.plugins.get("stretchly_widget"))
                                .is_some_and(|p| p.always_on_top);
                            if is_on_break {
                                cx.set_global(crate::StretchlyBreakActive(true));
                                this.set_break_started_at(Some(Instant::now()));
                                if hwnd != 0 && user_always_on_top {
                                    widget_core::set_window_always_on_top(hwnd, false);
                                }
                                for m in widget_core::enumerate_monitors() {
                                    let x = m.rc_monitor.left;
                                    let y = m.rc_monitor.top;
                                    let w = m.rc_monitor.width();
                                    let h = m.rc_monitor.height();
                                    let is_primary = m.is_primary;
                                    let _ = cx.open_window(
                                        WindowOptions {
                                            titlebar: None,
                                            window_background:
                                                WindowBackgroundAppearance::Transparent,
                                            kind: WindowKind::PopUp,
                                            is_resizable: false,
                                            window_bounds: Some(WindowBounds::Windowed(
                                                Bounds::new(
                                                    Point::new(px(x as f32), px(y as f32)),
                                                    size(px(w as f32), px(h as f32)),
                                                ),
                                            )),
                                            ..Default::default()
                                        },
                                        move |window, cx| {
                                            let overlay = cx.new(|cx| {
                                                let sub1 = cx
                                                .observe_global::<crate::StretchlyBreakSnapshot>(
                                                    |_, cx| cx.notify(),
                                                );
                                                let sub2 = cx
                                                    .observe_global::<crate::StretchlyBreakActive>(
                                                        |_, cx| cx.notify(),
                                                    );
                                                BreakOverlay::new(
                                                    is_primary,
                                                    (x, y, w, h),
                                                    vec![sub1, sub2],
                                                )
                                            });
                                            cx.new(|cx| {
                                                gpui_component::Root::new(overlay, window, cx)
                                            })
                                        },
                                    );
                                }
                            } else {
                                cx.set_global(crate::StretchlyBreakActive(false));
                                this.set_break_started_at(None);
                                if hwnd != 0 && user_always_on_top {
                                    widget_core::set_window_always_on_top(hwnd, true);
                                }
                                ended_break = true;
                            }
                        }

                        // 5. 智能重绘触发：仅在数据实质变化时通知 GPUI
                        let curr_rem_secs = this.model().time_remaining().as_secs();
                        let curr_progress_bucket = (this.model().progress() * 200.0) as u32;
                        let curr_state = this.model().state;
                        let curr_paused = this.model().is_paused;

                        if curr_rem_secs != last_remaining_secs
                            || curr_progress_bucket != last_progress_bucket
                            || curr_state != last_state
                            || curr_paused != last_paused
                        {
                            last_remaining_secs = curr_rem_secs;
                            last_progress_bucket = curr_progress_bucket;
                            last_state = curr_state;
                            last_paused = curr_paused;
                            cx.notify();
                        }

                        // 6. 同次唤醒直接计算下次轮询间隔，消除每轮两次 async_cx.update 往返
                        next_ms = if is_on_break || this.model().is_warning() || curr_rem_secs <= 10
                        {
                            100
                        } else if curr_paused {
                            2000
                        } else if curr_rem_secs > 60 {
                            1000
                        } else {
                            500
                        };
                    })
                    .is_ok();
                (ok, next_ms, ended_break)
            });

            if !is_active {
                break;
            }
            interval_ms = next_interval_ms;

            if break_ended {
                async_cx
                    .background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                widget_core::trim_process_memory();
            }
        }
    })
}

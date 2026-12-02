use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{Icon, IconName};

use crate::view::StretchlyWidget;

/// 展开/折叠健康建议时，根据内容动态自适应调节窗口高度
pub(super) fn update_window_height(hwnd: isize, show_details: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS,
        };
        use windows_sys::Win32::Graphics::Gdi::{
            InvalidateRect, RedrawWindow, RDW_ALLCHILDREN, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW,
        };
        use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
        };

        let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let target_log_h = if show_details { 172.0 } else { 78.0 };
        let target_phys_h = (target_log_h * scale).round() as i32;

        let mut rect: RECT = std::mem::zeroed();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut rect as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        );
        let phys_w = if hr == 0 || GetWindowRect(hwnd, &mut rect) != 0 {
            rect.right - rect.left
        } else {
            (280.0 * scale).round() as i32
        };

        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            phys_w,
            target_phys_h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        InvalidateRect(hwnd, std::ptr::null(), 1);
        RedrawWindow(
            hwnd,
            std::ptr::null(),
            std::ptr::null_mut(),
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN,
        );
    }
}

/// 预警通知：闪烁任务栏提醒用户即将休息
pub(super) fn trigger_warning_notification(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FlashWindowEx, FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY,
        };
        let fi = FLASHWINFO {
            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
            hwnd: hwnd as _,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 4,
            dwTimeout: 0,
        };
        FlashWindowEx(&fi);
    }
}

/// 渲染紧凑药丸右上角操作按钮组（时间、暂停、推迟/休息、展开细节）
#[allow(clippy::too_many_arguments)]
pub(super) fn render_pill_controls(
    time_str: String,
    is_warning: bool,
    is_paused: bool,
    is_on_break: bool,
    allow_postpone: bool,
    allow_skip: bool,
    show_details: bool,
    cx: &mut Context<StretchlyWidget>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .text_xs()
                .text_color(if is_warning {
                    rgb(0xfb923c)
                } else {
                    rgba(0xffffffaa)
                })
                .font_weight(FontWeight::MEDIUM)
                .child(time_str),
        )
        .child(
            div()
                .px(px(6.0))
                .py(px(2.5))
                .rounded(px(4.0))
                .bg(rgba(0xffffff10))
                .hover(|s| s.bg(rgba(0xffffff20)))
                .cursor_pointer()
                .text_xs()
                .text_color(rgb(0xf1f5f9))
                .id("pause-btn")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.model_mut().toggle_pause();
                    cx.notify();
                }))
                .child(if is_paused { "继续" } else { "暂停" }),
        )
        .when(is_warning && allow_postpone, |d| {
            d.child(
                div()
                    .px(px(6.0))
                    .py(px(2.5))
                    .rounded(px(4.0))
                    .bg(rgba(0xfb923c25))
                    .hover(|s| s.bg(rgba(0xfb923c40)))
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xfb923c))
                    .id("postpone-warning-btn")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.model_mut().postpone();
                        cx.notify();
                    }))
                    .child("推迟"),
            )
        })
        .when(
            !is_warning && !is_paused && !is_on_break && allow_skip,
            |d| {
                d.child(
                    div()
                        .px(px(6.0))
                        .py(px(2.5))
                        .rounded(px(4.0))
                        .bg(rgba(0x38bdf818))
                        .hover(|s| s.bg(rgba(0x38bdf830)))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(rgb(0x38bdf8))
                        .id("break-now-btn")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.model_mut().skip();
                            cx.notify();
                        }))
                        .child("休息"),
                )
            },
        )
        .child(
            div()
                .w(px(24.0))
                .h(px(22.0))
                .flex()
                .justify_center()
                .items_center()
                .rounded(px(4.0))
                .cursor_pointer()
                .text_color(rgba(0xffffffaa))
                .hover(|s| s.bg(rgba(0xffffff20)).text_color(rgb(0xffffff)))
                .id("stretchly-expand-btn")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.toggle_show_details(window);
                    cx.notify();
                    cx.refresh_windows();
                }))
                .child(
                    Icon::new(if show_details {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .size(px(12.0)),
                ),
        )
}

/// 从 GPUI Window 提取 Win32 HWND（无则返回 0）
pub(super) fn extract_win32_hwnd(window: &Window) -> isize {
    raw_window_handle::HasWindowHandle::window_handle(window)
        .ok()
        .and_then(|h| {
            if let raw_window_handle::RawWindowHandle::Win32(h) = h.as_raw() {
                Some(h.hwnd.get())
            } else {
                None
            }
        })
        .unwrap_or(0)
}

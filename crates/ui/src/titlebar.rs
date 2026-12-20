use gpui::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IsZoomed, SetForegroundWindow, ShowWindow, SW_HIDE,
};

pub fn render_titlebar(
    _window: &mut Window,
    cx: &mut Context<crate::main_window::MainWindow>,
    is_maximized: bool,
) -> impl IntoElement {
    let is_max = is_maximized;
    let t = widget_core::theme::active_theme(cx).panel;
    let hover_bg = t.bg_hover;
    div()
        .flex()
        .justify_between()
        .items_center()
        .w_full()
        .h(px(46.0))
        .bg(t.bg_sidebar)
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .h_full()
                .id("titlebar-drag")
                .on_mouse_down(MouseButton::Left, |_, win, _| {
                    if let Ok(h) = win.window_handle() {
                        if let RawWindowHandle::Win32(h) = h.as_raw() {
                            unsafe {
                                windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                    h.hwnd.get() as _,
                                    windows_sys::Win32::UI::WindowsAndMessaging::WM_NCLBUTTONDOWN,
                                    windows_sys::Win32::UI::WindowsAndMessaging::HTCAPTION as usize,
                                    0,
                                );
                            }
                        }
                    }
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .ml(px(16.0))
                        .child(img("logos/icon.png").w(px(20.0)).h(px(20.0)))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_secondary)
                                .child("Widget-RS"),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .h_full()
                .gap(px(2.0))
                .pr(px(16.0))
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(6.0))
                        .flex()
                        .justify_center()
                        .items_center()
                        .id("min-btn")
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(|_, win, _| {
                            win.minimize_window();
                        })
                        .child(
                            div().text_color(t.text_secondary).child(
                                gpui_component::Icon::new(gpui_component::IconName::Minus),
                            ),
                        ),
                )
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(6.0))
                        .flex()
                        .justify_center()
                        .items_center()
                        .id("max-btn")
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(move |_, win, cx| {
                            let main_win_handle = gpui::Window::window_handle(win);
                            let mut hwnd_opt = None;
                            if let Ok(h) = win.window_handle() {
                                if let RawWindowHandle::Win32(h) = h.as_raw() {
                                    unsafe {
                                        let hwnd = h.hwnd.get();
                                        let hwnd_ptr = hwnd as windows_sys::Win32::Foundation::HWND;
                                        hwnd_opt = Some(hwnd);
                                        if IsZoomed(hwnd_ptr) != 0 {
                                            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                                hwnd_ptr,
                                                windows_sys::Win32::UI::WindowsAndMessaging::WM_SYSCOMMAND,
                                                windows_sys::Win32::UI::WindowsAndMessaging::SC_RESTORE
                                                    as usize,
                                                0,
                                            );
                                        } else {
                                            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                                hwnd_ptr,
                                                windows_sys::Win32::UI::WindowsAndMessaging::WM_SYSCOMMAND,
                                                windows_sys::Win32::UI::WindowsAndMessaging::SC_MAXIMIZE
                                                    as usize,
                                                0,
                                            );
                                        }
                                    }
                                }
                            }
                            let app_cx: &mut gpui::App = cx;
                            app_cx
                                .spawn(async move |async_cx| {
                                    for delay_ms in [80u64, 120u64] {
                                        async_cx
                                            .background_executor()
                                            .timer(std::time::Duration::from_millis(delay_ms))
                                            .await;
                                        async_cx.update(|cx| {
                                            let _ = main_win_handle.update(cx, |_, win, _| {
                                                win.refresh();
                                            });
                                        });
                                    }
                                    if let Some(hwnd) = hwnd_opt {
                                        unsafe {
                                            SetForegroundWindow(hwnd as _);
                                        }
                                    }
                                })
                                .detach();
                        })
                        .child(
                            div().text_color(t.text_secondary).child(gpui_component::Icon::new(
                                if is_max {
                                    gpui_component::IconName::Minimize
                                } else {
                                    gpui_component::IconName::Maximize
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(6.0))
                        .flex()
                        .justify_center()
                        .items_center()
                        .id("close-btn")
                        .hover(|s| s.bg(rgb(0xe81123)).text_color(rgb(0xffffff)))
                        .on_click(|_, win, cx| {
                            if let Ok(h) = win.window_handle() {
                                if let RawWindowHandle::Win32(h) = h.as_raw() {
                                    unsafe {
                                        ShowWindow(h.hwnd.get() as _, SW_HIDE);
                                    }
                                }
                            }
                            if let Some(cb) = cx
                                .try_global::<widget_core::CloseMainWindowCallback>()
                                .cloned()
                            {
                                cx.defer(move |cx| {
                                    (cb.0)(cx);
                                });
                            } else {
                                cx.update_global::<widget_core::UIState, _>(|s, _| {
                                    s.is_visible = false;
                                });
                            }
                        })
                        .child(
                            div().text_color(t.text_secondary).child(gpui_component::Icon::new(
                                gpui_component::IconName::Close,
                            )),
                        ),
                ),
        )
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use widget_core::Rect;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

fn is_key_pressed(vk: u16) -> bool {
    // SAFETY: GetAsyncKeyState 为无副作用只读 Win32 查询接口
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

fn current_cursor_pos() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: pt 指向栈上有效可写 POINT 结构体
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

/// 浮层自动关闭监听句柄：仅在浮层打开期间存在，关闭瞬间立刻释放线程（闲置 0% CPU）
pub struct OverlayDismissGuard {
    stop: Arc<AtomicBool>,
}

impl OverlayDismissGuard {
    pub fn start(
        overlay_phys_rect: Rect,
        pinned: Arc<AtomicBool>,
        auto_close_on_leave: bool,
        auto_close_delay_ms: u64,
        on_dismiss: impl FnOnce() + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);

        std::thread::Builder::new()
            .name("screen-translate-dismiss-guard".to_string())
            .spawn(move || {
                let opened_at = Instant::now();
                let mut cursor_entered = false;
                let mut left_since: Option<Instant> = None;

                while !stop_clone.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(35));
                    if stop_clone.load(Ordering::Acquire) {
                        break;
                    }

                    // 1. Esc 键随时可关闭（即便浮层无焦点 WS_EX_NOACTIVATE 也能响应）
                    if is_key_pressed(VK_ESCAPE) {
                        on_dismiss();
                        return;
                    }

                    if pinned.load(Ordering::Acquire) {
                        left_since = None;
                        continue;
                    }

                    let (px, py) = current_cursor_pos();
                    let inside = px >= overlay_phys_rect.left
                        && px <= overlay_phys_rect.right
                        && py >= overlay_phys_rect.top
                        && py <= overlay_phys_rect.bottom;

                    // 2. 弹窗满 180ms 后，点击浮层外任意位置立即关闭
                    if opened_at.elapsed() >= Duration::from_millis(180)
                        && !inside
                        && (is_key_pressed(VK_LBUTTON) || is_key_pressed(VK_RBUTTON))
                    {
                        on_dismiss();
                        return;
                    }

                    // 3. 可选：鼠标进入过浮层后移出超过设定延时自动关闭
                    if auto_close_on_leave {
                        if inside {
                            cursor_entered = true;
                            left_since = None;
                        } else if cursor_entered {
                            let since = *left_since.get_or_insert_with(Instant::now);
                            if since.elapsed() >= Duration::from_millis(auto_close_delay_ms) {
                                on_dismiss();
                                return;
                            }
                        }
                    }
                }
            })
            .ok();

        Self { stop }
    }
}

impl Drop for OverlayDismissGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

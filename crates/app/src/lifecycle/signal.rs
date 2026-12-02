use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

pub(super) struct TraySignal {
    state: Mutex<(bool, Option<Waker>)>,
}

impl TraySignal {
    fn new() -> Self {
        Self {
            state: Mutex::new((false, None)),
        }
    }

    pub(super) fn notify(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.0 = true;
            if let Some(waker) = guard.1.take() {
                waker.wake();
            }
        }
    }

    fn take_ready(&self, cx: &mut Context<'_>) -> bool {
        if let Ok(mut guard) = self.state.lock() {
            if guard.0 {
                guard.0 = false;
                return true;
            }
            guard.1 = Some(cx.waker().clone());
        }
        false
    }
}

pub(super) struct WaitSignalOrTimer<'a> {
    pub(super) signal: &'a TraySignal,
    pub(super) timer: Pin<&'a mut gpui::Task<()>>,
}

impl<'a> Future for WaitSignalOrTimer<'a> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.signal.take_ready(cx) {
            return Poll::Ready(());
        }
        self.timer.as_mut().poll(cx)
    }
}

static TRAY_WAKE_SIGNAL: OnceLock<Arc<TraySignal>> = OnceLock::new();

pub(super) fn get_or_init_tray_signal() -> Arc<TraySignal> {
    TRAY_WAKE_SIGNAL
        .get_or_init(|| Arc::new(TraySignal::new()))
        .clone()
}

/// 立即唤醒托盘事件循环（例如在 WM_DISPLAYCHANGE 时触发快速自愈归位）
pub fn wake_tray_loop() {
    if let Some(sig) = TRAY_WAKE_SIGNAL.get() {
        sig.notify();
    }
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PostThreadMessageW, MSG, WM_HOTKEY, WM_QUIT,
};

const HOTKEY_ID: i32 = 0x5452; // "TR"

/// 后台全局热键监听句柄（Drop 时自动发送 WM_QUIT 并注销热键）
pub struct HotkeyHandle {
    thread_id: u32,
    stop_flag: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl HotkeyHandle {
    /// 启动专用后台消息循环线程监听全局热键
    pub fn spawn<F>(modifiers: u32, vk: u32, on_trigger: F) -> anyhow::Result<Self>
    where
        F: Fn() + Send + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let (ready_tx, ready_rx) = mpsc::channel::<anyhow::Result<u32>>();

        let join = thread::Builder::new()
            .name("screen-translate-hotkey".to_string())
            .spawn(move || {
                // SAFETY: GetCurrentThreadId 与 RegisterHotKey 仅操作当前线程消息队列
                let tid = unsafe { GetCurrentThreadId() };
                let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, modifiers, vk) };
                if ok == 0 {
                    let code = unsafe { GetLastError() };
                    let _ = ready_tx.send(Err(anyhow::anyhow!(
                        "全局热键注册失败（可能被其他程序占用，Win32 error {code}）"
                    )));
                    return;
                }
                let _ = ready_tx.send(Ok(tid));

                // SAFETY: Win32 MSG 为纯 POD 结构体，零初始化安全
                let mut msg: MSG = unsafe { std::mem::zeroed() };
                while !stop_clone.load(Ordering::Acquire) {
                    // SAFETY: msg 指向当前栈上有效可写内存
                    let ret = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
                    if ret <= 0 {
                        break;
                    }
                    if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                        on_trigger();
                    }
                }

                // SAFETY: 与本线程 RegisterHotKey 成对注销
                unsafe {
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                }
            })?;

        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                stop_flag,
                join: Some(join),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                let _ = join.join();
                anyhow::bail!("全局热键线程启动异常")
            }
        }
    }

    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if self.thread_id != 0 {
            // SAFETY: thread_id 来自同一进程内的存活热键监听线程，PostThreadMessageW 仅投递 WM_QUIT
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
            self.thread_id = 0;
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for HotkeyHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

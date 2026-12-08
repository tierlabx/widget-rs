use std::os::raw::{c_int, c_long};
use std::sync::{OnceLock, Weak};

use crate::config::Store;

/// mimalloc v3 选项常量（对应 `libmimalloc-sys` `v3/include/mimalloc.h` 中的 `mi_option_e`）
const MI_OPTION_PURGE_DELAY: c_int = 15;
const MI_OPTION_ARENA_PURGE_MULT: c_int = 24;

extern "C" {
    fn mi_collect(force: bool);
    fn mi_option_set(option: c_int, value: c_long);
    #[cfg(test)]
    fn mi_option_get(option: c_int) -> c_long;
}

static STORE_HOOK: OnceLock<Weak<Store>> = OnceLock::new();

/// 在应用启动最早期调优 `mimalloc v3` 内存归还策略，保留紧凑 Arena 局部性并及时归还空闲页
pub fn init_allocator_tuning() {
    unsafe {
        // 释放后立即向 OS decommit 归还物理页（默认 1000ms）
        mi_option_set(MI_OPTION_PURGE_DELAY, 0);
        // 保持 arena 回收倍率为 1，防止延迟放大
        mi_option_set(MI_OPTION_ARENA_PURGE_MULT, 1);
    }
}

/// 注册 SQLite 存储弱引用，便于内存整理时无锁/非阻塞同步收缩 SQLite 页缓存
pub fn register_store_shrink_hook(store: Weak<Store>) {
    let _ = STORE_HOOK.set(store);
}

/// 归还当前线程的 mimalloc 空闲堆页，并紧缩 SQLite 缓存（严禁触碰 ProcessHeap 冷页）
pub fn trim_current_thread_and_heaps() {
    unsafe {
        mi_collect(true);
    }

    if let Some(weak_store) = STORE_HOOK.get() {
        if let Some(store) = weak_store.upgrade() {
            store.shrink_memory();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allocator_tuning_and_trim_safe() {
        init_allocator_tuning();
        let delay = unsafe { mi_option_get(MI_OPTION_PURGE_DELAY) };
        let mult = unsafe { mi_option_get(MI_OPTION_ARENA_PURGE_MULT) };

        assert_eq!(delay, 0);
        assert_eq!(mult, 1);

        // 连续调用两次不应产生异常或阻塞
        trim_current_thread_and_heaps();
        trim_current_thread_and_heaps();
    }
}

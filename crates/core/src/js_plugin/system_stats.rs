use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// 只读系统状态快照（供声明 `system:stats` 权限的 JS 扩展读取）
#[derive(Debug, Clone, Default)]
pub struct SystemStatsSnapshot {
    pub cpu_percent: f64,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub memory_percent: f64,
    pub uptime_secs: u64,
}

struct StatsCache {
    last_sample: Option<Instant>,
    last_snapshot: SystemStatsSnapshot,
    #[cfg(target_os = "windows")]
    prev_idle: u64,
    #[cfg(target_os = "windows")]
    prev_kernel: u64,
    #[cfg(target_os = "windows")]
    prev_user: u64,
}

fn cache() -> &'static Mutex<StatsCache> {
    static CACHE: OnceLock<Mutex<StatsCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(StatsCache {
            last_sample: None,
            last_snapshot: SystemStatsSnapshot::default(),
            #[cfg(target_os = "windows")]
            prev_idle: 0,
            #[cfg(target_os = "windows")]
            prev_kernel: 0,
            #[cfg(target_os = "windows")]
            prev_user: 0,
        })
    })
}

/// 采集只读系统指标（1 秒节流缓存，多插件共享同一份快照）
pub fn read_system_stats() -> SystemStatsSnapshot {
    let Ok(mut guard) = cache().lock() else {
        return SystemStatsSnapshot::default();
    };
    if let Some(last) = guard.last_sample {
        if last.elapsed() < Duration::from_secs(1) {
            return guard.last_snapshot.clone();
        }
    }

    let snapshot = sample_platform_stats(&mut guard);
    guard.last_sample = Some(Instant::now());
    guard.last_snapshot = snapshot.clone();
    snapshot
}

#[cfg(target_os = "windows")]
fn filetime_to_u64(ft: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[cfg(target_os = "windows")]
fn sample_platform_stats(state: &mut StatsCache) -> SystemStatsSnapshot {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::{
        GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    let mut snap = SystemStatsSnapshot::default();

    unsafe {
        let mut idle = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut user = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            let i = filetime_to_u64(idle);
            let k = filetime_to_u64(kernel);
            let u = filetime_to_u64(user);
            if state.prev_kernel > 0 || state.prev_user > 0 {
                let d_idle = i.saturating_sub(state.prev_idle);
                let d_total = k
                    .saturating_sub(state.prev_kernel)
                    .saturating_add(u.saturating_sub(state.prev_user));
                if d_total > 0 {
                    let busy = d_total.saturating_sub(d_idle) as f64;
                    snap.cpu_percent = ((busy / d_total as f64) * 1000.0).round() / 10.0;
                }
            }
            state.prev_idle = i;
            state.prev_kernel = k;
            state.prev_user = u;
        }

        let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            let total_mb = mem.ullTotalPhys / (1024 * 1024);
            let avail_mb = mem.ullAvailPhys / (1024 * 1024);
            let used_mb = total_mb.saturating_sub(avail_mb);
            snap.memory_total_mb = total_mb;
            snap.memory_used_mb = used_mb;
            snap.memory_percent = mem.dwMemoryLoad as f64;
        }

        snap.uptime_secs = GetTickCount64() / 1000;
    }

    snap
}

#[cfg(not(target_os = "windows"))]
fn sample_platform_stats(_state: &mut StatsCache) -> SystemStatsSnapshot {
    SystemStatsSnapshot::default()
}

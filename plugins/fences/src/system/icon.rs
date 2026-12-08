use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};
use std::time::{Duration, Instant};

const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(60);
const MAX_ICON_CACHE_FILES: usize = 100;
const MAX_MEM_ICON_CACHE_ENTRIES: usize = 256;

struct IconCacheEntry {
    path: Option<String>,
    failed_at: Option<Instant>,
}

/// 内存级图标高速缓存池（含 60s 失败负缓存）：避免 UI 重绘每一帧频繁进行磁盘 I/O 与 Win32 查询
static MEM_ICON_CACHE: LazyLock<RwLock<HashMap<String, IconCacheEntry>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// 向内存图标缓存写入条目并执行容量上限控制（防止长期使用无限增长）
fn insert_mem_icon_cache(path: String, entry: IconCacheEntry) {
    if let Ok(mut cache) = MEM_ICON_CACHE.write() {
        if cache.len() >= MAX_MEM_ICON_CACHE_ENTRIES && !cache.contains_key(&path) {
            cache.retain(|_, v| {
                v.path.is_some()
                    || v.failed_at
                        .is_some_and(|t| t.elapsed() < NEGATIVE_CACHE_TTL)
            });
            if cache.len() >= MAX_MEM_ICON_CACHE_ENTRIES {
                cache.clear();
            }
            cache.shrink_to_fit();
        }
        cache.insert(path, entry);
    }
}

/// 获取图标缓存目录并确保容量健康（限制最多 100 个缓存图标）
fn get_icon_cache_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("widget_rs_fences_icons");
    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
    }
    dir
}

/// 淘汰最旧的磁盘图标缓存，确保缓存文件数不超过上限
fn prune_icon_cache_if_needed(cache_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("png") {
                return None;
            }
            let modified = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            Some((p, modified))
        })
        .collect();

    if files.len() <= MAX_ICON_CACHE_FILES {
        return;
    }

    files.sort_by_key(|(_, modified)| *modified);
    let remove_count = files.len() - MAX_ICON_CACHE_FILES;
    for (old_path, _) in files.into_iter().take(remove_count) {
        let _ = std::fs::remove_file(old_path);
    }
}

/// 计算路径的稳定哈希字符串
pub fn hash_path(path: &str) -> String {
    let mut hasher: u64 = 0xcbf29ce484222325;
    for byte in path.to_lowercase().as_bytes() {
        hasher ^= *byte as u64;
        hasher = hasher.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hasher)
}

/// 查询或提取指定文件或网址的图标缓存路径（返回 PNG 绝对路径）
pub fn get_or_extract_icon(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }

    // 1. 优先读取内存缓存（含 60s 失败负缓存，零磁盘 I/O）
    if let Ok(cache) = MEM_ICON_CACHE.read() {
        if let Some(hit) = cache.get(path) {
            if hit.path.is_some() {
                return hit.path.clone();
            }
            if let Some(failed_at) = hit.failed_at {
                if failed_at.elapsed() < NEGATIVE_CACHE_TTL {
                    return None;
                }
            }
        }
    }

    let cache_dir = get_icon_cache_dir();

    // 2. 如果是网页链接，仅从本地磁盘缓存查询（绝不在主渲染线程发起同步网络请求）
    let is_web = path.starts_with("http://") || path.starts_with("https://");
    let icon_res = if is_web {
        crate::system::favicon::get_cached_favicon(path, &cache_dir)
    } else {
        let file_hash = hash_path(path);
        let cached_png = cache_dir.join(format!("{file_hash}.png"));

        if cached_png.exists() {
            if let Ok(metadata) = std::fs::metadata(&cached_png) {
                if metadata.len() > 0 {
                    Some(cached_png.to_string_lossy().to_string())
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            #[cfg(windows)]
            {
                if extract_windows_icon(path, &cached_png) {
                    prune_icon_cache_if_needed(&cache_dir);
                    Some(cached_png.to_string_lossy().to_string())
                } else {
                    None
                }
            }
            #[cfg(not(windows))]
            {
                None
            }
        }
    };

    // 3. 写入正缓存或本地文件失败负缓存（网页链接在磁盘未命中时待后台抓取，不写死负缓存）
    if icon_res.is_some() || !is_web {
        insert_mem_icon_cache(
            path.to_string(),
            IconCacheEntry {
                path: icon_res.clone(),
                failed_at: if icon_res.is_none() {
                    Some(Instant::now())
                } else {
                    None
                },
            },
        );
    }

    icon_res
}

/// 在后台线程中默默预热提取或网络拉取图标，完成后更新内存缓存
pub fn warm_or_fetch_icon_in_background(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }

    let cache_dir = get_icon_cache_dir();
    let res = if path.starts_with("http://") || path.starts_with("https://") {
        let fetched = crate::system::favicon::fetch_and_cache_favicon(path, &cache_dir);
        if fetched.is_some() {
            prune_icon_cache_if_needed(&cache_dir);
        }
        fetched
    } else {
        get_or_extract_icon(path)
    };

    if res.is_some() {
        insert_mem_icon_cache(
            path.to_string(),
            IconCacheEntry {
                path: res.clone(),
                failed_at: None,
            },
        );
    }

    res
}

#[cfg(windows)]
fn extract_windows_icon(source_path: &str, output_png: &Path) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let path_wide: Vec<u16> = OsStr::new(source_path)
        .encode_wide()
        .chain(Some(0))
        .collect();

    let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let res = unsafe {
        SHGetFileInfoW(
            path_wide.as_ptr(),
            0,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };

    if res == 0 || shfi.hIcon.is_null() {
        return false;
    }

    let hicon = shfi.hIcon;
    let mut icon_info: ICONINFO = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetIconInfo(hicon, &mut icon_info) };

    if ok == 0 {
        unsafe {
            DestroyIcon(hicon);
        }
        return false;
    }

    let hbm_color = icon_info.hbmColor;
    let hbm_mask = icon_info.hbmMask;

    let success = if !hbm_color.is_null() {
        unsafe {
            let mut bm: BITMAP = std::mem::zeroed();
            GetObjectW(
                hbm_color as _,
                std::mem::size_of::<BITMAP>() as i32,
                &mut bm as *mut _ as _,
            );

            let width = bm.bmWidth;
            let height = bm.bmHeight;

            if width <= 0 || height <= 0 {
                false
            } else {
                let hdc = CreateCompatibleDC(std::ptr::null_mut());
                let mut bi: BITMAPINFOHEADER = std::mem::zeroed();
                bi.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.biWidth = width;
                bi.biHeight = -height; // 自顶向下
                bi.biPlanes = 1;
                bi.biBitCount = 32;
                bi.biCompression = BI_RGB;

                let mut buf = vec![0u8; (width * height * 4) as usize];
                let lines = GetDIBits(
                    hdc,
                    hbm_color,
                    0,
                    height as u32,
                    buf.as_mut_ptr() as _,
                    &mut bi as *mut _ as _,
                    DIB_RGB_COLORS,
                );

                DeleteDC(hdc);

                if lines as i32 == height {
                    let (chunks, _) = buf.as_chunks::<4>();
                    let has_alpha = chunks.iter().any(|c| c[3] > 0);

                    let mut rgba = Vec::with_capacity(buf.len());
                    for chunk in chunks {
                        let b = chunk[0];
                        let g = chunk[1];
                        let r = chunk[2];
                        let a = if has_alpha { chunk[3] } else { 255 };
                        rgba.extend_from_slice(&[r, g, b, a]);
                    }

                    if let Some(img) = image::RgbaImage::from_raw(width as u32, height as u32, rgba)
                    {
                        img.save_with_format(output_png, image::ImageFormat::Png)
                            .is_ok()
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
        }
    } else {
        false
    };

    unsafe {
        if !hbm_color.is_null() {
            DeleteObject(hbm_color as _);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask as _);
        }
        DestroyIcon(hicon);
    }

    success
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_explorer_icon() {
        let path = "C:\\Windows\\explorer.exe";
        if std::path::Path::new(path).exists() {
            let res = get_or_extract_icon(path);
            assert!(res.is_some());
        }
    }
}

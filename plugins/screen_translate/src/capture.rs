use widget_core::Rect;

/// 单次局部内存截屏结果（Top-down BGRA32 缓冲，Alpha 通道已强制置为 255）
pub struct CapturedRegion {
    pub width: i32,
    pub height: i32,
    pub bgra: Vec<u8>,
    pub screen_rect: Rect,
    pub local_cursor: (i32, i32),
    pub scale: f32,
}

/// 预处理后用于 OCR 的图像缓冲（经过 2x 放大与对比度增强）
pub struct PreprocessedImage {
    pub width: i32,
    pub height: i32,
    pub bgra: Vec<u8>,
    pub upscale_factor: f32,
}

/// 根据光标物理坐标、逻辑截屏尺寸和所在显示器边界计算物理裁切框
pub fn compute_capture_rect(
    cursor: (i32, i32),
    logical_size: (f32, f32),
    monitor_bounds: Rect,
    scale: f32,
) -> Rect {
    let w = (logical_size.0 * scale).round().max(1.0) as i32;
    let h = (logical_size.1 * scale).round().max(1.0) as i32;
    let mon_w = (monitor_bounds.right - monitor_bounds.left).max(1);
    let mon_h = (monitor_bounds.bottom - monitor_bounds.top).max(1);
    let clamped_w = w.min(mon_w);
    let clamped_h = h.min(mon_h);

    let max_left = (monitor_bounds.right - clamped_w).max(monitor_bounds.left);
    let max_top = (monitor_bounds.bottom - clamped_h).max(monitor_bounds.top);

    let left = (cursor.0 - clamped_w / 2).clamp(monitor_bounds.left, max_left);
    let top = (cursor.1 - clamped_h / 2).clamp(monitor_bounds.top, max_top);

    Rect {
        left,
        top,
        right: left + clamped_w,
        bottom: top + clamped_h,
    }
}

/// 灰度去彩边 + 深色模式自动反色 + 3x 放大与轻度锐化，消除 ClearType 彩边导致的 `ll->tt` / `_` 误识
pub fn preprocess_for_ocr(region: &CapturedRegion) -> PreprocessedImage {
    let src_w = region.width.max(1) as usize;
    let src_h = region.height.max(1) as usize;

    // 1. 转灰度亮度消除 ClearType RGB 子像素彩边，并检测深色背景自动反色为“白底黑字”
    let mut luma = vec![0.0f32; src_w * src_h];
    let mut sum_luma = 0.0f64;
    for (dst, px) in luma.iter_mut().zip(region.bgra.as_chunks::<4>().0.iter()) {
        let b = px[0] as f32;
        let g = px[1] as f32;
        let r = px[2] as f32;
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        *dst = y;
        sum_luma += y as f64;
    }
    let avg_luma = (sum_luma / (src_w * src_h) as f64) as f32;
    if avg_luma < 115.0 {
        for v in &mut luma {
            *v = 255.0 - *v;
        }
    }

    // 2. 小字区域使用 3x 放大，大区域使用 2x，保留细笔画（l/i/t/1/_）几何间距
    let scale_i: usize = if src_w <= 640 && src_h <= 420 { 3 } else { 2 };
    let scale_f = scale_i as f32;
    let inv_scale = 1.0 / scale_f;
    let dst_w = src_w * scale_i;
    let dst_h = src_h * scale_i;
    let mut upscaled = vec![255.0f32; dst_w * dst_h];

    for dy in 0..dst_h {
        let sy_f = (dy as f32 + 0.5) * inv_scale - 0.5;
        let y0 = sy_f.floor().clamp(0.0, (src_h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let fy = (sy_f - y0 as f32).clamp(0.0, 1.0);

        for dx in 0..dst_w {
            let sx_f = (dx as f32 + 0.5) * inv_scale - 0.5;
            let x0 = sx_f.floor().clamp(0.0, (src_w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let fx = (sx_f - x0 as f32).clamp(0.0, 1.0);

            let top = luma[y0 * src_w + x0] * (1.0 - fx) + luma[y0 * src_w + x1] * fx;
            let bot = luma[y1 * src_w + x0] * (1.0 - fx) + luma[y1 * src_w + x1] * fx;
            upscaled[dy * dst_w + dx] = top * (1.0 - fy) + bot * fy;
        }
    }

    // 3. 轻度 3x3 Unsharp 锐化 + 对比度增强，避免双线性插值把相邻竖画糊成一团
    let mut out = vec![255u8; dst_w * dst_h * 4];
    for y in 0..dst_h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(dst_h - 1);
        for x in 0..dst_w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(dst_w - 1);
            let center = upscaled[y * dst_w + x];
            let avg_nb = (upscaled[ym * dst_w + x]
                + upscaled[yp * dst_w + x]
                + upscaled[y * dst_w + xm]
                + upscaled[y * dst_w + xp])
                * 0.25;
            let sharpened = center + (center - avg_nb) * 0.45;
            let boosted = ((sharpened - 128.0) * 1.25 + 128.0)
                .clamp(0.0, 255.0)
                .round() as u8;
            let di = (y * dst_w + x) * 4;
            out[di] = boosted;
            out[di + 1] = boosted;
            out[di + 2] = boosted;
            out[di + 3] = 255;
        }
    }

    PreprocessedImage {
        width: dst_w as i32,
        height: dst_h as i32,
        bgra: out,
        upscale_factor: scale_f,
    }
}

/// 读取当前光标物理坐标与前台窗口标题
pub fn capture_cursor_context() -> ((i32, i32), String) {
    unsafe {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        };

        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);

        let hwnd = GetForegroundWindow();
        let title = if !hwnd.is_null() {
            let len = GetWindowTextLengthW(hwnd);
            if len > 0 {
                let mut buf = vec![0u16; (len + 1) as usize];
                let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if copied > 0 {
                    String::from_utf16_lossy(&buf[..copied as usize])
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        ((pt.x, pt.y), title)
    }
}

/// 使用 GDI `BitBlt` 截取光标周围局部区域到 BGRA32 内存缓冲（零磁盘落盘）
pub fn capture_around_cursor(
    cursor: (i32, i32),
    logical_size: (f32, f32),
) -> anyhow::Result<CapturedRegion> {
    let monitors = widget_core::enumerate_monitors();
    let target = monitors
        .iter()
        .find(|m| {
            cursor.0 >= m.rc_monitor.left
                && cursor.0 < m.rc_monitor.right
                && cursor.1 >= m.rc_monitor.top
                && cursor.1 < m.rc_monitor.bottom
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first());

    let (bounds, scale) = match target {
        Some(m) => (m.rc_monitor, m.scale_factor.max(1.0)),
        None => (
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            1.0,
        ),
    };

    let screen_rect = compute_capture_rect(cursor, logical_size, bounds, scale);
    let width = (screen_rect.right - screen_rect.left).max(1);
    let height = (screen_rect.bottom - screen_rect.top).max(1);
    let mut bgra = bitblt_region(screen_rect.left, screen_rect.top, width, height)?;

    // GDI 32 位 DIB 的 Alpha 字节常为 0，强制置为 255 避免 WinRT OCR 将画面视作透明
    for px in bgra.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }

    Ok(CapturedRegion {
        width,
        height,
        bgra,
        screen_rect,
        local_cursor: (cursor.0 - screen_rect.left, cursor.1 - screen_rect.top),
        scale,
    })
}

fn bitblt_region(left: i32, top: i32, width: i32, height: i32) -> anyhow::Result<Vec<u8>> {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
    };

    struct ScreenDc(HDC);
    impl Drop for ScreenDc {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    ReleaseDC(std::ptr::null_mut(), self.0);
                }
            }
        }
    }

    struct MemDc(HDC);
    impl Drop for MemDc {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteDC(self.0);
                }
            }
        }
    }

    struct GdiBitmap(HBITMAP);
    impl Drop for GdiBitmap {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteObject(self.0 as _);
                }
            }
        }
    }

    unsafe {
        let screen_dc = ScreenDc(GetDC(std::ptr::null_mut()));
        if screen_dc.0.is_null() {
            anyhow::bail!("GetDC 失败");
        }
        let mem_dc = MemDc(CreateCompatibleDC(screen_dc.0));
        if mem_dc.0.is_null() {
            anyhow::bail!("CreateCompatibleDC 失败");
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed(); 1],
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = GdiBitmap(CreateDIBSection(
            screen_dc.0,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        ));
        if dib.0.is_null() || bits.is_null() {
            anyhow::bail!("CreateDIBSection 失败");
        }

        let old_obj = SelectObject(mem_dc.0, dib.0 as _);
        let blt_ok = BitBlt(
            mem_dc.0,
            0,
            0,
            width,
            height,
            screen_dc.0,
            left,
            top,
            SRCCOPY,
        );
        let byte_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4));
        let out = match (blt_ok != 0, byte_len) {
            (true, Some(len)) => {
                // SAFETY: CreateDIBSection 已分配 width * height * 4 字节且 dib 在本作用域内有效
                let slice = std::slice::from_raw_parts(bits as *const u8, len);
                Ok(slice.to_vec())
            }
            (false, _) => Err(anyhow::anyhow!("BitBlt 局部截屏失败")),
            (true, None) => Err(anyhow::anyhow!("截屏缓冲尺寸溢出")),
        };
        SelectObject(mem_dc.0, old_obj);
        out
    }
}

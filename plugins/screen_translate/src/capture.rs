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

/// 2x 双线性放大 + 轻度对比度增强，显著提升小字、游戏字幕与深色 UI 的 WinRT OCR 识别率
pub fn preprocess_for_ocr(region: &CapturedRegion) -> PreprocessedImage {
    let src_w = region.width.max(1) as usize;
    let src_h = region.height.max(1) as usize;
    let dst_w = src_w * 2;
    let dst_h = src_h * 2;
    let mut out = vec![255u8; dst_w * dst_h * 4];

    for dy in 0..dst_h {
        let sy_f = (dy as f32 + 0.5) * 0.5 - 0.5;
        let y0 = sy_f.floor().clamp(0.0, (src_h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let fy = (sy_f - y0 as f32).clamp(0.0, 1.0);

        for dx in 0..dst_w {
            let sx_f = (dx as f32 + 0.5) * 0.5 - 0.5;
            let x0 = sx_f.floor().clamp(0.0, (src_w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let fx = (sx_f - x0 as f32).clamp(0.0, 1.0);

            let i00 = (y0 * src_w + x0) * 4;
            let i10 = (y0 * src_w + x1) * 4;
            let i01 = (y1 * src_w + x0) * 4;
            let i11 = (y1 * src_w + x1) * 4;
            let di = (dy * dst_w + dx) * 4;

            for c in 0..3 {
                let top =
                    region.bgra[i00 + c] as f32 * (1.0 - fx) + region.bgra[i10 + c] as f32 * fx;
                let bot =
                    region.bgra[i01 + c] as f32 * (1.0 - fx) + region.bgra[i11 + c] as f32 * fx;
                let val = top * (1.0 - fy) + bot * fy;
                // 轻度对比度拉伸 (factor = 1.15)，增强深色背景文字边缘清晰度
                let boosted = ((val - 128.0) * 1.15 + 128.0).clamp(0.0, 255.0);
                out[di + c] = boosted.round() as u8;
            }
            out[di + 3] = 255;
        }
    }

    PreprocessedImage {
        width: dst_w as i32,
        height: dst_h as i32,
        bgra: out,
        upscale_factor: 2.0,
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
    for px in bgra.chunks_exact_mut(4) {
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

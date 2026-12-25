use crate::ocr::{clean_word, HitWord};
use crate::types::{CandidateKind, TermCandidate};
use widget_core::Rect;
use windows::core::Interface;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationTextPattern, TextUnit_Line, TextUnit_Word,
    UIA_TextPatternId,
};

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// 尝试通过 Windows UI Automation 获取光标坐标处的精确单词、边界框与所在行
///
/// 对浏览器、编辑器、原生文档控件零 OCR 误差；对游戏画面/图片/不支持 TextPattern 的窗口
/// 安全返回 `None`，由上层无缝回退到当前配置的 OCR 引擎。
pub fn try_extract_hit(cursor: (i32, i32)) -> Option<HitWord> {
    let _guard = unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        ComGuard(hr.is_ok())
    };

    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()? };
    let element = unsafe {
        automation
            .ElementFromPoint(POINT {
                x: cursor.0,
                y: cursor.1,
            })
            .ok()?
    };
    let pattern_obj = unsafe { element.GetCurrentPattern(UIA_TextPatternId).ok()? };
    let text_pattern: IUIAutomationTextPattern = pattern_obj.cast().ok()?;

    let range = unsafe {
        text_pattern
            .RangeFromPoint(POINT {
                x: cursor.0,
                y: cursor.1,
            })
            .ok()?
    };
    let line_range = unsafe { range.Clone().ok()? };

    unsafe {
        range.ExpandToEnclosingUnit(TextUnit_Word).ok()?;
    }
    let raw_word = unsafe { range.GetText(64).ok()?.to_string() };
    let word = clean_word(&raw_word);
    if word.is_empty() || word.chars().count() > 64 {
        return None;
    }

    let screen_rect = rect_from_text_range(&range)?;

    let context_line = unsafe {
        if line_range.ExpandToEnclosingUnit(TextUnit_Line).is_ok() {
            line_range
                .GetText(256)
                .ok()
                .map(|s| s.to_string().trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| word.clone())
        } else {
            word.clone()
        }
    };

    let mut candidates = vec![TermCandidate {
        text: word.clone(),
        screen_rect,
        kind: CandidateKind::Word,
    }];
    if context_line != word && context_line.chars().count() <= 80 {
        let line_rect = rect_from_text_range(&line_range).unwrap_or(screen_rect);
        candidates.push(TermCandidate {
            text: context_line.clone(),
            screen_rect: line_rect,
            kind: CandidateKind::Line,
        });
    }

    Some(HitWord {
        word,
        context_line: context_line.clone(),
        context_paragraph: context_line,
        screen_rect,
        candidates,
        engine_badge: "UIA".to_string(),
    })
}

fn rect_from_text_range(
    range: &windows::Win32::UI::Accessibility::IUIAutomationTextRange,
) -> Option<Rect> {
    let sa = unsafe { range.GetBoundingRectangles().ok()? };
    if sa.is_null() {
        return None;
    }

    let out = unsafe {
        let lbound = windows::Win32::System::Ole::SafeArrayGetLBound(sa, 1).ok();
        let ubound = windows::Win32::System::Ole::SafeArrayGetUBound(sa, 1).ok();
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let hr3 = windows::Win32::System::Ole::SafeArrayAccessData(sa, &mut ptr);
        let res =
            if let (Some(lb), Some(ub), true) = (lbound, ubound, hr3.is_ok() && !ptr.is_null()) {
                let count = (ub - lb + 1).max(0) as usize;
                if count >= 4 {
                    let doubles = std::slice::from_raw_parts(ptr as *const f64, count);
                    let x = doubles[0];
                    let y = doubles[1];
                    let w = doubles[2];
                    let h = doubles[3];
                    if w > 0.5 && h > 0.5 && x.is_finite() && y.is_finite() {
                        Some(Rect {
                            left: x.round() as i32,
                            top: y.round() as i32,
                            right: (x + w).round() as i32,
                            bottom: (y + h).round() as i32,
                        })
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
        if hr3.is_ok() {
            let _ = windows::Win32::System::Ole::SafeArrayUnaccessData(sa);
        }
        let _ = windows::Win32::System::Ole::SafeArrayDestroy(sa);
        res
    };
    out
}

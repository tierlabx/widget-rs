use crate::overlay::LookupOverlaySnapshot;
use crate::types::LoadState;
use widget_core::Rect;

/// 浮层在屏幕物理坐标下的定位结果及指示参数
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayPlacement {
    pub x: i32,
    pub y: i32,
    /// 为 `true` 时表示浮层位于目标词正上方
    pub placed_above: bool,
    /// 指向目标词中心的逻辑 X 偏移（相对浮层左边缘）
    pub pointer_offset_x: f32,
}

/// 根据浮层真实像素排布与字号倍率精确估算逻辑高度（留足余量防截断）
pub fn estimate_overlay_height(snap: &LookupOverlaySnapshot) -> f32 {
    if snap.status_notice.is_some() {
        return 56.0;
    }

    let s = snap.font_scale.clamp(0.85, 1.3);
    // 上下 padding(28) + Header(28) + gap(24) + Footer(26) + 安全余量(24)
    let mut h = 130.0 * s;

    if snap.candidates.len() > 1 {
        h += 28.0 * s;
    }

    let chars_per_line = ((snap.max_width - 36.0) / (12.0 * s)).max(16.0);

    match &snap.dict_state {
        LoadState::Ready(d) => {
            let lines: usize = d
                .translation
                .lines()
                .map(|l| (l.chars().count() as f32 / chars_per_line).ceil().max(1.0) as usize)
                .sum();
            h += (lines.clamp(1, 6) as f32) * 22.0 * s + 6.0;
        }
        LoadState::Loading | LoadState::Error(_) => h += 28.0 * s,
        LoadState::Idle => {}
    }

    match &snap.ai_state {
        LoadState::Ready(ai) => {
            let m_lines = (ai.meaning_in_context.chars().count() as f32 / chars_per_line)
                .ceil()
                .clamp(1.0, 4.0);
            h += m_lines * 21.0 * s + 14.0;
            if let Some(line) = &ai.line_translation {
                let s_lines = (line.chars().count() as f32 / chars_per_line)
                    .ceil()
                    .clamp(1.0, 3.0);
                h += s_lines * 19.0 * s + 6.0;
            }
            if !ai.alternatives.is_empty() {
                h += 26.0 * s;
            }
        }
        LoadState::Loading | LoadState::Error(_) => h += 30.0 * s,
        LoadState::Idle => {}
    }

    h.clamp(156.0, 460.0)
}

/// 计算浮层在屏幕物理坐标下的防溢出位置与指示偏移
pub fn compute_overlay_placement(
    anchor: Rect,
    popup_w: i32,
    popup_h: i32,
    work_area: Rect,
    scale: f32,
    position_pref: &str,
) -> OverlayPlacement {
    let gap = (8.0 * scale).round() as i32;
    let margin = (8.0 * scale).round() as i32;
    let max_x = (work_area.right - popup_w - margin).max(work_area.left + margin);
    let max_y = (work_area.bottom - popup_h - margin).max(work_area.top + margin);

    let x = anchor.left.clamp(work_area.left + margin, max_x);
    let below_y = anchor.bottom + gap;
    let above_y = anchor.top - gap - popup_h;
    let fits_below = below_y + popup_h <= work_area.bottom - margin;
    let fits_above = above_y >= work_area.top + margin;

    let (y, placed_above) = match position_pref {
        "above" if fits_above => (above_y, true),
        "above" if fits_below => (below_y, false),
        "below" if fits_below => (below_y, false),
        "below" if fits_above => (above_y, true),
        _ => {
            if fits_below {
                (below_y, false)
            } else if fits_above {
                (above_y, true)
            } else {
                (below_y.clamp(work_area.top + margin, max_y), false)
            }
        }
    };

    let anchor_center_x = (anchor.left + anchor.right) as f32 * 0.5;
    let popup_logical_w = (popup_w as f32 / scale.max(1.0)).max(80.0);
    let pointer_offset_x = ((anchor_center_x - x as f32) / scale.max(1.0))
        .clamp(20.0, (popup_logical_w - 20.0).max(20.0));

    OverlayPlacement {
        x,
        y,
        placed_above,
        pointer_offset_x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ContextExplain, DictEntry};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn test_overlay_places_below_and_computes_pointer() {
        let work = rect(0, 0, 1920, 1040);
        let anchor = rect(400, 200, 480, 224);
        let p = compute_overlay_placement(anchor, 380, 180, work, 1.0, "auto");
        assert_eq!(p.x, 400);
        assert_eq!(p.y, 232);
        assert!(!p.placed_above);
        assert!((p.pointer_offset_x - 40.0).abs() < 0.5);
    }

    #[test]
    fn test_overlay_respects_above_preference_and_auto_flip() {
        let work = rect(0, 0, 1920, 1040);
        let mid_anchor = rect(500, 400, 580, 424);
        let p_above = compute_overlay_placement(mid_anchor, 380, 180, work, 1.0, "above");
        assert!(p_above.placed_above);
        assert_eq!(p_above.y, 400 - 8 - 180);

        let bottom_anchor = rect(500, 960, 580, 984);
        let p_flip = compute_overlay_placement(bottom_anchor, 380, 180, work, 1.0, "auto");
        assert!(p_flip.placed_above);
        assert_eq!(p_flip.y, 960 - 8 - 180);
    }

    #[test]
    fn test_overlay_clamps_horizontal_right_edge() {
        let work = rect(0, 0, 1920, 1040);
        let anchor = rect(1800, 300, 1890, 324);
        let p = compute_overlay_placement(anchor, 380, 180, work, 1.0, "auto");
        assert_eq!(p.x, 1920 - 380 - 8);
        assert!(!p.placed_above);
        assert!(p.pointer_offset_x > 200.0);
    }

    #[test]
    fn test_estimate_overlay_height_grows_with_content() {
        let notice = LookupOverlaySnapshot {
            status_notice: Some("提示".to_string()),
            ..Default::default()
        };
        assert_eq!(estimate_overlay_height(&notice), 56.0);

        let short = LookupOverlaySnapshot {
            font_scale: 1.0,
            max_width: 380.0,
            dict_state: LoadState::Ready(DictEntry {
                word: "hi".to_string(),
                phonetic: None,
                translation: "你好".to_string(),
                definition: None,
            }),
            ..Default::default()
        };
        assert!(estimate_overlay_height(&short) >= 156.0);

        let rich = LookupOverlaySnapshot {
            ai_state: LoadState::Ready(ContextExplain {
                meaning_in_context: "在这个技术语境下表示高度可扩展的分布式调度机制".to_string(),
                line_translation: Some(
                    "这是一个用于演示长句子自适应高度计算结果的示例译文。".to_string(),
                ),
                provider_name: "gpt-4o-mini".to_string(),
                alternatives: vec!["可扩展".to_string(), "弹性".to_string()],
            }),
            ..short.clone()
        };
        assert!(estimate_overlay_height(&rich) > estimate_overlay_height(&short) + 40.0);
    }
}

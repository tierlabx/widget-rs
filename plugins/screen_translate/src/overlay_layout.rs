use widget_core::Rect;

/// 计算浮层在屏幕物理坐标下的防溢出位置 `(x, y)`
///
/// - 默认在目标词物理框正下方弹出，间距 `gap`
/// - 下方空间不足时自动翻转至目标词正上方
/// - 横向始终收拢到 `work_area` 内，避免跨屏或溢出边缘
pub fn compute_overlay_position(
    anchor: Rect,
    popup_w: i32,
    popup_h: i32,
    work_area: Rect,
    scale: f32,
) -> (i32, i32) {
    let gap = (8.0 * scale).round() as i32;
    let margin = (8.0 * scale).round() as i32;
    let max_x = (work_area.right - popup_w - margin).max(work_area.left + margin);
    let max_y = (work_area.bottom - popup_h - margin).max(work_area.top + margin);

    let x = anchor.left.clamp(work_area.left + margin, max_x);

    let below_y = anchor.bottom + gap;
    let above_y = anchor.top - gap - popup_h;

    let y = if below_y + popup_h <= work_area.bottom - margin {
        below_y
    } else if above_y >= work_area.top + margin {
        above_y
    } else {
        below_y.clamp(work_area.top + margin, max_y)
    };

    (x, y)
}

#[cfg(test)]
mod tests {
    use super::compute_overlay_position;
    use widget_core::Rect;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn test_overlay_places_below_when_space_available() {
        let work = rect(0, 0, 1920, 1040);
        let anchor = rect(400, 200, 480, 224);
        let (x, y) = compute_overlay_position(anchor, 340, 160, work, 1.0);
        assert_eq!(x, 400);
        assert_eq!(y, 232);
    }

    #[test]
    fn test_overlay_flips_above_near_bottom_edge() {
        let work = rect(0, 0, 1920, 1040);
        let anchor = rect(500, 960, 580, 984);
        let (x, y) = compute_overlay_position(anchor, 340, 160, work, 1.0);
        assert_eq!(x, 500);
        assert_eq!(y, 960 - 8 - 160);
    }

    #[test]
    fn test_overlay_clamps_horizontal_right_edge() {
        let work = rect(0, 0, 1920, 1040);
        let anchor = rect(1800, 300, 1890, 324);
        let (x, y) = compute_overlay_position(anchor, 340, 160, work, 1.0);
        assert_eq!(x, 1920 - 340 - 8);
        assert_eq!(y, 332);
    }
}

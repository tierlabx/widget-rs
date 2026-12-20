use gpui::*;
use std::time::Duration;

/// 获取主进程私有物理内存占用（bytes）
pub fn get_private_memory_usage() -> usize {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::ProcessStatus::K32GetProcessMemoryInfo;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;

        #[allow(non_snake_case)]
        #[repr(C)]
        struct PROCESS_MEMORY_COUNTERS_EX2 {
            pub cb: u32,
            pub PageFaultCount: u32,
            pub PeakWorkingSetSize: usize,
            pub WorkingSetSize: usize,
            pub QuotaPeakPagedPoolUsage: usize,
            pub QuotaPagedPoolUsage: usize,
            pub QuotaPeakNonPagedPoolUsage: usize,
            pub QuotaNonPagedPoolUsage: usize,
            pub PagefileUsage: usize,
            pub PeakPagefileUsage: usize,
            pub PrivateUsage: usize,
            pub PrivateWorkingSetSize: usize,
            pub SharedCommitUsage: u64,
        }

        unsafe {
            let mut mem_counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            mem_counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            if K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut mem_counters as *mut _ as *mut _,
                mem_counters.cb,
            ) != 0
            {
                return mem_counters.PrivateWorkingSetSize;
            }
        }
    }

    memory_stats::memory_stats()
        .map(|s| s.physical_mem)
        .unwrap_or(0)
}

/// 渲染控制面板顶部单个指标统计卡片（含微弱高光线、图标徽章与错峰入场动画）
pub fn render_stat_card(
    index: usize,
    icon: gpui_component::IconName,
    num: impl Into<SharedString>,
    label: &'static str,
    ic: Rgba,
    bg: Rgba,
    border: Rgba,
) -> impl IntoElement {
    let t = widget_core::theme::current_panel_palette();
    let icon_bg = widget_core::theme::with_alpha(ic, 0.14);
    let icon_border = widget_core::theme::with_alpha(ic, 0.28);
    let hover_border = widget_core::theme::with_alpha(ic, 0.48);

    let card = div()
        .relative()
        .flex_1()
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(16.0))
        .py(px(14.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .rounded(px(t.shape.radius_card))
        .overflow_hidden()
        .hover(move |s| s.border_color(hover_border))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(1.0))
                .bg(widget_core::theme::with_alpha(ic, 0.35)),
        )
        .child(
            div()
                .w(px(36.0))
                .h(px(36.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(t.shape.radius_control))
                .bg(icon_bg)
                .border_1()
                .border_color(icon_border)
                .text_color(ic)
                .child(gpui_component::Icon::new(icon)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(num.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_secondary)
                        .child(label),
                ),
        );

    if t.animations_enabled {
        let dur_ms = 180 + (index as u64) * 55;
        card.with_animation(
            ElementId::Name(format!("dash-stat-{}", index).into()),
            Animation::new(Duration::from_millis(dur_ms)).with_easing(gpui::ease_out_quint()),
            |el, delta| {
                let p = delta.clamp(0.0, 1.0);
                el.opacity(p).mt(px((1.0 - p) * 8.0))
            },
        )
        .into_any_element()
    } else {
        card.into_any_element()
    }
}

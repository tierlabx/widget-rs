#[cfg(test)]
mod tests {
    use crate::monitor::{clamp_to_work_area, find_best_monitor, MonitorInfo, Rect};

    #[test]
    fn test_find_best_monitor() {
        let monitors = vec![
            MonitorInfo {
                rc_monitor: Rect {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
                rc_work: Rect {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                },
                dpi_x: 96,
                dpi_y: 96,
                scale_factor: 1.0,
                is_primary: true,
            },
            MonitorInfo {
                rc_monitor: Rect {
                    left: -2560,
                    top: 0,
                    right: 0,
                    bottom: 1600,
                },
                rc_work: Rect {
                    left: -2560,
                    top: 0,
                    right: 0,
                    bottom: 1560,
                },
                dpi_x: 144,
                dpi_y: 144,
                scale_factor: 1.5,
                is_primary: false,
            },
        ];

        // 位于左侧副屏的窗口
        let m = find_best_monitor(&monitors, -1000, 200, 300, 200).expect("Should find monitor");
        assert!(!m.is_primary);
        assert_eq!(m.scale_factor, 1.5);

        // 位于主屏的窗口
        let m2 = find_best_monitor(&monitors, 500, 200, 300, 200).expect("Should find monitor");
        assert!(m2.is_primary);
        assert_eq!(m2.scale_factor, 1.0);

        // 完全离屏（如拔除副屏后坐标无效）——应回退到主屏，不再返回 None
        let m3 = find_best_monitor(&monitors, -9999, -9999, 300, 200)
            .expect("Should fall back to primary");
        assert!(m3.is_primary, "离屏时应回退到主显示器");
    }

    #[test]
    fn test_find_primary_monitor() {
        use crate::monitor::find_primary_monitor;

        let monitors = vec![
            MonitorInfo {
                rc_monitor: Rect {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
                rc_work: Rect {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                },
                dpi_x: 96,
                dpi_y: 96,
                scale_factor: 1.0,
                is_primary: true,
            },
            MonitorInfo {
                rc_monitor: Rect {
                    left: 1920,
                    top: 0,
                    right: 4480,
                    bottom: 1600,
                },
                rc_work: Rect {
                    left: 1920,
                    top: 0,
                    right: 4480,
                    bottom: 1560,
                },
                dpi_x: 144,
                dpi_y: 144,
                scale_factor: 1.5,
                is_primary: false,
            },
        ];

        let primary = find_primary_monitor(&monitors).expect("Should find primary");
        assert!(primary.is_primary);
        assert_eq!(primary.scale_factor, 1.0);

        // 空列表应返回 None
        let empty: Vec<MonitorInfo> = vec![];
        assert!(find_primary_monitor(&empty).is_none());
    }

    #[test]
    fn test_clamp_to_work_area() {
        let monitor = MonitorInfo {
            rc_monitor: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            rc_work: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            dpi_x: 96,
            dpi_y: 96,
            scale_factor: 1.0,
            is_primary: true,
        };

        // 窗口超出右边界
        let clamped = clamp_to_work_area(&monitor, 1800, 100, 300, 200);
        assert_eq!(clamped.0, 1620); // 1920 - 300
        assert_eq!(clamped.1, 100);

        // 窗口超出下边界
        let clamped_y = clamp_to_work_area(&monitor, 100, 1000, 300, 200);
        assert_eq!(clamped_y.0, 100);
        assert_eq!(clamped_y.1, 840); // 1040 - 200
    }

    #[test]
    fn bench_monitor_calculations() {
        let monitor = MonitorInfo {
            rc_monitor: Rect {
                left: 0,
                top: 0,
                right: 3840,
                bottom: 2160,
            },
            rc_work: Rect {
                left: 0,
                top: 0,
                right: 3840,
                bottom: 2100,
            },
            dpi_x: 192,
            dpi_y: 192,
            scale_factor: 2.0,
            is_primary: true,
        };

        let iterations = 50_000;
        let start = std::time::Instant::now();
        for i in 0..iterations {
            let _ = clamp_to_work_area(&monitor, i % 4000, (i * 2) % 2500, 400, 300);
        }
        let duration = start.elapsed();
        println!(
            "[性能测试] {iterations} 次高 DPI 屏幕边界限制计算耗时: {:?}",
            duration
        );
        assert!(duration.as_millis() < 50, "50000次边界计算应在50ms内完成");
    }

    #[test]
    fn test_monitor_topology_key_and_dpi_adaptation() {
        use crate::monitor::{adapt_bounds_for_monitor, monitor_topology_key};
        use crate::WidgetBoundsSnapshot;

        let laptop = MonitorInfo {
            rc_monitor: Rect {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1600,
            },
            rc_work: Rect {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1540,
            },
            dpi_x: 144,
            dpi_y: 144,
            scale_factor: 1.5,
            is_primary: true,
        };
        let external = MonitorInfo {
            rc_monitor: Rect {
                left: 2560,
                top: 0,
                right: 4480,
                bottom: 1080,
            },
            rc_work: Rect {
                left: 2560,
                top: 0,
                right: 4480,
                bottom: 1040,
            },
            dpi_x: 96,
            dpi_y: 96,
            scale_factor: 1.0,
            is_primary: false,
        };

        let key_dual = monitor_topology_key(&[external.clone(), laptop.clone()]);
        let key_dual_reversed = monitor_topology_key(&[laptop.clone(), external.clone()]);
        let key_single = monitor_topology_key(std::slice::from_ref(&laptop));
        assert_eq!(key_dual, key_dual_reversed, "拓扑指纹应与枚举顺序无关");
        assert_ne!(key_dual, key_single, "单屏与双屏拓扑指纹必须区分");

        // 外接屏（100% DPI）上的 300x400 窗口拔掉外接屏后迁移到 150% 笔记本主屏，应按逻辑尺寸折算为 450x600 并约束在工作区内
        let snap = WidgetBoundsSnapshot {
            x: 2600.0,
            y: 100.0,
            width: 300.0,
            height: 400.0,
            scale: 1.0,
            phys_x: 2600,
            phys_y: 100,
            phys_w: 300,
            phys_h: 400,
        };
        let (nx, ny, nw, nh) = adapt_bounds_for_monitor(&snap, &laptop);
        assert_eq!((nw, nh), (450, 600));
        assert!(nx >= laptop.rc_work.left && nx + nw <= laptop.rc_work.right);
        assert!(ny >= laptop.rc_work.top && ny + nh <= laptop.rc_work.bottom);
    }
}

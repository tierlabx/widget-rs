---
name: widget-win32-window
description: 维护 widget-rs Windows 底层窗口样式、Win+D 桌面常驻、Z 序隔离、亚克力透明通道以及窗口按需显隐与常驻内存优化的标准 Runbook。修改 crates/app/src/window/*、crates/app/src/lifecycle/* 或 crates/core/src/window_ops.rs 时必读。
---

# Win32 窗口能力与常驻内存 Runbook

## 1. Win+D 桌面常驻与 Z 序隔离（不可破坏）

1. **挂载桌面宿主**：`apply_plugin_window_styles` 与取消置顶时，必须调用 `widget_core::find_desktop_owner_hwnd()`（兼容 `Progman` 与承载 `SHELLDLL_DefView` 的 `WorkerW`）通过 `GWLP_HWNDPARENT` 挂载桌面宿主。
2. **禁止销毁系统桌面宿主**：移除或卸载插件窗口记录时（如 `WindowManager::remove_widget_window`、`destroy_plugin_window`），**严禁**对 `owner_hwnd` 调用 `DestroyWindow`。
3. **Z 序联动隔离**：`plugin_wnd_proc` 处理 `WM_WINDOWPOSCHANGING` 时，**禁止**一刀切屏蔽所有 `!self_active` 的 Z 序变更（会破坏 `Win+D` 时系统随桌面抬升小组件）；必须经过 `should_block_sibling_zorder_change` 仅拦截前台/激活窗口为本进程其他小组件的情况。修改后务必验证 [crates/app/src/window/platform/tests.rs](../../../crates/app/src/window/platform/tests.rs) 全部单元测试通过。
4. **Owned 窗口安全沉降（`SWP_NOOWNERZORDER` 必选）**：对已挂载桌面宿主的非置顶小组件调用 `SetWindowPos` 下沉时，**必须携带 `SWP_NOOWNERZORDER`**，严禁触发 Win32 `ZOrderByOwner` 联动拉起桌面宿主及兄弟组；前台切换钩子（`zorder.rs`）向下扫描普通应用锚点时遇桌面宿主必须立即截断，过滤 `IsIconic`（最小化）、`DWMWA_CLOAKED` 与零面积窗口，且对已位于最底层普通应用之下的小组件跳过重排。初始化与取消置顶统一使用 `widget_core::find_non_topmost_anchor_above_desktop`，严禁无普通窗时回退传 `HWND_NOTOPMOST` 拉回顶层。
5. **置顶切换标准**：统一调用 `widget_core::set_window_always_on_top(hwnd, is_top)`（底层为 `HWND_TOPMOST` / `HWND_NOTOPMOST`），**严禁使用 `HWND_BOTTOM`**。

## 2. 透明与亚克力磨砂通道

- 保留 `DwmExtendFrameIntoClientArea` 与 `SetWindowCompositionAttribute`，以及启动时对 `gpui_component::Theme` / `gpui_base::Theme` 背景色清零透明度的逻辑，确保 DirectComposition 透明通道直通桌面壁纸且无原生白边/黑框。

## 3. 按需窗口生命周期与常驻内存控制

1. **必须保持 `QuitMode::Explicit`**：`crates/app/src/main.rs` 使用 `.with_quit_mode(gpui::QuitMode::Explicit)`，防止控制面板关闭且所有小组件处于隐藏态时整个托盘进程意外退出。
2. **主控制面板按需创建、关闭即真销毁**：
   - `silent_start = true` 启动时不创建 `MainWindow`。
   - 点击关闭按钮或接收 `WM_CLOSE` 时，必须清零 `WindowManager.main_window` / `main_hwnd` 并通过 `win.remove_window()`（或 `on_window_should_close -> true`）真实销毁 D3D11 SwapChain，避免 `SW_HIDE` 残留 1200×800 显存与内存。
   - 托盘事件循环中检测 `IsWindow(main_hwnd) == 0` 作为外部销毁兜底同步。
3. **隐藏插件延迟创建与销毁**：
   - 启动仅对 `loaded && enabled` 插件开窗；切换隐藏时由 `SetPluginVisibleCallback` 先保存边界坐标再调用 `destroy_plugin_window(..., false)` 释放显存，切回显示时通过 `spawn_plugin_window_and_bind` 原位重建。
4. **空闲内存归还**：窗口销毁完成后延迟 200ms–500ms 调用 `widget_core::trim_process_memory()`（`mi_collect(true)`），禁止在热点渲染帧内同步调用，且禁止调用 Win32 `EmptyWorkingSet`（会引发严重缺页抖动）。

## 4. 验收命令

1. `powershell -ExecutionPolicy Bypass -File scripts/harness_check.ps1`（验证 `win-d-guard`、`no-hwnd-bottom` 与全量单测）。
2. `powershell -ExecutionPolicy Bypass -File scripts/bench_memory.ps1 -RunRustBench`（对比 Release 阶段 1/2 内存与线程句柄变化）。

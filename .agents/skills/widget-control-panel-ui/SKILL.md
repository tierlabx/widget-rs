---
name: widget-control-panel-ui
description: 开发或重构 widget-rs 主控制面板界面（crates/ui/src/*）的标准 Runbook。涉及新建导航页面、复用布局与组件、管理全局滚动容器、修复渲染性能卡顿或刷新机制时必读。
---

# 控制面板 UI 开发 Runbook

## 1. 模块职责与单向依赖

- `crates/ui/src/` 目录分工明确：
  - `main_window.rs`：`MainWindow` 状态容器与根布局组装（统一承载全局滚动区）。
  - `layout.rs`：`page_header()`、`section_title()`、`settings_card()`、`settings_row()`。
  - `titlebar.rs` / `sidebar.rs` / `update.rs`：标题栏、侧边导航与更新逻辑。
  - `pages/*.rs`：各子页面实现；`components/*.rs`：复用基础控件（`badge`、`button`、`card`、`toggle` 等）。
- `widget-ui` 仅依赖 `widget-core` 与公共库，**禁止**反向依赖 `widget-rs`（app）或 `*_plugin`。跨层动作一律通过 `widget_core::callbacks` 中定义的全局回调（如 `CloseMainWindowCallback`、`SetPluginVisibleCallback`、`TogglePluginCallback`）触发。

## 2. 样式与布局铁律

1. **统一滚动区隔离**：除双栏设置菜单主容器 [crates/ui/src/pages/settings/mod.rs](../../../crates/ui/src/pages/settings/mod.rs) 外，**禁止**在任何 `pages/*.rs` 中自己添加 `.overflow_y_scroll()` 或 `.min_h_0()`，滚动统一由 `main_window.rs` 外层容器负责。
2. **复用通用原语**：页面标题用 `layout::page_header`、区块标题用 `layout::section_title`、设置行用 `layout::settings_card` + `layout::settings_row`、开关用 `components::toggle::toggle_switch`。
3. **禁止渲染期反模式**：
   - **严禁**在 `render()` 方法中无条件调用 `cx.notify()`（会导致 60–144Hz 空转渲染死循环）。
   - **严禁**在 UI 组件/页面中调用 `Theme::global_mut`。
   - **严禁**在 `render()` 中执行磁盘遍历（如 `fs::read_dir` / `fs::metadata`）；必须像 `LogsSnapshot` 一样做缓存按需刷新。
4. **UI 禁用 Emoji**：任何展示文案与按钮中不得出现 Emoji，图标统一使用 `gpui_component::IconName`。
5. **所有弹窗（含更新弹窗）**必须以 `gpui_component::Root::new(..., window, cx)` 作为第一层根包装。

## 3. 新增页面标准流程

1. 在 `crates/ui/src/pages/` 新建页面文件（或拆分子模块保持 `<= 400` 行）。
2. 在 `crates/ui/src/pages/mod.rs` 声明模块。
3. 在 `NavPage` 枚举新增变体。
4. 在 `crates/ui/src/sidebar.rs` 添加导航入口（无 Emoji）。
5. 在 `crates/ui/src/main_window.rs` 添加路由分支（不要自行包滚动容器）。
6. 运行 `powershell -ExecutionPolicy Bypass -File scripts/harness_check.ps1` 验证全部门禁通过。

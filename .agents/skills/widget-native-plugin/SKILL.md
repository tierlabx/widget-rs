---
name: widget-native-plugin
description: 开发、改造或评审 widget-rs 原生 Rust 小组件插件及独立设置弹窗的标准 Runbook。涉及 plugins/* 新建插件、实现 Plugin / WidgetContent trait、WidgetWindow / Root 包装、注册插件到 app、或编写 build_settings_window 时必读。
---

# 原生 Rust 小组件插件开发 Runbook

> 完整设计参考见仓库文档：`docs/插件开发指南.md` 与 `docs/小组件规范.md`。

## 1. 创建与注册清单

1. 插件必须位于 `plugins/<plugin_name>/`，并在以下 3 处正确接入：
   - 根目录 `Cargo.toml` 的 `[workspace.dependencies]`
   - `crates/app/Cargo.toml` 的 `[dependencies]`（推荐可用 `cargo run -p widget-cli -- plugin add <plugin_name> --path ../../plugins/<dir>` 自动注入）
   - [crates/app/src/plugin/registry.rs](../../../crates/app/src/plugin/registry.rs) 的 `// [WIDGET_CLI_INJECT_PLUGINS_END]` 标记之前调用 `pm.register(<crate>::create_plugin());`
2. 依赖红线：`plugins/<plugin_name>/Cargo.toml` 只能依赖 `widget-core` 与基础库，**禁止**依赖 `widget-ui`、`widget-rs` 或其他 `*_plugin`。

## 2. 小组件主窗口实现铁律

1. 视图内容结构体实现 `widget_core::WidgetContent`（提供 `plugin_id()` 与 `drag_label()`）。如需按条件隐藏拖拽条，覆盖 `show_drag_handle()`，**禁止**在插件 `view.rs` 中自行实现编辑模式检测、边框样式切换（`update_window_edit_mode`）或拖拽标题条。
2. `Plugin::spawn_window` 必须遵循以下固定链条：
   ```rust
   let options = widget_core::default_widget_window_options(cx, self.id(), default_bounds);
   // 需要亚克力模糊背景时使用 default_widget_window_options_blurred
   cx.open_window(options, |window, cx| {
       let content = cx.new(|cx| MyWidgetView::new(window, cx));
       let widget_window = cx.new(|_| widget_core::WidgetWindow::new(content));
       cx.new(|cx| gpui_component::Root::new(widget_window, window, cx))
   })
   ```
3. 严禁在 `render()` 中修改全局 `Theme::global_mut`，否则会触发全应用所有窗口无效联动重绘；需要局部前景色/光标色请使用元素级 `.text_color(...)` 或 `gpui_component` 局部样式 API。
4. UI 代码严禁出现任何 Emoji，图标统一使用 `gpui_component::Icon` / `IconName`。

## 3. 插件按需显隐与内存生命周期兼容

- 宿主现在采用**按需开窗、隐藏/关闭即销毁**生命周期（见 `crates/app/src/window/plugin_lifecycle.rs`）：
  - 启动时若插件处于隐藏（`enabled = false`），宿主只会调用 `on_load(cx)` 而不会调用 `spawn_window(cx)`。
  - 用户点击隐藏或卸载时，宿主会销毁该插件窗口并重建时再次调用 `spawn_window(cx)`，且保留原位置。
  - 因此 `Plugin::spawn_window(cx)` 必须是幂等且可重复调用的：后台定时器任务若要跨窗口重建存活可放在 `on_load` 并注册全局状态、在 `on_unload` 清理；随窗口销毁的视图定时器请挂在 View 实体生命周期上（利用 `cx.spawn` 弱引用随 Entity drop 自动退出）。

## 4. 控制面板内嵌设置页规范

- 所有提供设置页的插件**必须**实现 `Plugin::has_settings(&self) -> bool` 与 `Plugin::build_settings_view(&self, window: &mut Window, cx: &mut App) -> Option<AnyView>`，自动注册到控制面板「设置 → 小组件」分组。
- 禁止再创建独立 Win32 设置弹窗，禁止在内嵌设置视图中自建 `.overflow_y_scroll()` 或调用 `win.remove_window()`。
- 页面标题、分区、卡片与行必须复用 `widget_core::settings_page_header()`、`settings_section_header()`、`settings_card()` 与 `settings_row()`，色值从 `widget_core::theme::active_theme(cx).panel` 读取。

## 5. 代码体积与交付验收

- 单文件超过 **400 行**时必须按 `model` / `ui` / `timer` / `tests` 拆分为子模块。
- 交付前运行：`powershell -ExecutionPolicy Bypass -File scripts/harness_check.ps1`。

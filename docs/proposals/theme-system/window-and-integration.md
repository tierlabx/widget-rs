# PROP-003：Win32 DWM 动态材质、热切换与全仓集成

本文档阐述桌面小组件 **真·纯透明热切换** 的 Windows 底层实现、`gpui_component` / `gpui_base` 透明底板重刷守卫、原生 5 插件与 JS 扩展接入规范，以及仓库红线门禁与性能验收标准。

---

## 1. Win32 DWM 动态材质切换（真·纯透明关键攻关）

### 1.1 现有窗口创建机制与瓶颈
当前 `crates/core/src/widget_window.rs` 提供两个窗口选项构造器：
- `default_widget_window_options` → `WindowBackgroundAppearance::Transparent`（纯透明，无模糊）
- `default_widget_window_options_blurred` → `WindowBackgroundAppearance::Blurred`（GPUI 在 Win32 底层对该窗口启用了 DWM Acrylic/Backdrop 模糊）

如果 `todo`、`fences`、`screen_translate` 仍以 `Blurred` 创建窗口，当用户运行时切换到 `pure_transparent` 皮肤时，即使 GPUI 根 `div` 设为 `rgba(0,0,0,0)`，Windows 合成器仍会对整个窗口矩形区域做高斯模糊，呈现一块明显的半透明毛玻璃方块，无法达到参考图二的完全透明浮空效果。

### 1.2 动态切换方案 (`apply_window_surface_mode`)
在 `crates/core/src/window_ops.rs` 中新增按 `HWND` 动态切换 DWM 背景材质的工具函数（无需销毁重建窗口，保持位置、焦点与状态不闪烁）：

1. **切至 `SurfaceMode::PureTransparent` 或 `SurfaceMode::Solid`（关闭模糊）**：
   - **Windows 11（Build 22621+）**：调用 `DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE, 4)` 关闭系统毛玻璃；
   - **Windows 10 / 兼容回退**：通过 `user32.dll` 动态解析 `SetWindowCompositionAttribute`，传入 `ACCENT_STATE = ACCENT_DISABLED (0)` 立即清除 Acrylic 合成效果；
   - 调用 `DwmExtendFrameIntoClientArea(hwnd, &MARGINS { -1, -1, -1, -1 })` 确保 Alpha 通道逐像素透明合成有效。
2. **切至 `SurfaceMode::Blurred`（恢复毛玻璃）**：
   - 优先设置 `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW`（Acrylic）或通过 `SetWindowCompositionAttribute` 启用 `ACCENT_ENABLE_ACRYLICBLURBEHIND (4)`；
   - 若用户关闭了全局 `blur_enabled`，则保持 `ACCENT_DISABLED`，仅靠 GPUI 半透明底色渲染，进一步节省低配集显开销。
3. **新建窗口初始化**：
   - 新增 `default_widget_window_options_themed(cx, plugin_id, default_bounds)`，根据当前 `active_theme(cx).widget.surface_mode` 直接决定初始 `WindowBackgroundAppearance`（`PureTransparent` 使用 `Transparent`，`Blurred` 使用 `Blurred`），新打开的小组件首帧即正确，无闪烁。

> **安全边界**：所有 Win32 FFI 调用严格收口在 `crates/core/src/window_ops.rs` 内部，每处 `unsafe` 附 `// SAFETY:` 注释；各插件 crate 无需新增任何 `unsafe` 代码。

---

## 2. 零重启热切换管线与透明底板守卫 (`apply_theme`)

### 2.1 严格遵守 `no-render-theme-mutation` 门禁
`scripts/harness_check.ps1` 明确禁止在任何 `Render::render` 方法中调用 `Theme::global_mut`。主题切换只允许通过统一的事件回调入口执行：

```rust
/// 在启动初始化、外观设置页交互、系统主题变更回调中调用（严禁在 render() 内调用）
pub fn apply_theme(cx: &mut App, cfg: &ThemeConfig) {
    let sys_dark = read_windows_apps_use_dark_theme();
    let sys_accent = read_windows_accent_color();
    let active = resolver::resolve_theme(cfg, sys_dark, sys_accent);

    // 1. 同步 gpui_component 明暗模式（驱动 Input 光标、文字、滚动条等内置控件）
    let gpui_mode = if active.panel.is_dark {
        gpui_component::ThemeMode::Dark
    } else {
        gpui_component::ThemeMode::Light
    };
    gpui_component::Theme::change(gpui_mode, None, cx);

    // 2. 关键守卫：重刷透明底板，杜绝切主题后桌面透明小组件被刷出不透明底块
    gpui_component::Theme::update(cx, |theme| {
        theme.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);
        theme.tokens.background = gpui::hsla(0.0, 0.0, 0.0, 0.0).into();
    });
    gpui_base::Theme::global_mut(cx).tokens.colors.background = gpui::hsla(0.0, 0.0, 0.0, 0.0);

    // 3. 更新全局语义主题快照
    cx.set_global(active.clone());

    // 4. 通知宿主同步所有已挂载桌面小组件窗口的 Win32 DWM 材质
    sync_all_widget_surfaces(cx, active.widget.surface_mode);

    // 5. 触发全部窗口重绘
    cx.refresh_windows();
}
```

### 2.2 宿主侧回调桥接
沿用 `widget-core` 现有的 `SaveCallback` / `TogglePluginCallback` 模式，在 `crates/core/src/callbacks.rs` 增加 `SyncWidgetSurfacesCallback`，由 `crates/app/src/main.rs` 注册实现，遍历 `WindowManager.widget_windows` 对每个小组件窗口的 `HWND` 应用对应 `SurfaceMode`（若该插件存在 `PluginConfig.theme_override`，则优先使用插件覆盖的材质）。

---

## 3. 全仓组件与插件接入清单

### 3.1 `widget-core` 公共壳层
- `settings_window.rs`：`render_settings_shell`、`render_settings_titlebar`、`settings_card`、`settings_section_header` 增加 `theme: &ThemePalette` 参数（或提供 `_themed` 变体并在内部读取 `active_theme(cx).panel`），所有插件设置弹窗自动换肤。
- `widget_window.rs`：编辑模式拖拽条与高亮边框改读 `active_theme(cx).widget.edit_bar_bg` / `edit_border`。

### 3.2 控制面板 (`crates/ui`)
- 统一在 `crates/ui/src/layout.rs` 与 `components/`（`button`、`toggle` 等）替换为 `active_theme(cx).panel`。
- 逐页清理硬编码色值：`main_window.rs`、`sidebar.rs`、`titlebar.rs`、`dashboard*.rs`、`widgets*.rs`、`settings/*.rs`。
- 在 `pages/widgets_card.rs` 中保留每个插件自身的图标识别色，卡片容器、边框、文字与按钮跟随 `panel` 主题。

### 3.3 原生插件 (`plugins/*`)

| 插件 | 适配重点 | 纯透明模式表现 |
| :--- | :--- | :--- |
| **`plugins/todo`** | 根容器、任务行、完成状态、输入框、进度条接入 `widget` 色板 | 无底板无边框，仅保留极细分割线、高对比任务文字与强调色勾选圆点 |
| **`plugins/fences`** | 标题栏、图标区背景、折叠态与分组容器接入 `widget` 色板 | 隐藏卡片底板，仅展示顶部极简标题与细底线，图标直接悬浮于桌面 |
| **`plugins/screen_translate`** | 桌面历史卡片与 `LookupOverlay` 查词浮层接入主题；`HighlightOverlay` 取词高亮框同步 `accent` | 桌面历史卡片纯透明浮空；**瞬时查词浮层 `LookupOverlay`** 强制使用 `panel` 高可读底板（避免盖在复杂网页/游戏画面上看不清释义） |
| **`plugins/stretchly`** | 倒计时桌面卡片与全屏休息遮罩接入主题 | 倒计时卡片纯透明浮空（类似参考图二番茄钟 `25:00`）；全屏休息提示保持遮罩可读性 |
| **`plugins/sticky`** | 保留用户自选的便签纸颜色体系；工具栏、边框与设置弹窗跟随主题 | 增加「跟随全局纯透明」选项，开启后便签文字直接浮于壁纸上 |

### 3.4 外部 JS 插件 (`crates/core/src/js_plugin/`)
- 在 `js_plugin/runtime.rs` 向 JS 上下文注入只读对象 `globalThis.__widgetTheme`（包含 `skinId`、`isDark`、`surfaceMode`、`bg`、`surface`、`border`、`text`、`muted`、`accent`、`opacity`、`chart`）。
- 主题切换时由 `apply_theme` 触发 `notify_js_theme_changed(&active)`，通知已挂载的 `ShellRoot` 触发重新渲染，使社区 JS 扩展也能零改造成本联动换肤。

---

## 4. Windows 系统深浅色与强调色检测

- **系统深浅色**：通过已引入的 `winreg` 读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`（`0` = Dark，`1` = Light），零额外依赖。
- **系统强调色**：读取 `HKCU\Software\Microsoft\Windows\DWM\ColorizationColor`（ARGB `u32`）转换为 `Rgba`，用于 `AccentChoice::System`。
- **自动跟随**：在 `crates/app/src/lifecycle/mod.rs` 现有低频后台轮询中（仅当 `ThemeMode::System` 或 `AccentChoice::System` 激活时）每 3 秒检查一次注册表值变化，变化时自动调用 `apply_theme(cx)`，零额外常驻线程开销。

---

## 5. 硬红线门禁与验收标准

| 检查项 | 约束与验证方式 |
| :--- | :--- |
| **`max-file-lines`** | 所有新增/修改 `.rs` 文件严格 ≤ 400 行，`harness_check.ps1 -Fast` 通过 |
| **`no-ui-emoji`** | 外观页皮肤名称、角标、微缩预览卡禁止任何 Emoji，统一矢量图标与几何色块 |
| **`no-render-theme-mutation`** | 严禁在 `render()` 内修改 `Theme::global_mut` 或 `ActiveTheme` |
| **`crate-dependency-direction`** | 主题底座完全位于 `widget-core`，`ui` 与 `plugins` 仅单向依赖 `widget-core` |
| **`win-d-guard` / `no-hwnd-bottom`** | DWM 材质切换绝不修改窗口 Z 序或破坏 `Progman` 桌面常驻挂接 |
| **透明底板防泄漏** | 在 14 套皮肤（含浅色与纯透明）之间连续切换，桌面透明小组件不得出现黑色或白色实心底块 |
| **内存与性能基线** | 连续切换 50 次皮肤并静置 15 秒后，无 GDI/DWM 句柄泄漏，宿主稳态内存 ≤ 50MB |

# 提案 PROP-003：全局主题与多风格皮肤系统 (Theme & Skin System)

> **当前状态**：方案评审中 (Review / RFC)  
> **设计参考**：画廊式多风格皮肤选择器（可视化微缩预览 + 皮肤联动主题色）与桌面级纯透明浮空小组件体验  
> **目标架构**：`widget-core` 统一语义主题底座 + `widget-ui` 外观皮肤画廊 + Win32 DWM 动态材质热切换 + 原生/JS 插件全量联动

---

## 1. 提案背景与产品定位

### 1.1 现状痛点
当前 `widget-rs` 在主题与外观层面存在三个明显短板：
1. **全局硬编码单一暗色**：`crates/app/src/main.rs` 启动时固定写死 `ThemeMode::Dark`，控制面板（`crates/ui`）、插件设置壳层（`settings_window.rs`）与 5 个原生插件均散落大量 GitHub Dark 十六进制字面量（`0x0d1117`、`0x161b22`、`0x30363d`），无法切换浅色或个性化风格。
2. **桌面壁纸适配能力不足**：桌面小组件的核心场景是长期与壁纸共存。部分用户偏好厚重毛玻璃卡片，但大量高颜值桌面布局需要 **纯透明无框浮空外观**（零底板、零边框、文字与数据直接悬浮于壁纸之上），当前 `WindowBackgroundAppearance::Blurred` 会强制渲染一块 Acrylic 磨砂矩形，无法实现真正的无框通透感。
3. **外观定制缺乏直觉反馈**：传统下拉框选主题无法直观预览效果，难以让用户一眼感知皮肤的色板、装饰纹路与整体气质。

### 1.2 核心定位
为 `widget-rs` 建立一套 **轻量、零重启热切换、兼顾“风格表达”与“桌面纯透明通透感”** 的全局主题与皮肤系统：

- **内置丰富皮肤库 + 画廊式选肤体验**：在控制面板「设置 → 外观」提供 4 列可视化皮肤画廊，内置 14 套风格鲜明的皮肤（覆盖东方美学、极客终端、印刷纸墨与纯透明浮空），每张卡片实时绘制微缩预览，点选即刻生效并自动同步配套强调色。
- **真正的桌面「纯透明」外观**：不仅将组件背景与边框清零，还通过 Win32 DWM API 动态关闭 Acrylic 模糊层，实现文字、图标、进度条直接悬浮于壁纸之上的无框效果，并提供复杂壁纸可读性兜底（亮字/墨字双变体 + 可选微衬底）。
- **控制面板与桌面小组件双态分流**：当用户启用「纯透明」皮肤时，仅桌面小组件进入无框浮空态，控制面板与插件设置弹窗自动保持深色磨砂底板，确保操作界面始终清晰可读。
- **全生态统一接入**：一次改造 `widget-core` 公共壳层（`WidgetWindow`、`render_settings_shell`）与语义 Token，覆盖控制面板、全部原生插件及外部 `gpui-shell` JS 扩展，并预留本地 JSON 自定义皮肤包扩展能力。

---

## 2. 核心功能特性矩阵

| 功能维度 | 核心特性说明 |
| :--- | :--- |
| **14 套内置皮肤** | 涵盖深空暗黑、纯透明（亮字/墨字）、纸墨、报刊、荧光屏、霓虹、蓝图、樱、山水、青瓷、敦煌、暮色、黑曜 |
| **皮肤画廊 UI** | 独立「外观」设置页，4 列实时绘制缩略图卡片 + 顶部动态风格简介条 + `深色`/`通透`/`双色` 属性角标 |
| **纯透明浮空模式** | 零底板、零外框、Win32 DWM 实时关闭 Acrylic 模糊，退出编辑模式完全隐去窗口轮廓，进入编辑模式临时显形 |
| **双态分流渲染** | `ActiveTheme` 区分 `panel`（应用窗口）与 `widget`（桌面小组件）两套表面参数，防止透明皮肤污染控制面板可读性 |
| **主题色与材质微调** | 切换皮肤自动联动专属强调色，同时支持手动覆盖强调色（含跟随 Windows 系统主题色）、调节小组件不透明度与透明底衬 |
| **系统外观联动** | 支持 `Dark` / `Light` / `System` 三态，自动读取 Windows `AppsUseLightTheme` 与 `DwmGetColorizationColor` |
| **零重启实时热切换** | 切换皮肤、模式或透明度后毫秒级刷新全部窗口（主面板、设置弹窗、所有桌面小组件），并自动守护透明窗口底板不泄漏 |
| **单插件材质覆写** | 支持在 `PluginConfig` 中为单个小组件单独指定皮肤或材质（如顶部保留实心黑底胶囊，侧边一列保持纯透明浮空） |
| **全插件与 JS 透传** | 5 个原生插件接入 `widget_core::active_theme(cx)`；`gpui-shell` 注入只读 `widget.theme` 与变更事件 |
| **自定义 JSON 皮肤** | 扫描 `get_data_dir()/themes/*.json` 加载用户自定义皮肤包，支持一键导出当前皮肤模板 |

---

## 3. 文档导航

本提案按职责拆分为以下 3 份详细设计文档：

- [皮肤库、语义 Token 与配置协议](./skin-catalog-and-tokens.md)
  - 定义 `ThemeConfig`、`ThemeMode`、`SurfaceMode`、`SkinDecoration`、`ThemePalette` 与 `ActiveTheme` 数据模型，给出 14 套内置皮肤的完整色板矩阵、皮肤解析合并管线及本地 JSON 自定义皮肤 Schema。
- [外观画廊 UI 与纯透明渲染架构](./architecture-and-rendering.md)
  - 详述对标参考图的「外观」皮肤画廊布局、GPUI 微缩预览卡绘制规范、纯透明浮空模式下各 UI 元素（文字、分割线、进度条、按钮、编辑态）的渲染规则，以及 `≤ 400` 行模块拆分方案。
- [Win32 DWM 动态材质、热切换与全仓集成](./window-and-integration.md)
  - 详述 Windows DWM 动态开关 Acrylic 模糊的底层实现、`apply_theme` 热切换流程、`gpui_component` / `gpui_base` 透明底板重刷守卫、5 个原生插件与 JS 插件适配清单、系统主题监听以及 `harness_check.ps1` 红线验收标准。

---

## 4. 实施路线图 (Milestones)

### Phase 1：主题底座与真透明 DWM 切换 (Core Foundation)
- [ ] 在 `crates/core/src/theme/` 实现 `ThemeConfig`、`SurfaceMode`、`SkinDecoration`、`ThemePalette`、`ActiveTheme` 及 14 套内置 `SkinSpec` 注册表。
- [ ] 在 `AppConfig` 增加 `#[serde(default)] pub theme: ThemeConfig`，确保旧版 `config.json` 无缝迁移。
- [ ] 在 `crates/core/src/window_ops.rs` 实现 Win32 DWM 材质动态切换（`apply_window_surface_mode`）及 Windows 系统深浅色/强调色读取工具。
- [ ] 实现统一热切换入口 `apply_theme(cx)`（含 `gpui_component::Theme::change` + 透明底板归零守卫 + 全局窗口 DWM 同步 + `cx.refresh_windows()`）。
- [ ] 改造 `crates/core/src/settings_window.rs` 与 `crates/core/src/widget_window.rs` 接入 `active_theme(cx)`。

### Phase 2：「外观」皮肤画廊与控制面板全量换肤 (UI Gallery)
- [ ] 在 `crates/ui/src/pages/settings/` 新增 `SettingsTab::Appearance`（「外观」子页），位于「常用」分组下「通用」之后。
- [ ] 实现 4 列皮肤画廊、GPUI 微缩预览卡、顶部悬停/选中简介条、属性角标、强调色选择器与透明度/纯透明衬底滑块。
- [ ] 清理 `crates/ui`（`main_window`、`sidebar`、`titlebar`、`layout`、所有 `pages/` 与 `components/`）中的硬编码十六进制色值，全量切换至 `active_theme(cx).panel`。

### Phase 3：原生插件与 JS 扩展全面联动 (Ecosystem Integration)
- [ ] `plugins/todo`、`plugins/fences`、`plugins/screen_translate`、`plugins/stretchly` 全量接入 `active_theme(cx).widget`，完整适配普通皮肤与纯透明浮空皮肤。
- [ ] `plugins/sticky` 保留便签纸底色配置，支持跟随全局纯透明模式或仅同步边框/工具栏/设置弹窗主题。
- [ ] 为 `crates/core/src/js_plugin/` 注入 `widget.theme` 快照与 `onThemeChange` 回调，让外部 JS 小组件支持自动换肤。
- [ ] 在 `PluginConfig` 落地单插件 `theme_override` 可选覆盖能力与右键菜单/卡片设置入口。

### Phase 4：自定义皮肤包、系统监听与门禁验收 (Extensibility & Release)
- [ ] 实现 `get_data_dir()/themes/*.json` 扫描加载、格式校验与「导出当前皮肤为 JSON」功能。
- [ ] 接入 Windows 系统深浅色变更检测（`ThemeMode::System` 下无需重启自动切换）。
- [ ] 通过 `scripts/harness_check.ps1` 全门禁（0 warning、单文件 ≤ 400 行、无 UI Emoji、无 `render()` 内主题修改）。
- [ ] 执行内存与帧率回归测试：连续切换 50 次皮肤（含在毛玻璃与纯透明之间反复切换），确认无 D3D11/GDI 句柄泄漏，稳态内存 ≤ 50MB。

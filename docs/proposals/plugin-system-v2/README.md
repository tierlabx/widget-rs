# 提案 PROP-004：插件系统 V2 — 控制面板统一设置中心与 JS 扩展沙箱升级

> **当前状态**：方案评审中 (Review / RFC)  
> **目标架构**：`widget-core` 依赖倒置内嵌视图协议 + `widget-ui` 控制面板自动注册设置菜单 + `gpui-shell` 宿主 SDK 与细粒度权限沙箱  
> **核心原则**：保持「内置 Rust 原生插件 + 外部 QuickJS 沙箱扩展」双轨优势，全面收拢分散的设置弹窗，补齐社区扩展能力与安全边界

---

## 1. 提案背景与痛点

当前 `widget-rs` 已经具备“内置原生插件 + 外部 `gpui-shell` (QuickJS) 扩展”的双轨底座，但在交互体验与扩展生态上仍存在四个核心短板：

1. **小组件设置入口割裂、弹窗体验差**：
   - 目前在首页小组件卡片的“鼠标穿透”按钮旁塞了一个“设置”图标按钮，点击后会通过 `OpenPluginSettingsCallback` 调用 `Plugin::build_settings_window` 弹出一个**独立的 Win32 新窗口**（`todo`、`stretchly`、`screen_translate` 各自维护一套独立弹窗）。
   - 这种设计既让首页快捷操作区显得拥挤，又导致用户在控制面板与多个独立设置小窗之间来回切换，且弹窗标题栏、滚动容器、主题背景与主控制面板割裂。
2. **外部 JS 扩展缺少标准化设置页**：
   - `JsWidgetManifest` 中虽然预留了 `has_settings` 与 `settings` 字段，但 `JsPlugin` 未实现任何设置界面，外部 JS 插件用户只能手动编辑磁盘上的 `config.json` 或 `manifest.json`。
3. **JS 宿主 SDK 能力过薄**：
   - `crates/core/src/js_plugin/runtime.rs` 当前仅向 JS 暴露 `version()`、`app_name()`、`read_config(plugin_id)` 三个只读函数，缺少主题色板同步（`get_theme`）、配置回写（`write_config`）与受控桌面能力，导致外部 JS 插件难以融入全局 14 套皮肤体系，也无法持久化用户状态。
4. **权限隔离与开发体验待补强**：
   - 当前网络域名白名单将所有插件的 `network:<host>` 合并为一份全局白名单，且 `read_plugin_config(plugin_id)` 缺少路径穿越与归属校验，`runtime.rs` 中还硬编码了天气插件业务域名。
   - 外部扩展缺少本地开发目录热重载与独立 `.d.ts` 类型声明，社区开发调试门槛偏高。

---

## 2. 核心设计目标

| 维度 | V2 目标方案 |
| :--- | :--- |
| **统一设置中心** | 移除首页穿透按钮旁的独立设置弹窗按钮；所有 `has_settings() == true` 的原生与 JS 小组件**自动注册**到控制面板「设置 → 小组件」侧边栏分组中，内嵌渲染于主窗口右侧区域，彻底告别多弹窗 |
| **依赖方向合规** | 严格遵循 `core <- ui/plugins <- app` 单向依赖：通过 `widget-core` 定义 `Plugin::build_settings_view` 与 `BuildPluginSettingsViewCallback`，由 `app` 注入、`ui` 按需挂载并缓存 `AnyView` |
| **JS 自动设置表单** | 在 `manifest.json` 扩展 `settings_schema` 声明，宿主自动在控制面板「设置 → 小组件」下为外部 JS 插件生成统一风格的原生设置页并落盘 `config.json` |
| **宿主 SDK 升级** | 补齐 `get_theme()`、`write_config()`、受控 `open_url` / 剪贴板 / 系统通知以及只读系统数据源（CPU/内存/媒体状态），全面遵循 `ActiveTheme` |
| **细粒度安全边界** | 按 `plugin_id` 校验配置读写路径防穿越；去除宿主内天气域名硬编码；网络与敏感权限在安装/启用时显式确认，逐步收紧为插件级能力授权 |
| **开发者体验** | 支持本地开发目录链接（`link`）与文件监听热重载，提供标准 `widget-rs.d.ts` 类型声明与最小模板 |

---

## 3. 文档导航

本提案按职责拆分为两份详细设计文档：

- [控制面板统一设置中心与小组件自动注册方案](./unified-settings-panel.md)
  - 详述如何移除首页独立弹窗按钮、`Plugin::build_settings_view` 依赖倒置协议、`SettingsTab::Plugin(String)` 动态分组与搜索集成、原生插件（`todo`、`stretchly`、`screen_translate`）内嵌迁移，以及 JS 插件 `settings_schema` 自动表单渲染规范。
- [外部 JS 扩展 SDK、安全沙箱与开发体验升级方案](./js-sdk-and-sandbox.md)
  - 详述 `widget-rs` 宿主模块新增 API、主题色板透传、安全权限模型与路径防护、剥离硬编码域名、热重载开发工作流以及受控只读系统数据源设计。

---

## 4. 实施路线图 (Milestones)

### Phase 1：控制面板统一设置中心与原生插件迁移（优先落地）
- [ ] 在 `crates/core/src/lib.rs` 为 `Plugin` trait 新增 `fn build_settings_view(&self, window: &mut Window, cx: &mut App) -> Option<AnyView>`，并在 `crates/core/src/callbacks.rs` 新增 `BuildPluginSettingsViewCallback`。
- [ ] 在 `crates/app/src/main.rs` 注册 `BuildPluginSettingsViewCallback`，根据 `plugin_id` 调度 `PluginManager` 构建设置视图。
- [ ] 升级 `crates/ui/src/pages/settings/menu.rs` 与 `mod.rs`：扩展 `SettingsTab::Plugin(String)`，基于 `PluginList` 自动生成「小组件」动态分组并接入侧边栏搜索。
- [ ] 在 `crates/ui/src/main_window.rs` 维护 `active_plugin_settings: Option<(String, AnyView)>` 缓存，避免切页重渲染丢失输入框焦点，并随主窗口销毁自动释放。
- [ ] 移除 `crates/ui/src/pages/dashboard_widgets.rs` 中穿透按钮旁的弹窗设置按钮；将 `todo`、`stretchly`、`screen_translate` 的设置视图改造为无壳层内嵌组件（复用控制面板 `settings-page-scroll` 与 `active_theme(cx).panel`），废弃旧的独立弹窗入口。

### Phase 2：JS 宿主 SDK 与 Schema 自动设置页
- [ ] 在 `crates/core/src/js_plugin/manifest.rs` 新增 `settings_schema` 声明结构，并为 `JsPlugin` 实现 `build_settings_view`，支持文本、数字、开关、下拉选择、密码/Token 等常见表单控件自动渲染与 `config.json` 落盘。
- [ ] 在 `crates/core/src/js_plugin/runtime.rs` 新增 `get_theme()`、`write_config()`，并加固 `read_plugin_config` / `write_plugin_config` 的 `plugin_id` 合法性校验（禁止 `..` 与路径分隔符）。
- [ ] 清理 `runtime.rs` 中硬编码的高德/和风天气域名扫描逻辑，迁移至各天气扩展的 `manifest.json` 权限声明中。

### Phase 3：权限授权、热重载与受控数据源
- [ ] 在插件市场安装及外部扩展启用流程中展示 `permissions` 清单确认提示，隔离高风险能力（网络域名、剪贴板、通知、打开链接）。
- [ ] 支持外部扩展“本地开发目录”注册与文件变更热重载（自动重新加载 `ShellRuntime` 并刷新对应小组件窗口），随仓库发布 `widget-rs.d.ts`。
- [ ] 按需开放只读系统数据源（CPU/内存/网络速率等），通过 `permissions: ["system:stats"]` 受控授权。

### Phase 4：文档同步与 Harness 门禁验收
- [ ] 更新 `docs/插件开发指南.md`、`docs/en/plugin-development-guide.md` 及 `docs/proposals/README.md` 中的设置页规范（由“独立弹窗”更新为“控制面板自动注册内嵌视图”）。
- [ ] 通过 `scripts/harness_check.ps1` 全部门禁（单文件 `<= 400` 行、无 UI Emoji、遵守 `ui-page-scroll-guard` 与 `crate-dependency-direction`、0 warning）。

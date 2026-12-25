# Plugins 规划与孵化体系 (Plugin Proposals)

<p align="center">
  <a href="../en/proposals/README.md">English</a> | <strong>简体中文</strong>
</p>

本目录用于存放 `widget-rs` 新插件/小组件的功能设计、技术架构预研与实施规划文档，作为新组件从概念到工程落地的统一设计中心。

---

## 1. 提案生命周期 (Proposal Lifecycle)

每个新组件或重构提案按以下阶段推进：

```
[ 1. 概念与提议 (Draft) ] 
       ↓ 
[ 2. 方案评审与技术验证 (RFC / Review) ] 
       ↓ 
[ 3. 核心原型开发 (Prototype) ] 
       ↓ 
[ 4. 正式插件工程落地 (Implementation in plugins/) ] 
       ↓ 
[ 5. 稳定发布 (Release) ]
```

- **Draft**：阐述组件背景、目标痛点、用户交互形态及预期功能点。
- **Review / RFC**：给出详细的技术架构、渲染路径、数据流、状态机以及与 `widget-core` 的集成规范，确保无重复造轮子且符合系统约束。
- **Prototype**：在独立模块或最小实验中验证关键技术可行性（如 Windows API 交互、GPUI 复杂着色器/绘制管线）。
- **Implementation**：正式通过 `widget-cli new-plugin` 脚手架在 `plugins/` 下生成标准 crate 并接入。

---

## 2. 提案目录规范

所有新增小部件规划统一在 `docs/proposals/<plugin-slug>/` 建立独立子目录，并在本文件进行索引登记。

### 目录推荐结构
```text
docs/proposals/<plugin-slug>/
├── README.md                          # 提案总览、定位与实施路线图 (Milestones)
├── architecture-and-rendering.md      # UI 与 GPUI 渲染管线、动效设计方案
├── core-engine.md                     # 核心业务引擎与外部协议交互（根据插件类型选配）
└── window-and-integration.md          # 窗口宿主交互、配置持久化与核心规范遵循
```

---

## 3. 严格遵循的设计与编码红线

在起草与实现新插件提案时，必须严格遵守以下规范：

1. **桌面常驻保护 (Win+D 常驻)**：
   - 必须在窗口生成时挂载至系统 `Progman`，用户按 `Win+D` 时小组件必须保留在桌面上，不能随普通应用最小化。
2. **容器规范封装**：
   - 小部件窗口必须统一使用 `widget_core::WidgetWindow<T>` 容器包装。
   - 严禁在插件内手动编写编辑模式检测、拖拽手柄、窗口边框切换逻辑。
3. **内嵌设置页规范**：
   - 带有设置的插件实现 `Plugin::has_settings` 与 `Plugin::build_settings_view`，复用 `settings_page_header`、`settings_section_header`、`settings_card` 与 `settings_row`，自动注册到控制面板「设置 → 小组件」。
4. **单文件与性能红线**：
   - 任何 Rust 源文件不能超过 400 行，业务逻辑必须模块化拆分。
   - 渲染必须保证 60Hz/120Hz 垂直同步，内存占用控制在 50MB 以内。
5. **UI 页面禁用 Emoji**：
   - 小组件界面呈现中禁止包含 emoji 图标，统一采用矢量路径图标或系统符号。

---

## 4. 当前规划中的组件清单 (Active Proposals)

| 提案编号 | 组件名称 | 目录链接 | 当前阶段 | 核心特色 |
| :--- | :--- | :--- | :--- | :--- |
| _暂无进行中提案。_ | | | | |

---

## 5. 已发布归档提案 (Released Proposals)

> 以下提案已完成工程落地与版本发布，保留文档作为架构决策记录（ADR）与后续迭代参考。

| 提案编号 | 组件名称 | 目录链接 | 当前阶段 | 核心特色 |
| :--- | :--- | :--- | :--- | :--- |
| **PROP-002** | **屏幕指词翻译小组件 (Screen Translate)** | [screen-translate](./screen-translate/README.md) | **Released** | 借鉴 NearWord，全局热键 + 局部高 DPI 截屏 + Windows 原生 WinRT OCR + 原词高亮 + 无焦点悬浮卡片 |
| **PROP-003** | **全局主题与多风格皮肤系统 (Theme & Skin System)** | [theme-system](./theme-system/README.md) | **Released** | 16 套内置皮肤画廊 + 桌面真·纯透明浮空外观（Win32 DWM 动态去模糊）+ 面板/小组件双态分流 + JS 插件主题透传 |
| **PROP-004** | **插件系统 V2：控制面板统一设置中心与 JS 沙箱升级** | [plugin-system-v2](./plugin-system-v2/README.md) | **Implemented** | 移除首页独立设置弹窗、控制面板「设置 → 小组件」自动注册；JS Schema 自动设置页 + 单插件 `Policy` 隔离 + `get_theme`/`write_config`/`system:stats` + Dev Link 热重载 |

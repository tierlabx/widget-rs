# 提案 PROP-002：屏幕指词翻译小组件 (Screen Translate)

> **当前状态**：方案评审中 (Review / RFC)  
> **灵感来源**：[NearWord](https://nearword.app/)（屏幕任意不可选中文本的指词即译与语境释义体验）  
> **目标架构**：Rust + GPUI 原生内置插件（`plugins/screen_translate`） + Windows 原生 WinRT OCR  

---

## 1. 提案背景与产品定位

### 1.1 背景痛点
在游戏、扫描版 PDF、图片文档、客户端软件菜单或视频字幕中遇到生词时，传统划词翻译工具几乎完全失效（文字无法选中/复制），玩家或读者不得不频繁 `Alt+Tab` 切屏手动拼写查词。

现有指词 OCR 工具（如 NearWord）已经证明了“鼠标指向 + 全局热键 + 局部 OCR + 就近浮层释义”的体验极佳，但独立应用在 Windows 上普遍面临两个工程痛点：
- **常驻体验割裂**：独立工具容易额外占一份运行时内存，部分测试版甚至在 Windows 上仍带控制台终端窗口、缺乏安静的托盘后台常驻；
- **体积与内存膨胀**：将 ONNX Runtime 与多语言 PaddleOCR 模型直接内置进主进程，会导致安装包增加数十 MB、推理后常驻内存居高不下，与轻量桌面工具的定位背道而驰。

### 1.2 本组件核心定位
将 NearWord 的“指哪翻哪、不抢焦点”体验，按 `widget-rs` **极轻量、低常驻内存、无终端安静后台** 的工程哲学重构为内置原生插件：

- **双形态联动（隐形全局工具 + 桌面常驻卡片）**：
  - **瞬时查词浮层（Lookup Overlay）**：平时完全隐身，在任意应用（游戏无边框窗口、PDF、网页、IDE）中将鼠标指向目标单词并按下全局热键，**不抢占当前前台焦点**，直接在单词旁边弹出紧凑释义卡片；
  - **桌面小组件本体（`WidgetWindow`）**：挂在桌面 `Progman` 上（`Win+D` 常驻），展示热键启用状态、当前翻译源/语言对与最近查词历史/生词速览，支持一键复查与复制；即使隐藏桌面卡片，只要插件处于加载态，全局热键查词仍可按配置继续工作。
- **零模型体积的端侧 OCR 路线（严守 50MB 内存红线）**：
  - V1 坚持调用 Windows 10/11 系统原生 **WinRT OCR（`Windows.Media.Ocr.OcrEngine`）**，无需捆绑几十 MB 模型文件，离线可用且原生提供 Word 级边界框（`BoundingRect`）；
  - 每次查词按需局部截屏（仅截光标周围小块区域），查词结束或浮层关闭后触发 `widget_core::trim_process_memory()` 归还闲置堆页，确保宿主整体稳态内存不击穿 50MB 红线。
- **本地秒出 + AI 语境异步补全**：
  - 优先查询本地 SQLite 离线词库（如 ECDICT），10ms 级秒出音标与核心释义；
  - 同时复用 `widget_core::http`（基于 WinHTTP，不引入重型异步网络栈）异步请求 OpenAI 兼容接口或本地 Ollama，结合 OCR 提取的整行上下文返回语境解释。

---

## 2. 核心功能特性矩阵

| 功能维度 | 核心特性说明 |
| :--- | :--- |
| **全局热键触发** | 支持自定义全局组合键（默认 `Alt+D`），触发瞬间采集光标物理坐标与前台窗口标题 |
| **高 DPI 局部截屏** | 复用 `widget_core::monitor` 多屏与缩放底座，仅截取光标周围固定逻辑区域（如 `640x180`），不持续录屏、不落盘临时文件 |
| **端侧原生 OCR** | 调用 Windows 内置 `Windows.Media.Ocr.OcrEngine`，离线识别中/英/日/韩等已安装系统语言，启动自动检测可用语言包 |
| **精准光标命中** | 将 OCR Word 边界框还原到屏幕坐标，优先命中包含光标的词框，其次按像素阈值取最近词，同时提取所在行上下文 |
| **双轨查词引擎** | 本地 SQLite 词典秒出基础释义 + 可选在线/本地大模型 API 异步返回语境翻译，单源失败不影响另一源展示 |
| **无焦点悬浮卡片** | `WS_EX_NOACTIVATE \| WS_EX_TOPMOST \| WS_EX_TOOLWINDOW` 置顶弹出，不切出游戏或阅读器；边缘自动翻折防溢出 |
| **桌面历史小组件** | 标准 `WidgetWindow<T>` 封装，展示开关状态、最近查词记录、生词收藏与手动输入框，支持 `Win+D` 桌面常驻 |
| **独立设置弹窗** | 遵循 `render_settings_shell` 规范，配置热键、OCR 语言、本地词库路径、AI API Endpoint/Key/Model 与浮层自动关闭策略 |
| **硬红线合规** | 严格满足单文件 ≤ 400 行、UI 禁用 Emoji、单向 Crate 依赖、`Root::new` 包装与 `harness_check.ps1` 全门禁 |

---

## 3. 文档导航

本提案按职责拆分为以下 3 份详细设计文档：

- [OCR 识别与双轨翻译引擎](./ocr-and-translate-engine.md)
  - 阐述全局热键监听、多屏高 DPI 坐标换算、GDI 局部截屏、WinRT OCR 管道、光标命中算法、本地 SQLite 词库 + WinHTTP 语境翻译，以及未来可选 Sidecar 扩展边界。
- [双形态 UI 架构与 GPUI 渲染设计](./architecture-and-rendering.md)
  - 阐述桌面小组件卡片（`WidgetWindow`）与瞬时悬浮查词卡片（`LookupOverlay`）的视图设计、状态流、屏幕边缘防溢出布局、独立设置弹窗及 ≤ 400 行模块拆分规划。
- [窗口宿主集成、持久化与门禁合规](./window-and-integration.md)
  - 阐述无焦点 Overlay 的 Win32 子类化方案（对照 `plugins/stretchly/src/overlay.rs`）、按需生命周期兼容、配置与历史存储 Schema、`harness_check.ps1` 门禁核对与内存验收基线。

---

## 4. 实施路线图 (Milestones)

### Phase 1：原型验证与核心链路闭环 (Prototype)
- [ ] 验证 `plugins/screen_translate` 内最小化引入 `windows` crate（仅启用 `Media_Ocr` / `Graphics_Imaging` / `Storage_Streams`）对编译时间与 Release 体积的影响。
- [ ] 实现全局热键监听线程 + `GetCursorPos` + 局部 GDI `BitBlt` 截屏（含多屏混合 DPI 单元测试）。
- [ ] 打通 WinRT `OcrEngine` 识别与光标坐标命中单词算法（含中英混排、标点剥离与边界回退单测）。

### Phase 2：无焦点悬浮窗与双轨查词 (MVP)
- [ ] 基于 `gpui` + Win32 `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW` 实现不抢焦点的 `LookupOverlay` 窗口及边缘防溢出定位。
- [ ] 接入本地 SQLite 离线词库查询与 `widget_core::http` 异步上下文翻译（支持自定义 OpenAI 兼容端点）。
- [ ] 实现浮层自动关闭策略（按 `Esc`、点击浮层外区域、失活/移出延时关闭）。

### Phase 3：桌面小组件本体与设置弹窗 (Integration)
- [ ] 使用 `WidgetWindow<T>` + `gpui_component::Root::new` 实现桌面常驻小组件（热键开关、状态指示、最近查词历史、一键复制/收藏）。
- [ ] 使用 `render_settings_shell` / `settings_card` 实现独立设置弹窗，支持热键修改、系统 OCR 语言检测提示与 API 配置。
- [ ] 接入 `AppConfig.plugin_data` 配置持久化与独立历史 SQLite 库，在 `on_unload` 完整释放热键与全局状态。

### Phase 4：性能压测与门禁交付 (Release)
- [ ] 运行 `scripts/harness_check.ps1` 达成 0 error、0 warning、全量测试通过。
- [ ] 运行 `scripts/bench_memory.ps1 -RunRustBench` 验证连续查词 20 次并静置 30 秒后的内存回落，确保宿主稳态内存 ≤ 50MB。
- [ ] 补充中英文档与常见问题说明（高 DPI、UIPI 管理员权限窗口、游戏无边框窗口模式与 Windows 语言包安装指引）。

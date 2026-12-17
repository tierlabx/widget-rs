# 双形态 UI 架构与 GPUI 渲染设计

本文档定义 `PROP-002`（`screen_translate`）的桌面小组件本体、无焦点悬浮查词卡片、独立设置弹窗的交互布局、GPUI 状态同步方式以及模块拆分规范。

---

## 1. 双形态 UI 职责边界

与普通纯桌面展示型小组件不同，`screen_translate` 采用 **“常驻桌面卡片 + 瞬时悬浮查词浮层”** 双形态协同（架构上参考 `plugins/stretchly` 的 `view.rs` + `overlay.rs` 模式）：

| 窗口形态 | 宿主归属 | 生命周期 | 核心职责 |
| :--- | :--- | :--- | :--- |
| **桌面小组件本体** (`TranslateWidget`) | 经 `WidgetWindow<T>` + `Root::new` 挂载至桌面 `Progman` | 随用户在控制面板中显隐（隐藏即销毁） | 展示热键状态开关、快速手动查词入口、最近查词历史/生词本列表、一键复制与打开设置 |
| **瞬时查词浮层** (`LookupOverlay`) | 独立顶层无焦点窗口（`WS_EX_NOACTIVATE \| WS_EX_TOPMOST \| WS_EX_TOOLWINDOW`） | 按热键按需创建/显示，关闭或失活即销毁释放 GPU 表面 | 紧贴目标单词弹出，优先秒出词典音标与释义，异步渐进补全 AI 语境解释与整句翻译 |
| **独立设置弹窗** (`TranslateSettingsView`) | 经 `default_settings_window_options` + `render_settings_shell` 打开 | 从控制面板设置入口按需打开 | 配置全局热键、OCR 语言包检测、本地词库路径、AI 接口参数与浮层关闭策略 |

---

## 2. 桌面小组件本体设计 (`view.rs`)

### 2.1 默认尺寸与布局
- 默认窗口尺寸：`300 x 220`（逻辑像素），支持通过 `WidgetWindow` 统一编辑模式拖拽与调整大小，使用 `default_widget_window_options_blurred` 获得与 `widget-rs` 一致的亚克力磨砂质感。
- 严格遵循 `WidgetContent` 约定：
  - `plugin_id() -> "screen_translate_widget"`
  - `drag_label() -> "屏幕查词"`
  - 禁止在 `view.rs` 中自行实现编辑模式边框切换、拖拽条或全局 `Theme::global_mut` 修改。
- 图标全部采用 `gpui_component::Icon` / `IconName`（如 `IconName::Search`、`IconName::Copy`、`IconName::Star`、`IconName::Settings`），**严禁出现任何 Emoji**。

### 2.2 卡片内部结构
```text
┌──────────────────────────────────────────────┐
│ [图标] 屏幕查词          [Alt+D 运行中] [开关] │  <- 顶部状态栏（含热键状态指示灯）
├──────────────────────────────────────────────┤
│ [ 手动输入单词回车查词...             ] [查]  │  <- 紧凑单行补查入口（可选折叠）
├──────────────────────────────────────────────┤
│ 最近查词                              [仅生词] │
│  • ephemeral   短暂的，瞬息的     [复制][星标] │
│  • heuristic   启发式的           [复制][星标] │
│  • resilient   有弹性的，能复原的 [复制][星标] │
└──────────────────────────────────────────────┘
```

- 点击历史条目可在桌面组件下方或浮层中展开查看当时的完整语境句与释义；
- 点击复制按钮直接写入系统剪贴板并给出轻量视觉反馈（图标切换为 `IconName::Check` 维持 1.2 秒，不弹系统通知打扰）。

---

## 3. 瞬时无焦点悬浮查词卡片 (`overlay.rs`)

### 3.1 视觉与信息层级
浮层追求“扫一眼即懂、不遮挡原文、不抢焦点”：
- 宽度固定在 `320px ~ 360px`（逻辑像素），高度按内容自适应并设上限 `300px`（超出时内部内容区滚动）。
- 信息严格按加载速度分层渲染：
  1. **头部栏**：命中单词（加粗）+ 音标 + 操作按钮（复制、星标收藏、钉住浮层、关闭）；
  2. **词典速查区（< 10ms 立显）**：离线 SQLite 词库的简明中文/英文释义（最多 3~4 行）；
  3. **AI 语境区（异步加载）**：加载中显示简洁单行占位骨架，返回后显示“当前句中的准确含义”与折叠/展开的整句翻译；失败时显示简短原因与重试按钮；
  4. **原文语境脚标（可折叠）**：单行截断展示 OCR 提取到的原句，并高亮目标词，方便用户核对 OCR 是否认错。

### 3.2 屏幕边缘防溢出定位算法
浮层默认弹出在目标单词物理框 `anchor_phys_rect` 的**正下方**（间距 `8px * scale`），并通过 `widget_core::monitor` 获取当前显示器的物理 `work_area` 进行四向防溢出校正：
1. **纵向翻转**：若 `anchor.bottom + gap + popup_h > work_area.bottom`，自动翻转至单词**正上方**（`anchor.top - gap - popup_h`）；若上下均不足，则贴近 `work_area` 边界并限制最大高度。
2. **横向收拢**：默认左对齐 `anchor.left`，若右侧超出 `work_area.right`，向左平移贴齐 `work_area.right - margin`；若左侧超出，贴齐 `work_area.left + margin`。
3. **跨屏安全**：始终以光标所在显示器的 `work_area` 为界，绝不横跨两个不同 DPI 的显示器。

### 3.3 自动关闭与防误关策略
- **默认自动关闭**：
  - 按下 `Esc` 立即关闭；
  - 鼠标点击浮层外部区域时关闭；
  - 可选开启“鼠标移出浮层后延时 600ms 关闭”。
- **钉住模式（Pin）**：点击浮层头部“钉住”图标后暂停自动关闭，方便在游戏/文档旁对照阅读较长释义，再次点击或按 `Esc` 释放。

---

## 4. 状态同步与单向数据流

借鉴 `plugins/stretchly/src/lib.rs` 的全局快照模式，避免在 `render()` 中跨 Entity 借用：

```rust
/// 查词浮层的只读渲染快照（Global）
#[derive(Clone, Default)]
pub struct LookupOverlaySnapshot {
    pub seq: u64,
    pub visible: bool,
    pub pinned: bool,
    pub word: String,
    pub context_line: String,
    pub dict_state: LoadState<DictEntry>,
    pub ai_state: LoadState<ContextExplain>,
    pub anchor_phys_rect: Option<widget_core::Rect>,
}
impl gpui::Global for LookupOverlaySnapshot {}

/// 最近历史版本号，驱动桌面小组件局部刷新
pub struct HistoryRevision(pub u64);
impl gpui::Global for HistoryRevision {}
```

- 后台热键线程完成截屏与 OCR 后，仅通过异步通道回主线程更新 `LookupOverlaySnapshot` 并打开/刷新 `LookupOverlay`；
- 浮层内部操作（复制、收藏、重试 AI、关闭）通过轻量 Action 回调写回插件状态与 SQLite，再递增 `HistoryRevision` 通知桌面卡片刷新（若桌面卡片当前处于挂载态）。

---

## 5. 独立设置弹窗设计 (`settings_view.rs`)

严格复用 `widget_core::render_settings_shell`、`settings_section_header` 与 `settings_card`，分为 4 个清晰分区：

1. **热键与触发**：
   - 启用/禁用全局热键查词开关；
   - 组合键选择（修饰键 `Alt` / `Ctrl+Shift` / `Win+Shift` + 主键）；
   - 后台常驻选项：桌面小组件隐藏时是否保持全局热键生效。
2. **OCR 识别引擎**：
   - 自动列出 `OcrEngine::AvailableRecognizerLanguages()` 检测到的已安装系统语言（默认 `Auto` / `en-US` / `zh-Hans` / `ja`）；
   - 缺失语言包提示卡片（说明在 Windows“设置 → 时间和语言 → 语言和区域”添加对应语言包即可离线识别）；
   - 截屏范围档位（紧凑 `480x140` / 标准 `640x180` / 宽语境 `800x220`）。
3. **词典与 AI 语境**：
   - 本地离线词典状态（已就绪 / 未配置路径 / 一键打开数据目录）；
   - AI 语境开关、OpenAI 兼容 Base URL、Model 名称、API Key（脱敏输入）与连通性测试按钮。
4. **悬浮窗行为**：
   - 鼠标移出自动关闭开关与延时滑块；
   - 浮层最大宽度与字号档位（紧凑 / 标准 / 舒适）。

---

## 6. 模块与文件拆分规划（严守 ≤ 400 行红线）

为保证 `scripts/harness_check.ps1` 的 `max-file-lines`（单文件 ≤ 400 行）门禁一次通过，插件 crate `plugins/screen_translate/src/` 按单一职责拆分如下：

```text
plugins/screen_translate/
├── Cargo.toml                  # 仅依赖 widget-core、gpui、rusqlite、windows-sys、最小 feature windows
└── src/
    ├── lib.rs                  # Plugin trait 实现、Global 快照定义、on_load / on_unload 生命周期
    ├── config.rs               # 插件配置结构体、序列化默认值、与 AppConfig.plugin_data 同步
    ├── hotkey.rs               # Win32 RegisterHotKey 后台消息循环线程与防抖调度
    ├── capture.rs              # GDI BitBlt 局部截屏、高 DPI 裁切与资源 RAII 释放
    ├── ocr.rs                  # OcrBackend trait、WinRT OcrEngine 实现与光标命中取词算法
    ├── ocr_tests.rs            # 光标命中、标点清洗、边界回退与多屏裁切单元测试
    ├── dict.rs                 # 本地 SQLite 离线词库只读查询与词形回退
    ├── ai_client.rs            # 基于 widget_core::http 的 AI Context 异步请求与 JSON 解析
    ├── history.rs              # 查词历史 & 生词本 SQLite 持久化读写
    ├── overlay.rs              # LookupOverlay GPUI 视图与无焦点 Win32 子类化控制
    ├── overlay_layout.rs       # 屏幕边缘防溢出位置计算（纯逻辑 + 单元测试）
    ├── view.rs                 # TranslateWidget 桌面小组件本体（实现 WidgetContent）
    └── settings_view.rs        # 独立设置弹窗（复用 render_settings_shell）
```

每个文件职责边界清晰，预计单文件均控制在 **120 ~ 320 行** 之间，留有充分余量。

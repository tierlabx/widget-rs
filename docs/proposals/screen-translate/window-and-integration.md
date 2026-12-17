# 窗口宿主集成、持久化与门禁合规规范

本文档定义 `PROP-002`（`screen_translate`）如何与 `widget-rs` 现有窗口宿主、Win32 样式体系、按需生命周期、配置持久化及 `scripts/harness_check.ps1` 门禁体系无缝集成。

---

## 1. 两类窗口的 Win32 策略隔离

`widget-rs` 存在严格的 `Win+D` 桌面常驻不变量，而查词浮层属于临时顶层工具窗口，两者必须明确隔离、互不污染：

### 1.1 桌面小组件本体 (`TranslateWidget`)
- **完全遵循标准路径**：在 `Plugin::spawn_window` 中调用 `widget_core::default_widget_window_options_blurred` + `WidgetWindow::new(content)` + `gpui_component::Root::new(...)`。
- 宿主 `crates/app/src/window/manager.rs` 自动完成 `find_desktop_owner_hwnd()` 挂载与 `Win+D` 保护，插件代码**不直接触碰 `Progman` 或 `WorkerW`**。

### 1.2 瞬时悬浮查词卡片 (`LookupOverlay`)
- **不挂载桌面宿主**：浮层必须盖在游戏、PDF、浏览器等任意前台窗口之上，属于临时顶层工具窗，生命周期由插件内部管理（与 `plugins/stretchly/src/overlay.rs` 一致）。
- **核心 Win32 样式（防止抢焦点与切出全屏/无边框游戏）**：
  - 扩展样式：`WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`（不激活前台焦点、置顶、不在任务栏与 `Alt+Tab` 列表显示）；
  - 窗口样式：`WS_POPUP`（移除 `WS_CAPTION | WS_THICKFRAME | WS_BORDER | WS_SYSMENU`，避免系统标题栏与不可见缩放缝隙）；
  - 定位显示：`SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED)`；
  - 鼠标消息防激活：参考 `stretchly/src/overlay.rs` 的安全子类化模式（带 `WM_NCDESTROY` 自动还原原 `WndProc` 与清理全局 Map），在 `WM_MOUSEACTIVATE` 中返回 `MA_NOACTIVATE`——用户既能点击浮层里的“复制/收藏/关闭”按钮，又不会把焦点从背后的游戏或阅读器抢走。
- **严禁使用 `HWND_BOTTOM`**：隐藏或销毁浮层时直接关闭 GPUI 窗口（触发 Surface 与显存释放），绝不触碰 `HWND_BOTTOM`。

---

## 2. 插件按需生命周期兼容 (`on_load` / `spawn_window` / `on_unload`)

`widget-rs` 宿主已采用“按需开窗、隐藏即销毁”机制（`crates/app/src/window/plugin_lifecycle.rs`），`screen_translate` 按以下策略完美兼容：

| 宿主钩子 | 触发时机 | `screen_translate` 行为 |
| :--- | :--- | :--- |
| `on_load(cx)` | 应用启动且插件已启用时（即使桌面卡片当前隐藏也会调用） | 读取 `AppConfig.plugin_data["screen_translate_widget"]`；初始化全局快照 `LookupOverlaySnapshot`；若配置开启热键，则启动 `RegisterHotKey` 后台线程 |
| `spawn_window(cx)` | 用户显示桌面小组件或首次开窗时（可被多次幂等调用） | 创建 `TranslateWidget` 桌面卡片，从 `HistoryRevision` 与历史 SQLite 加载最近 20 条记录；**不重复注册热键** |
| 桌面卡片隐藏/销毁 | 用户在控制面板隐藏小组件时 | `TranslateWidget` 视图实体 Drop；若配置允许“隐藏卡片后保留热键”，热键线程继续待命，否则暂停热键监听 |
| `on_unload(cx)` | 用户卸载/禁用插件或应用退出时 | 向热键线程发退出信号并 `UnregisterHotKey`；关闭活跃 `LookupOverlay`；清空全局快照与缓存句柄；调用 `widget_core::trim_process_memory()` |

---

## 3. 配置与数据持久化设计

### 3.1 插件配置（存入宿主 `AppConfig.plugin_data`）
键名：`"screen_translate_widget"`，复用宿主现有配置读写与持久化通路，不新建冗余配置文件：

```json
{
  "hotkey_enabled": true,
  "keep_hotkey_when_hidden": true,
  "hotkey_modifiers": ["Alt"],
  "hotkey_key": "D",
  "ocr_language": "auto",
  "capture_preset": "standard",
  "dict_db_path": "",
  "ai_enabled": false,
  "ai_base_url": "https://api.openai.com/v1",
  "ai_model": "gpt-4o-mini",
  "ai_api_key": "",
  "auto_close_on_leave": false,
  "auto_close_delay_ms": 600,
  "overlay_max_width": 340
}
```

### 3.2 查词历史与离线词库（独立 SQLite 文件）
存放目录：`widget_core::get_data_dir().join("screen_translate")`，与宿主配置库分离，避免频繁查词写入影响主程序配置库锁竞争：
- `history.db`：
  ```sql
  CREATE TABLE IF NOT EXISTS lookup_history (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      word TEXT NOT NULL,
      phonetic TEXT,
      dict_summary TEXT,
      ai_summary TEXT,
      context_line TEXT,
      source_app TEXT,
      starred INTEGER NOT NULL DEFAULT 0,
      created_at INTEGER NOT NULL
  );
  CREATE INDEX IF NOT EXISTS idx_history_created ON lookup_history(created_at DESC);
  CREATE INDEX IF NOT EXISTS idx_history_starred ON lookup_history(starred, created_at DESC);
  ```
- `dict.db`（可选离线词库）：只读打开，用户可随时替换或删除，无文件时优雅降级为仅显示 OCR 原文 + 在线翻译。

---

## 4. 插件注册点与 Crate 依赖边界

正式进入 Implementation 阶段时，仅需在以下 3 处标准注册点接入，**零反向依赖**：
1. 根 `Cargo.toml` 的 `[workspace.dependencies]` 增加 `screen_translate_plugin = { path = "plugins/screen_translate", version = "0.12.1" }`；
2. `crates/app/Cargo.toml` 的 `[dependencies]` 增加 `screen_translate_plugin.workspace = true`；
3. `crates/app/src/plugin/registry.rs` 的 `// [WIDGET_CLI_INJECT_PLUGINS_END]` 之前注入 `pm.register(screen_translate_plugin::create_plugin());`。

**依赖方向自检**：
- `plugins/screen_translate` **仅依赖** `widget-core`、`gpui`、`gpui-component`、`raw-window-handle`、`rusqlite`、`serde`、`serde_json`、`windows-sys` 及最小 feature 的 `windows`；
- **严禁依赖** `widget-ui`、`widget-rs` 或任何其他 `*_plugin`。

---

## 5. `scripts/harness_check.ps1` 全门禁合规核对表

| 门禁 ID | 约束说明 | PROP-002 合规保障 |
| :--- | :--- | :--- |
| `max-file-lines` | 所有 `.rs` 文件 ≤ 400 行 | 已规划拆分为 13 个单一职责文件，单测独立放 `ocr_tests.rs` 等 |
| `no-ui-emoji` | UI 与插件界面源码禁 Emoji | 全部使用 `gpui_component::IconName` 矢量图标与纯文本状态标签 |
| `no-hwnd-bottom` | 禁 `HWND_BOTTOM` | 浮层隐藏直接关闭窗口，桌面卡片置顶切换统一走 `widget_core::set_window_always_on_top` |
| `win-d-guard` | 桌面宿主挂载与 `QuitMode::Explicit` | 不改动 `crates/app` 桌面宿主不变量；`LookupOverlay` 独立管理不干涉 `Progman` |
| `plugin-window-wrappers` | `plugins/*/src/lib.rs` 含 `WidgetWindow::new` 与 `Root::new` | `TranslateWidget` 在 `lib.rs` 的 `spawn_window` 严格采用标准双层包装 |
| `no-render-theme-mutation` | 禁止 `Theme::global_mut` | 浮层与桌面卡片全部使用局部样式 API（`.bg(...)` / `.text_color(...)`） |
| `crate-dependency-direction` | 单向依赖 `core <- plugins <- app` | `plugins/screen_translate/Cargo.toml` 仅依赖 `widget-core` 与基础库 |
| `cargo-fmt` / `clippy` / `test` | 零警告、全测试通过 | 为坐标裁切、光标命中、边缘防溢出、词形清洗补充纯 Rust 单元测试 |

---

## 6. 性能与内存验收基线

交付前必须通过 `scripts/bench_memory.ps1 -RunRustBench` 验证并满足以下红线：
- **静默空闲态**（开启插件、未触发查词）：宿主额外常驻内存增量 **≤ 3 MB**，CPU 占用 **0.0%**（热键线程纯阻塞等待 `GetMessageW`，零轮询）；
- **单次查词响应延迟**：截屏 + WinRT OCR + 本地 SQLite 词典首屏出词 **≤ 120 ms**（P95）；
- **查词后内存回落**：连续触发 20 次查词并关闭浮层静置 30 秒后，经 `trim_process_memory()` 回收，宿主总工作集内存保持在 **50 MB 红线以内**；
- **已知系统边界文档化**：明确说明 UIPI 权限隔离（管理员权限游戏需同权运行或切普通权限）、DirectX 独占全屏需切无边框窗口化、Windows OCR 语言包安装路径。

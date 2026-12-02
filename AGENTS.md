# widget-rs 仓库级 AI 研发导航（Harness Entry）

> 本文件作为跨 Agent 工具的**唯一仓库入口地图**。保持精简，详细开发规程放在 `.agents/skills/`（按需加载）与 `docs/` 中，红线约束由 `scripts/harness_check.ps1` 机械校验。

## 1. 项目概览与 Crate 单向分层

`widget-rs` 是基于 `gpui-kit`（GPUI + Direct3D 11 / DirectComposition）构建的 Windows 轻量桌面小组件宿主程序（内置 Rust 插件 + QuickJS `gpui-shell` 动态扩展）。

```text
crates/app  (主程序入口、SQLite 配置、Win32 窗口/桌面宿主、托盘生命周期)
   ├──▶ crates/ui        (控制面板：main_window / layout / pages / components)
   ├──▶ plugins/*        (内置小组件：sticky / todo / stretchly / fences)
   └──▶ crates/core      (公共基座：Plugin trait、WidgetWindow、设置壳、JsPlugin、显示器与回调)
crates/cli               (独立脚手架与 Conventional Commits 版本发布工具)
```

- **单向依赖红线**：`crates/core` 绝不反向依赖 `ui` / `app` / `plugins`；`crates/ui` 绝不依赖 `app` / `plugins`；`plugins/*` 之间绝不互相依赖，仅允许依赖 `widget-core`。

## 2. 高频研发命令速查

```powershell
# 1. 秒级静态架构与红线门禁（改动代码后首选先跑一次）
powershell -ExecutionPolicy Bypass -File scripts/harness_check.ps1 -Fast

# 2. 完整交付门禁（含 8 项静态检查 + fmt --check + clippy -D warnings + 全量 test）
powershell -ExecutionPolicy Bypass -File scripts/harness_check.ps1

# 3. 内存与性能基线对比（Release 双阶段稳态内存 + Rust bench_* 基准）
powershell -ExecutionPolicy Bypass -File scripts/bench_memory.ps1 -RunRustBench

# 4. 构建（Windows 下建议带 -j 2，防止链接并发内存峰值触发页文件 os error 1455）
cargo build -p widget-rs -j 2
cargo build --release -j 2
```

## 3. 不可违背的 6 条硬红线（均有机械门禁对应）

| 红线约束 | 关键要求 | 对应门禁标识 |
| :--- | :--- | :--- |
| 单文件上限 | 任何 `.rs` 文件严禁超过 **400 行** | `max-file-lines` |
| UI 禁用 Emoji | `crates/ui/src`、`plugins/*/src` 与桌面窗口壳代码禁止 emoji | `no-ui-emoji` |
| Win+D 与内存寿命 | 必须经 `find_desktop_owner_hwnd()` 挂桌面；禁 `DestroyWindow(owner)`；使用 `QuitMode::Explicit` | `win-d-guard` |
| 禁 `HWND_BOTTOM` | 取消置顶必须用 `widget_core::set_window_always_on_top(hwnd, false)`（`HWND_NOTOPMOST`） | `no-hwnd-bottom` |
| 小组件/弹窗包装 | 所有小组件窗口必须用 `WidgetWindow::new` + `gpui_component::Root::new` | `plugin-window-wrappers` |
| 单向依赖与滚动隔离 | 禁止跨层反向依赖；`pages/*.rs`（除 `settings/mod.rs`）禁自加滚动；禁 `render` 内改全局 `Theme` | `crate-dependency-direction` / `ui-page-scroll-guard` / `no-render-theme-mutation` |

- **提交禁忌**：未获得用户明确确认功能正常前，**绝对不要执行 `git commit`**。
- **插件注册位置**：内置插件 crate 需同时加入 `Cargo.toml`、`crates/app/Cargo.toml` 与 `crates/app/src/plugin/registry.rs`（`// [WIDGET_CLI_INJECT_PLUGINS_END]` 标记之前）。

## 4. 按需阅读地图（Progressive Disclosure）

### 仓库级 Skills（`.agents/skills/`）
- 开发/修改**原生 Rust 小组件或插件设置弹窗** → 读取 `.agents/skills/widget-native-plugin/SKILL.md`
- 修改 **Win32 窗口样式、Win+D 常驻、Z 序隔离、进程常驻内存** → 读取 `.agents/skills/widget-win32-window/SKILL.md`
- 开发/修改**控制面板页面、组件、滚动或主题样式** → 读取 `.agents/skills/widget-control-panel-ui/SKILL.md`

### 核心文档与关键文件索引
- 架构总览与设计：[docs/架构设计.md](docs/架构设计.md) · [docs/小组件规范.md](docs/小组件规范.md)
- 插件与扩展指南：[docs/插件开发指南.md](docs/插件开发指南.md) · [docs/JS插件开发指南.md](docs/JS插件开发指南.md)
- Win32 核心不变量测试：[crates/app/src/window/platform/tests.rs](crates/app/src/window/platform/tests.rs)
- 主窗口与插件按需生命周期：[crates/app/src/window/manager.rs](crates/app/src/window/manager.rs) · [crates/app/src/window/plugin_lifecycle.rs](crates/app/src/window/plugin_lifecycle.rs)

## 5. 交付前闭环自检

1. 完成任意代码或配置文件修改后，先运行 `scripts/harness_check.ps1 -Fast` 排查静态违规。
2. 交付前必须运行完整 `scripts/harness_check.ps1`（`0` error、`0` warning、全测试通过）。
3. 涉及窗口或内存生命周期改动时，额外运行 `scripts/bench_memory.ps1 -RunRustBench` 并对比基线。

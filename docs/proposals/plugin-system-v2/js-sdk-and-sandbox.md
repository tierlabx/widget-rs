# PROP-004 详细设计：外部 JS 扩展 SDK、安全沙箱与开发体验升级

> 本文档聚焦 `crates/core/src/js_plugin/` 外部 QuickJS 扩展层，目标是在不牺牲安全沙箱边界的前提下，让外部 JS 小组件具备接近原生插件的视觉融合度、持久化能力与开发流畅度。

---

## 1. 宿主 SDK 能力补齐（`widget-rs` JS 模块）

当前 `crates/core/src/js_plugin/runtime.rs` 仅暴露 `version()`、`app_name()`、`read_config(plugin_id)`。V2 建议按“默认只读安全 + 显式权限分级”扩展为以下标准模块声明（同步生成 `widget-rs.d.ts`）：

```ts
declare module "widget-rs" {
  export interface WidgetThemeSnapshot {
    skin_id: string;
    is_dark: boolean;
    surface_mode: "solid" | "blurred" | "pure_transparent";
    bg_base: string;
    bg_card: string;
    border: string;
    accent: string;
    text_primary: string;
    text_secondary: string;
    text_muted: string;
    radius_card: number;
    radius_control: number;
    font_family: string;
  }

  /** 基础只读元信息（无需额外权限） */
  export function version(): string;
  export function app_name(): string;

  /** 主题联动：读取当前小组件语义色板，使外部插件融入 16 套皮肤与纯透明浮空态 */
  export function get_theme(): WidgetThemeSnapshot;

  /** 插件私有配置读写：强制限定在当前插件自身目录的 config.json */
  export function read_config(plugin_id: string): string;
  export function write_config(plugin_id: string, json: string): boolean;

  /** 受控桌面交互（需在 manifest.json permissions 显式声明） */
  export function open_url(url: string): boolean;           // 需 "desktop:open_url"，仅允许 http/https
  export function write_clipboard(text: string): boolean;   // 需 "desktop:clipboard_write"
  export function notify(title: string, body: string): boolean; // 需 "desktop:notify"
}
```

### 主题实时联动机制
- `WidgetWindow<T>` 现已订阅全局 `ActiveTheme` 并在切肤时触发 `self.content` 的 `cx.notify()`。
- 对 `JsWidgetContent` 而言，只需在渲染或主题版本递增时将最新的 `WidgetThemeSnapshot` 同步给 JS 视图（或在 JS 渲染函数内调用 `get_theme()` 读取最新快照），即可零重启实现与原生小组件一致的实时换肤。

---

## 2. 安全边界加固（修复当前 3 处隐患）

### 2.1 配置读写路径穿越防护
- **现状问题**：`read_plugin_config(plugin_id)` 直接 `base_dir.join(plugin_id)`，如果恶意或错误脚本传入 `../..` 或带 `\` / `/` 的路径，可能越界读取其他目录文件。
- **加固方案**：
  1. 封装 `validate_plugin_id(id: &str) -> bool`：仅允许 `[a-zA-Z0-9_-]`，严禁空串、`.`、`..`、`/`、`\` 及盘符冒号。
  2. 写入 `config.json` 时限制单文件最大体积（如 `256 KB`）并校验合法 JSON，采用临时文件 + `rename` 原子写盘，防止配置损坏。
  3. 在加载每个 JS 插件时，利用 `gpui-shell 0.12.0` 原生 `Policy` 机制为每个插件绑定独立冻结的 `Capabilities` 与 `HostModule("widget-rs")`，实现插件间域名白名单、配置读写与桌面能力零串权。
4. Windows 平台使用 `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` 实现对已有 `config.json` 的原子覆盖替换。

### 2.2 权限模型规范化与去硬编码
- **清理宿主业务耦合**：移除 `runtime.rs` 中写死的高德、和风天气域名列表以及 `.qweatherapi.com` 字符串扫描逻辑；将所需域名明确写回对应天气插件的 `manifest.json` 的 `permissions` 字段中。
- **标准化权限声明格式**：
  - `network:<host>`：仅放行明确主机名（拒绝 `*` 通配符、拒绝 `localhost` / 内网私有段除非用户二次确认）。
  - `desktop:open_url`：仅放行 `http://` 与 `https://` 协议，严禁 `file://`、`cmd:`、`ms-msdt:` 等本地执行协议。
  - `desktop:clipboard_write` / `desktop:notify`：桌面轻交互能力。
  - `system:stats`：只读系统指标数据源。
- **用户知情确认**：在插件市场安装或本地导入新外部扩展时，若 `permissions` 非空，在卡片或确认弹窗中以中文可读列表展示其请求的域名与桌面权限，用户确认后才加入允许集合。

---

## 3. 开发者体验升级（借鉴 Herdr 的低摩擦工作流）

Herdr 的插件生态之所以开发体验顺滑，核心在于“本地目录直接链接 + 零重编译即时生效”。`widget-rs` 可按以下三步补齐：

1. **本地开发目录链接（Dev Link）**：
   - 在用户数据目录维护 `dev_extensions.json`（记录本地开发的绝对目录路径列表），`extension_loader.rs` 扫描扩展时合并加载，开发者无需反复把代码拷贝到 `AppData`。
2. **文件监听热重载（Hot Reload）**：
   - 仅当存在本地开发目录（或用户在插件管理页手动点击“重载脚本”）时启用轻量文件修改时间检测，检测到 `main.js` / `manifest.json` 变化后自动重建对应小组件视图，无需重启整个 `widget-rs` 进程。
3. **标准 SDK 类型包与脚手架**：
   - 在 `docs/templates/js-widget-starter/` 提供开箱即用的最小模板（含 `manifest.json`、`main.js`、`widget-rs.d.ts`），确保 VS Code 零配置获得完整补全与类型提示。

---

## 4. 受控只读系统数据源（安全替代进程外 Shell）

相较于 Herdr 允许插件直接执行任意本地 Shell 命令，`widget-rs` 坚持**不向第三方 JS 暴露任意进程执行（`exec`/`spawn`）**，而是通过宿主统一采集、只读推送的方式覆盖高频桌面小组件需求：

| 权限标识 | 暴露数据 | 典型小组件场景 |
| :--- | :--- | :--- |
| `system:stats` | CPU 使用率、内存占用、上/下行网速（1s 节流快照，多插件共享同一采集源） | 极简系统监控条、任务栏伴侣 |
| `system:media`（远期） | Windows SMTC 当前播放曲名、歌手、播放状态 | 桌面悬浮歌词 / 音乐胶囊 |

这种设计既守住了“不执行任意外部命令”的沙箱底线，又能用极低的系统开销支撑最受欢迎的桌面小组件类型。

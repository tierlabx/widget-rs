# Widget-RS JavaScript 插件开发指南 (基于 GPUI Shell 架构)

<p align="center">
  <a href="en/js-plugin-guide.md">English</a> | <strong>简体中文</strong>
</p>

本文档面向希望使用 JavaScript 编写桌面小组件的开发者。`widget-rs` 集成了 `gpui-kit` 生态官方的 **GPUI Shell** 扩展系统，允许开发者在无需搭建 Rust 编译环境的情况下，通过轻量级 JavaScript 脚本（ES Modules + 原生 QuickJS JIT 执行环境）声明式构建桌面小组件。

---

## 1. 架构理念与特性

- **原生渲染，零 DOM 开销**：区别于传统 Electron 或 WebView 方案，GPUI Shell 的 JavaScript 引擎直接运行在高性能嵌入式 QuickJS 虚拟机中，脚本通过声明式 `View` 类与构建链，直接映射为 GPUI 顶层 GPU 原生元素。
- **完整的 JavaScript 执行能力**：支持 ES Module、类面向对象继承、计算属性、循环迭代、条件分支、事件处理 (`on_click`) 以及原生定时器 (`cx.timer.every`)。
- **继承核心窗口能力**：自动享受 `widget-rs` 的 Win32 穿透、`Win+D` 桌面绑定常驻、毛玻璃透明背景、置顶层级控制以及拖拽移动能力。

---

## 2. 插件目录结构

一个小组件扩展为一个独立的文件夹，放置在扩展根目录下。标准目录结构如下：

```text
extensions/
└── my_widget/
    ├── manifest.json     # 插件统一元数据与窗口配置（必需）
    ├── main.js           # 业务逻辑与 View 渲染入口（必需）
    ├── jsconfig.json     # 编辑器 IDE 智能提示与类型检查配置（推荐）
    ├── gpui-kit.d.ts     # gpui-kit 全局类型定义文件（推荐）
    └── icon.png          # 插件图标（可选，支持 .png 或 .svg）
```

---

## 3. 配置文件 `manifest.json`

用于定义小组件在 `widget-rs` 控制面板中的呈现方式、脚本入口与窗口样式（同时向下兼容旧版 `widget.json`）：

```json
{
  "id": "my_custom_widget",
  "name": "我的自定义小组件",
  "version": "1.0.0",
  "author": "Your Name",
  "description": "基于 GPUI Shell 架构的桌面小组件",
  "entry": "main.js",
  "icon": "clock",
  "window": {
    "width": 310.0,
    "height": 92.0,
    "transparent": true,
    "blurred": true
  }
}
```

> **说明**：
> - 脚本入口字段支持 `"entry": "main.js"` 或 `"main": "main.js"`。
> - `jsconfig.json` 为编辑器类型支持文件，不参与插件运行时加载。

---

## 4. 脚本入口 `main.js`

扩展通过默认导出一个继承自 `gpui-kit` 的 `View` 类来构建界面。

### 核心生命周期与 API

- **`init(props, cx)`**：组件初始化生命周期，用于初始化内部状态、注册定时器或异步数据监听。
- **`render(cx)`**：渲染函数，返回通过 `h_flex()`、`v_flex()`、`div()` 等构建的原生节点树。
- **`cx.notify()`**：当状态变更时触发此方法，通知 GPUI 进行高效差异重绘。
- **`cx.timer.every(interval_ms, callback)`**：注册周期定时器任务。

### 示例代码

```javascript
import { View, div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";

export default class DigitalClock extends View {
  init(_props, cx) {
    this.hoursMinutes = "--:--";
    this.seconds = "00s";
    this.date = "--/--";
    this.updateTime();

    // 每秒更新时间状态并通知 GPUI 刷新
    this.timer = cx.timer.every(1000, () => {
      this.updateTime();
      cx.notify();
    });
  }

  updateTime() {
    const now = new Date();
    const pad = (n) => String(n).padStart(2, "0");
    this.hoursMinutes = `${pad(now.getHours())}:${pad(now.getMinutes())}`;
    this.seconds = `${pad(now.getSeconds())}s`;

    const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    this.date = `${pad(now.getMonth() + 1)}/${pad(now.getDate())} ${weekdays[now.getDay()]}`;
  }

  render(_cx) {
    return h_flex()
      .w_full()
      .h_full()
      .px(16)
      .py(12)
      .gap(16)
      .items_center()
      .justify_between()
      .bg("#0f172a65")
      .rounded(16)
      .border(1)
      .border_color("#ffffff18")
      .child(
        div()
          .text_size(38)
          .font_bold()
          .text_color("#f8fafc")
          .child(this.hoursMinutes)
      )
      .child(
        v_flex()
          .gap(6)
          .justify_center()
          .child(
            h_flex()
              .px(6)
              .py(2)
              .rounded(6)
              .bg("#00d99222")
              .border(1)
              .border_color("#00d99244")
              .child(
                div()
                  .text_size(11)
                  .font_bold()
                  .text_color("#00d992")
                  .child(this.seconds)
              )
          )
          .child(
            div()
              .text_size(11)
              .text_color("#94a3b8")
              .child(this.date)
          )
      );
  }
}
```

---

## 5. 常用样式链式方法说明

GPUI Shell 提供了与原生 GPUI 完全对齐的链式样式调用方法：

### 布局与尺寸
- `.w_full()` / `.h_full()` / `.size_full()`：填满父级宽高
- `.flex_1()`：占用剩余弹性空间
- `.px(val)` / `.py(val)` / `.p(val)`：内边距
- `.gap(val)`：Flex 子项间距
- `.items_center()` / `.justify_center()` / `.justify_between()`：对齐方式

### 背景与边框
- `.bg(hex_or_token)`：背景颜色（支持带透明度的 HEX，如 `"#0f172a65"`）
- `.rounded(radius)`：圆角半径（像素）
- `.border(width)`：边框粗细
- `.border_color(hex_or_token)`：边框颜色

### 字体与排版
- `.text_size(size)`：字体大小（像素）
- `.font_bold()` / `.font_normal()` / `.font_weight(weight)`：字重设置
- `.text_color(color)`：文字颜色

---

## 6. 宿主 SDK、权限隔离与自动设置页 (V2)

### 6.1 `widget-rs` 宿主模块
每个 JS 扩展运行在独立的 `gpui-shell` `Policy` 沙箱内，可通过 `import { ... } from "widget-rs"` 调用：
- 基础元信息（免权限）：`version()`、`app_name()`、`get_theme()`（返回当前 16 套皮肤与透明模式语义色板快照）。
- 私有配置读写（严格限定当前插件目录 `config.json`，上限 256 KB，原子写盘）：`read_config(plugin_id?)`、`write_config(json)` 或 `write_config(plugin_id, json)`。
- 显式权限能力（需在 `manifest.json` 的 `permissions` 中声明）：
  - `network:<host>`：放行指定公网域名（拒绝通配符 `*`、`localhost` 与内网私有段）。
  - `desktop:open_url`：允许 `open_url(url)`（仅限 `http://` / `https://`）。
  - `desktop:clipboard_write`：允许 `write_clipboard(text)`。
  - `desktop:notify`：允许 `notify(title, body)` 发送系统通知。
  - `system:stats`：允许 `get_system_stats()` 读取 1 秒节流缓存的 CPU、内存与运行时长。

### 6.2 `settings_schema` 自动设置页
在 `manifest.json` 中设置 `"has_settings": true` 并提供 `settings_schema` 数组（支持 `text`、`number`、`boolean`、`select`、`secret`），宿主会自动在控制面板「设置 → 小组件」生成原生表单并落盘 `config.json`。

完整类型声明与最小示例模板位于 [docs/templates/js-widget-starter/](templates/js-widget-starter/)。

---

## 7. 插件存放目录与调试

### 扩展目录位置
`widget-rs` 会自动扫描并监视以下目录：
1. **本地开发链接目录（Dev Link，优先加载并启用热重载 Watcher）**：通过控制面板「小部件库 → 链接开发目录」添加。
2. **用户目录**：`%APPDATA%/tierlabx/widget-rs/extensions/`
3. **本地目录**：程序执行目录下的 `./extensions/`

### 在控制面板中调试与管理
1. 打开 `widget-rs` 控制面板，切换到 **小部件库**。
2. 点击顶部的分类标签 **JS 扩展**，即可筛选所有由 JavaScript 编写的外部扩展。
3. 点击右上角的 **链接开发目录** 选择本地源码目录，宿主将自动开启 `main.js` 变更监听热重载（约 200ms 生效）；也可以点击 **打开扩展目录** 直接打开用户扩展文件夹。
4. 在单个扩展卡片右上角可点击 **重载脚本**，或点击 **刷新市场** 重新扫描全部扩展。

---

## 8. 发布与上架到插件市场

如果你希望将自己的 JS 扩展分享给所有 `widget-rs` 用户，请参阅 [插件上架指南](插件上架指南.md) 完成打包、SHA-256 校验与 Pull Request 提交。

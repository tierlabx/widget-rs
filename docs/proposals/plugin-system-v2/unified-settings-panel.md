# PROP-004 详细设计：控制面板统一设置中心与小组件自动注册

> 本文档详细定义如何将分散的独立小组件设置弹窗全面收编至控制面板「设置」页面，实现“有设置的小组件自动注册、统一滚动与主题、零弹窗割裂”的体验。

---

## 1. 现状问题与交互重构

### 1.1 现状交互链路
- 首页卡片（`crates/ui/src/pages/dashboard_widgets.rs`）在“置顶 / 鼠标穿透”按钮旁放置了一个“设置”按钮。
- 点击后触发 `OpenPluginSettingsCallback` → `Plugin::build_settings_window(cx)` → 打开一个新的独立 Win32 窗口，由 `widget_core::render_settings_shell` 自建标题栏和滚动区。
- 痛点：
  1. 首页卡片操作按钮过多，且“设置”属于低频配置项，不应与“穿透/置顶”这类高频窗口态开关挤在一起。
  2. 独立设置窗口破坏了控制面板单窗口心智，多插件配置时窗口四散，且独立窗口还需要额外维护 D3D11 表面与关闭回收。
  3. 外部 JS 插件没有现成的设置 UI，用户无法在界面里配置 API Key 或城市等参数。

### 1.2 目标交互体验
1. **清理首页操作栏**：移除 `dashboard_widgets.rs` 中穿透按钮旁的设置弹窗按钮，首页卡片只保留“开关显示 / 置顶 / 鼠标穿透”等即时窗口状态控制。
2. **控制面板「设置」自动注册**：
   - 在控制面板左侧导航切到「设置」后，设置侧边栏在现有「通用」「快捷键」「关于」分组之外，新增**「小组件」**动态分组（置于「通用」之后、「快捷键」之前）。
   - 系统自动扫描当前已加载（`loaded == true`）且 `has_settings == true` 的全部原生插件与外部 JS 扩展，按名称注册为该分组下的子菜单项（例如：`待办清单`、`护眼提醒`、`屏幕查词`、`天气时钟`）。
   - 若没有任何已加载插件声明设置项，则自动隐藏「小组件」分组，保持界面极简。
3. **侧边栏搜索联动**：
   - 在设置顶部搜索框输入插件名称、ID 或描述关键词（如“翻译”、“OCR”、“护眼”、“todo”），可直接命中并过滤出对应的小组件设置项。
4. **统一右侧承载区**：
   - 点击任意小组件设置项后，在 `crates/ui/src/pages/settings/mod.rs` 的 `settings-page-scroll` 滚动容器中直接内嵌渲染该插件的设置界面，自动继承主面板的 `active_theme(cx).panel` 色板、圆角、字体与统一内边距（`p(px(24.0))`）。

---

## 2. 依赖倒置架构设计（严守 `core <- ui/plugins <- app`）

`widget-rs` 的 Harness 门禁强制约束 `crates/ui` **严禁**反向依赖 `plugins/*`。因此控制面板加载插件设置视图必须通过 `widget-core` 完成依赖倒置：

```text
crates/ui (MainWindow / SettingsPage)
    │ 调用全局回调 BuildPluginSettingsViewCallback(plugin_id, window, cx)
    ▼
crates/core (Plugin trait + BuildPluginSettingsViewCallback)
    ▲ 由启动入口注册闭包，内部查询 PluginManager
    │
crates/app (main.rs / PluginManager)
    │ 分发给具体原生插件或 JsPlugin
    ▼
plugins/* 或 crates/core/src/js_plugin
    └─ 返回 Option<AnyView>（内嵌 GPUI 视图实体）
```

### 2.1 `widget-core` 协议变更

1. **`Plugin` Trait（`crates/core/src/lib.rs`）**：
   ```rust
   pub trait Plugin: Send + Sync {
       // ... 现有方法保持不变 ...

       /// 该插件是否提供设置页面（返回 true 时自动注册到控制面板「设置 → 小组件」分组）
       fn has_settings(&self) -> bool {
           false
       }

       /// 构建内嵌于控制面板设置页的视图组件（由主窗口统一提供滚动容器与页面边距）
       fn build_settings_view(&self, _window: &mut Window, _cx: &mut App) -> Option<AnyView> {
           None
       }
   }
   ```
   - 迁移完成后移除 `build_settings_window(&self, cx: &mut App)` 与 `OpenPluginSettingsCallback`（以及无其他引用时的 `default_settings_window_options` / `render_settings_shell`）。

2. **全局回调（`crates/core/src/callbacks.rs`）**：
   ```rust
   /// 按 plugin_id 构建内嵌于控制面板的插件设置视图
   pub struct BuildPluginSettingsViewCallback(
       pub std::sync::Arc<dyn Fn(&str, &mut Window, &mut App) -> Option<AnyView>>,
   );
   impl Global for BuildPluginSettingsViewCallback {}
   ```

3. **宿主注册（`crates/app/src/main.rs`）**：
   ```rust
   cx.set_global(widget_core::BuildPluginSettingsViewCallback(
       std::sync::Arc::new(move |plugin_id: &str, window: &mut Window, cx: &mut App| {
           let plugin = cx
               .try_global::<PluginManager>()
               .and_then(|pm| pm.get_plugins().iter().find(|p| p.id() == plugin_id).cloned())?;
           plugin.build_settings_view(window, cx)
       }),
   ));
   ```

---

## 3. 控制面板设置菜单与视图缓存设计

### 3.1 `SettingsTab` 与动态菜单（`crates/ui/src/pages/settings/menu.rs`）
- 将 `SettingsTab` 扩展为：
  ```rust
  #[derive(Clone, PartialEq, Eq, Debug)]
  pub enum SettingsTab {
      General,
      Appearance,
      Logs,
      Shortcuts,
      About,
      Update,
      Plugin(String), // 存放 plugin_id
  }
  ```
- `collapsed_groups` 与 `anim_tokens` 由 `[bool; 3]` / `[u32; 3]` 扩展为 `[bool; 4]` / `[u32; 4]`，索引分布：
  - `0`：通用（启动与常规、外观与主题、运行日志）
  - `1`：小组件（动态渲染所有 `loaded && has_settings` 的插件）
  - `2`：快捷键（操作指南）
  - `3`：关于（版本与免责、软件更新）
- 插件卸载或关闭（`loaded == false`）时，若当前 `settings_tab == SettingsTab::Plugin(id)`，自动回退至 `SettingsTab::General` 并清空缓存视图，避免空页面或悬空状态。

### 3.2 `MainWindow` 视图实例缓存（防止重渲染丢焦点）
- 插件设置视图通常持有 `Entity<InputState>`（如 `screen_translate` 的 API Key 输入框、`todo` 的标签与提醒输入），因此**严禁在 `render()` 中每次重建 `AnyView`**。
- 在 `MainWindow` 中增加字段：
  ```rust
  pub active_plugin_settings: Option<(String, AnyView)>,
  ```
- 点击侧边栏某个小组件设置项（事件处理器中拥有 `window: &mut Window` 与 `cx: &mut Context<Self>`）时：
  1. 若 `active_plugin_settings` 缓存的 `plugin_id` 与目标一致，直接复用。
  2. 否则调用 `BuildPluginSettingsViewCallback(target_id, window, cx)` 构建新视图并存入缓存，同时切换 `self.settings_tab = SettingsTab::Plugin(target_id)`。
- 切离插件设置或关闭控制面板销毁 `MainWindow` 时，缓存的 `AnyView` 随结构体一并 Drop，零内存残留。

### 3.3 统一渲染规范与红线合规
- **严守 `ui-page-scroll-guard`**：所有内嵌插件设置视图**不得**自建 `.overflow_y_scroll()` 或外层标题栏，统一由 `settings-page-scroll` 托管纵向滚动。
- **禁止调用 `win.remove_window()`**：内嵌视图运行在主控制面板窗口内，保存按钮严禁调用 `win.remove_window()`（否则会直接销毁控制面板主窗口），统一改为保存并展示内联提示文案。
- **顶部标题对齐**：每个插件设置视图顶部统一使用 `settings_page_header(title, subtitle)`，下方使用 `settings_section_header` + `settings_card` + `settings_row`，色值全部读取 `widget_core::theme::active_theme(cx).panel`，确保浅色/深色/16 套皮肤全量一致。

---

## 4. 现有原生插件与外部 JS 插件迁移清单

### 4.1 原生插件迁移（3 个）
| 插件 | 现状文件 | 迁移改造要点 |
| :--- | :--- | :--- |
| `plugins/todo` | `src/settings/view.rs` | 去掉 `render_settings_shell` 外壳与独立滚动，改为返回纯内容列；实现 `Plugin::build_settings_view` 返回 `AnyView::from(view)` |
| `plugins/stretchly` | `src/settings_view.rs` | 去掉弹窗外壳，统一接入 `active_theme(cx).panel`，实现 `build_settings_view` |
| `plugins/screen_translate` | `src/settings_view.rs` + `settings_view_widgets.rs` | 去掉 `render_settings_shell`，将硬编码暗色 `rgb(0xe6edf3)` / `rgb(0x21262d)` 替换为 `active_theme(cx).panel`，实现 `build_settings_view` |

### 4.2 外部 JS 插件 Schema 自动设置页
在 `manifest.json` 中支持可选的 `settings_schema` 数组：

```json
{
  "id": "weather-clock",
  "name": "天气时钟",
  "has_settings": true,
  "settings_schema": [
    { "key": "city", "label": "城市名称", "type": "text", "default": "上海", "placeholder": "如：北京 / Shanghai" },
    { "key": "api_key", "label": "和风天气 API Key", "type": "secret", "default": "" },
    { "key": "unit", "label": "温度单位", "type": "select", "options": ["celsius", "fahrenheit"], "default": "celsius" },
    { "key": "show_seconds", "label": "显示秒数", "type": "boolean", "default": true }
  ]
}
```

- `crates/core/src/js_plugin/` 新增 `settings_view.rs`（`<= 400` 行）：
  - 当 `manifest.has_settings == true` 且 `settings_schema` 非空时，`JsPlugin::build_settings_view` 自动构建标准原生表单视图。
  - 表单读取当前插件目录下的 `config.json`（缺失字段回退至 `manifest.settings` 与 `default`）。
  - 用户点击“保存”后原子写入该插件私有 `config.json`，并向对应 JS 运行时派发配置变更通知，实时生效。

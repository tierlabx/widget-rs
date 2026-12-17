# PROP-003：皮肤库、语义 Token 与配置协议

本文档定义 `widget-rs` 全局主题与皮肤系统的数据模型、语义 Token 集合、14 套内置皮肤色板规范以及自定义 JSON 皮肤包协议。

---

## 1. 持久化配置模型 (`ThemeConfig`)

所有主题设置统一持久化在 `widget_core::AppConfig` 的 `theme` 字段中，全部使用 `#[serde(default)]` 确保老版本 `config.json` 零报错升级：

```rust
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ThemeConfig {
    /// 当前选中的皮肤 ID（默认 "github_dark"，对应内置或自定义 JSON 皮肤）
    #[serde(default = "default_skin_id")]
    pub skin_id: String,

    /// 明暗模式（仅对支持双态的皮肤生效；专属深色皮肤强制深色）
    #[serde(default)]
    pub mode: ThemeMode,

    /// 用户手动覆盖强调色；None 表示跟随当前皮肤自带强调色
    #[serde(default)]
    pub accent_override: Option<AccentChoice>,

    /// 桌面小组件背景不透明度（0.0 ~ 1.0，普通皮肤默认 0.85；纯透明皮肤忽略并固定 0.0）
    #[serde(default = "default_widget_opacity")]
    pub widget_opacity: f32,

    /// 是否允许普通半透明皮肤启用 Windows Acrylic 毛玻璃模糊
    #[serde(default = "default_true")]
    pub blur_enabled: bool,

    /// 纯透明皮肤下的文字微衬底深度（0.0 ~ 0.30，默认 0.0，复杂亮壁纸下可调高增强可读性）
    #[serde(default)]
    pub transparent_scrim: f32,

    /// 是否对装饰纹路（蓝图网格、荧光屏扫描线、角标）启用绘制
    #[serde(default = "default_true")]
    pub decorations_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AccentChoice {
    Preset(String),   // "emerald" | "sky" | "amber" | "violet" | "coral" | "crimson"
    System,           // 跟随 Windows DwmGetColorizationColor
    CustomHex(String),// "#RRGGBB"
}
```

### 单插件覆盖扩展 (`PluginConfig`)
在 `widget_core::PluginConfig` 中新增可选覆盖字段，支持“全局纯透明 + 个别小组件实心胶囊”或反之的混搭桌面布局：

```rust
#[serde(default)]
pub theme_override: Option<PluginThemeOverride>,

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginThemeOverride {
    pub skin_id: Option<String>,
    pub surface_mode: Option<SurfaceMode>,
    pub opacity: Option<f32>,
}
```

---

## 2. 材质与装饰枚举

```rust
/// 窗口底层表面材质，决定 Win32 DWM 模糊状态与容器底板行为
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMode {
    /// 不透明实底（适合控制面板、设置弹窗、纸墨/报刊/黑曜）
    Solid,
    /// 半透明 + Windows Acrylic 毛玻璃模糊（默认桌面小组件风格）
    #[default]
    Blurred,
    /// 真·纯透明无框浮空：关闭 DWM 模糊、零背景、零边框、文字悬浮壁纸
    PureTransparent,
}

/// 皮肤视觉微装饰（用于画廊缩略图与桌面小组件背景层）
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkinDecoration {
    #[default]
    None,
    /// 蓝图：极淡工程正交网格 + 四角直角定位线
    BlueprintGrid,
    /// 荧光屏：极细 CRT 水平扫描线 + 顶部微光
    Scanline,
    /// 报刊/黑曜：四角极简直角取景框
    CornerFrame,
    /// 樱/暮色/山水：顶部或底部极淡氛围渐变光晕
    AmbientGlow,
}
```

---

## 3. 紧凑语义 Token (`ThemePalette` 与 `ActiveTheme`)

为满足 MSVC Debug 栈帧安全（参见 `crates/app/build.rs`）并保持 60Hz/120Hz 零开销读取，`ThemePalette` 严格控制为纯 `Copy` 紧凑结构体（约 360 字节），通过 `cx.global::<ActiveTheme>()` 只读访问：

```rust
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub surface_mode: SurfaceMode,
    pub decoration: SkinDecoration,

    // 表面层
    pub bg_base: Rgba,         // 窗口底层背景（PureTransparent 下为透明或微衬底）
    pub bg_sidebar: Rgba,      // 侧边栏底色
    pub bg_surface: Rgba,      // 卡片/区块底色（PureTransparent 下 alpha = 0）
    pub bg_elevated: Rgba,     // 悬浮层/弹窗/输入框底色
    pub bg_hover: Rgba,        // 悬停高亮底色

    // 边框与分割线
    pub border: Rgba,          // 主边框（PureTransparent 下 alpha = 0）
    pub border_subtle: Rgba,   // 内部分割线（PureTransparent 下保留极细半透明线）

    // 文字层
    pub text_primary: Rgba,    // 主标题与正文
    pub text_secondary: Rgba,  // 副标题与辅助说明
    pub text_muted: Rgba,      // 弱化时间戳、占位符
    pub text_on_accent: Rgba,  // 强调色按钮/胶囊上的反色文字

    // 强调与状态语义色
    pub accent: Rgba,          // 主强调色（默认随皮肤，可被用户覆写）
    pub accent_soft: Rgba,     // 强调色弱底（10%~18% alpha）
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,

    // 图表 / 多色数据条（供画廊微缩预览、进度条、标签徽章复用）
    pub chart: [Rgba; 5],

    // 装饰与编辑态
    pub decoration_tint: Rgba, // 网格/扫描线/角标着色
    pub edit_bar_bg: Rgba,     // 编辑模式拖拽条底色
    pub edit_border: Rgba,     // 编辑模式高亮边框
}
```

### 双态分流容器 `ActiveTheme`
```rust
#[derive(Clone, Debug)]
pub struct ActiveTheme {
    pub skin_id: SharedString,
    pub skin_name: SharedString,
    pub is_dark: bool,
    /// 控制面板与插件设置弹窗专用色板（保证永远不为 PureTransparent）
    pub panel: ThemePalette,
    /// 桌面小组件专用色板（完整承载 PureTransparent / Blurred / opacity）
    pub widget: ThemePalette,
}

impl Global for ActiveTheme {}
```

**关键设计原则**：
- 当选中 `pure_transparent` 时，`widget.surface_mode == SurfaceMode::PureTransparent`（无底板、无边框、关模糊），而 `panel` 自动映射到高可读性的深空磨砂底板（`bg_base: #0d1117`, `bg_surface: #161b22`），确保控制面板与设置窗始终清晰可交互。
- 当选中 `pure_transparent_ink`（浅壁纸墨字版）时，`widget` 采用深墨高对比字色 + 无底板，`panel` 自动映射到浅色清霜面板（`#f6f8fa` / `#ffffff`）。

---

## 4. 内置 14 套皮肤完整规格表

每套内置皮肤由静态 `SkinSpec` 描述，包含 `id`、`name`、`tagline`（顶部简介条文案）、`badge`（角标：`深色` / `通透` / `双色`）、`default_surface`、`decoration` 以及基准色板：

| # | `id` | 名称 | 角标 | 默认材质 | 装饰 | 主底色 / 卡片色 | 主文字 / 强调色 | 风格简介 (`tagline`) |
| :-: | :--- | :--- | :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | `github_dark` | 深空暗黑 | 深色 | `Blurred` | `None` | `#0d1117` / `#161b22` | `#e6edf3` / `#00d992` | 经典深空暗黑与翡翠点缀，默认工作台风格 |
| 2 | `pure_transparent` | 纯透明 | 通透 | `PureTransparent` | `None` | `transparent` / `transparent` | `#ffffff` / `#38bdf8` | 极简无框，高对比亮字直接悬浮于深色壁纸之上 |
| 3 | `pure_transparent_ink` | 纯透明·墨 | 通透 | `PureTransparent` | `None` | `transparent` / `transparent` | `#111827` / `#2563eb` | 极简无框，深墨字色专为浅色或纯白壁纸打造 |
| 4 | `paper_ink` | 纸墨 | 双色 | `Solid` | `None` | 浅 `#f7f5f0`/`#ffffff`；深 `#1a1917`/`#24221f` | 浅 `#1f1d1a`/`#2d6a4f`；深 `#ece7df`/`#74c69d` | 暖白纸面与松烟墨色，安静克制的阅读排版 |
| 5 | `newspaper` | 报刊 | 双色 | `Solid` | `CornerFrame` | 浅 `#f3ece1`/`#faf6ef`；深 `#211c17`/`#2b251f` | 浅 `#241c15`/`#b83b2a`；深 `#ede3d5`/`#e06c55` | 复古暖褐纸面与朱红徽标，印刷级报刊质感 |
| 6 | `phosphor` | 荧光屏 | 深色 | `Solid` | `Scanline` | `#07110b` / `#0c1a12` | `#86efac` / `#22c55e` | 深黑底配翡翠荧光与细扫描线，经典 CRT 终端感 |
| 7 | `neon` | 霓虹 | 深色 | `Blurred` | `AmbientGlow` | `#0f0a1a` / `#181129` | `#f5e8ff` / `#ec4899` | 暗夜紫底与高饱和品红青色，赛博都市霓虹光感 |
| 8 | `blueprint` | 蓝图 | 深色 | `Solid` | `BlueprintGrid` | `#0c2340` / `#112d52` | `#e6f1ff` / `#f59e0b` | 工程制图深蓝网格与直角取景框，精密仪器美学 |
| 9 | `sakura` | 樱 | 双色 | `Blurred` | `AmbientGlow` | 浅 `#fdf2f5`/`#ffffff`；深 `#1f1419`/`#2b1c23` | 浅 `#3b1d28`/`#e11d68`；深 `#fce7f0`/`#f472b6` | 柔和樱粉微光与绯红点缀，轻盈通透的春日气息 |
| 10 | `shanshui` | 山水 | 深色 | `Blurred` | `AmbientGlow` | `#13181a` / `#1c2326` | `#dde6e8` / `#5eead4` | 水墨远山灰青层次，低饱和沉静耐看 |
| 11 | `celadon` | 青瓷 | 深色 | `Blurred` | `None` | `#0e1b1b` / `#152626` | `#dcf0ee` / `#2dd4bf` | 幽暗青釉底色配天青冷玉高光，温润雅致 |
| 12 | `dunhuang` | 敦煌 | 深色 | `Solid` | `AmbientGlow` | `#1c1410` / `#281d17` | `#f5e6d3` / `#e86a33` | 岩壁暖褐与朱砂石青撞色，浓烈厚重的东方配色 |
| 13 | `twilight` | 暮色 | 深色 | `Blurred` | `AmbientGlow` | `#171526` / `#221f36` | `#ece9f7` / `#fb923c` | 日落紫灰过渡与暖橘霞光，柔和低眩光 |
| 14 | `obsidian` | 黑曜 | 深色 | `Solid` | `CornerFrame` | `#000000` / `#0d0f12` | `#f4f4f5` / `#f97316` | 纯黑 OLED 极夜底板配琥珀橙高对比焦点 |

---

## 5. 皮肤解析管线 (`resolve_theme`)

皮肤解析为纯函数，无任何 IO 与全局副作用，便于完整单元测试：

```text
ThemeConfig + (system_is_dark, system_accent)
  │
  ├─ 1. 按 skin_id 查找内置注册表或已加载的自定义 JSON 皮肤（未找到则回退 github_dark）
  ├─ 2. 计算有效 is_dark：
  │     - 专属深色/通透皮肤 → 固定自身 is_dark
  │     - 双色皮肤 → 按 ThemeMode::Dark / Light / System(system_is_dark) 选择对应变体
  ├─ 3. 解析有效 accent：
  │     - accent_override == None → 使用皮肤默认 accent
  │     - AccentChoice::Preset / CustomHex / System → 覆盖 accent，并同步重算 accent_soft 与 text_on_accent（按相对亮度自动选黑/白字）
  ├─ 4. 构造 panel 色板（强制 SurfaceMode::Solid，不应用 PureTransparent）
  └─ 5. 构造 widget 色板：
        - 若为 PureTransparent：bg_base = rgba(0/255, transparent_scrim)，bg_surface = transparent，border = transparent
        - 若为 Blurred：按 blur_enabled 决定是否保留 Blurred，bg_base / bg_surface 混入 widget_opacity
        - 若为 Solid：保持实色或按 widget_opacity 轻度透明
```

---

## 6. 自定义 JSON 皮肤扩展协议（Phase 4）

用户可将自定义 `.json` 放入 `widget_core::get_data_dir()/themes/`，重启或点击「刷新皮肤」即可在画廊末尾出现：

```json
{
  "schema_version": 1,
  "id": "custom_forest",
  "name": "林间薄雾",
  "tagline": "深森绿底与晨光金，适配自然风景壁纸",
  "base_skin": "github_dark",
  "is_dark": true,
  "surface_mode": "blurred",
  "decoration": "ambient_glow",
  "colors": {
    "bg_base": "#0d1a14",
    "bg_surface": "#14261e",
    "border": "#264436",
    "text_primary": "#e8f5ee",
    "text_secondary": "#9cb8aa",
    "accent": "#eab308",
    "chart": ["#22c55e", "#eab308", "#38bdf8", "#a855f7", "#f43f5e"]
  }
}
```

- **继承回退**：`base_skin` 允许只覆盖想改的几个色值，未填写字段自动继承基准皮肤，大幅降低用户编写门槛。
- **安全校验**：单文件大小上限 64KB，非法 Hex 自动忽略并回退基准色，不阻塞应用启动。

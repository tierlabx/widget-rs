use gpui::{Global, Rgba, SharedString};
use serde::{Deserialize, Serialize};

fn default_skin_id() -> String {
    "abyss_glass".to_string()
}

fn default_widget_opacity() -> f32 {
    0.66
}

fn default_wallpaper_opacity() -> f32 {
    0.26
}

fn default_true() -> bool {
    true
}

/// 持久化主题配置（存储于 AppConfig.theme）
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ThemeConfig {
    /// 当前选中的皮肤 ID（默认 "abyss_glass"，还原原有曜石晶莹通透默认风格）
    #[serde(default = "default_skin_id")]
    pub skin_id: String,

    /// 明暗模式（仅对双色皮肤生效；专属深色或通透皮肤固定自身明暗态）
    #[serde(default)]
    pub mode: ThemeMode,

    /// 用户手动覆盖强调色；None 表示跟随当前皮肤自带强调色
    #[serde(default)]
    pub accent_override: Option<AccentChoice>,

    /// 桌面小组件背景不透明度（0.25 ~ 1.0，默认 0.66 还原 Abyss Glass 晶莹透光）
    #[serde(default = "default_widget_opacity")]
    pub widget_opacity: f32,

    /// 是否允许半透明皮肤启用 Windows Acrylic 毛玻璃模糊
    #[serde(default = "default_true")]
    pub blur_enabled: bool,

    /// 纯透明皮肤下的文字微衬底深度（0.0 ~ 0.30，默认 0.0）
    #[serde(default)]
    pub transparent_scrim: f32,

    /// 是否绘制皮肤装饰纹路（蓝图网格、扫描线、取景框、光晕）
    #[serde(default = "default_true")]
    pub decorations_enabled: bool,

    /// 是否启用主题动态氛围动画（如圣诞飘雪、樱花飘落、霓虹呼吸光带）
    #[serde(default = "default_true")]
    pub animations_enabled: bool,

    /// 可选控制面板背景壁纸本地图片路径（留空则使用皮肤内置氛围壁纸层）
    #[serde(default)]
    pub wallpaper_path: String,

    /// 背景壁纸显影强度（0.10 ~ 0.65，默认 0.26）
    #[serde(default = "default_wallpaper_opacity")]
    pub wallpaper_opacity: f32,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            skin_id: default_skin_id(),
            mode: ThemeMode::Dark,
            accent_override: None,
            widget_opacity: default_widget_opacity(),
            blur_enabled: true,
            transparent_scrim: 0.0,
            decorations_enabled: true,
            animations_enabled: true,
            wallpaper_path: String::new(),
            wallpaper_opacity: default_wallpaper_opacity(),
        }
    }
}

/// 明暗外观模式
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

/// 强调色覆盖选项
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AccentChoice {
    Preset(String),
    System,
    CustomHex(String),
}

/// 单插件可选主题覆写配置
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PluginThemeOverride {
    #[serde(default)]
    pub skin_id: Option<String>,
    #[serde(default)]
    pub surface_mode: Option<SurfaceMode>,
    #[serde(default)]
    pub opacity: Option<f32>,
}

/// 窗口底层表面材质，决定 Win32 DWM 模糊状态与容器底板行为
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMode {
    /// 不透明实底（纸墨/报刊/黑曜）
    Solid,
    /// 半透明 + Windows Acrylic 毛玻璃模糊（默认桌面小组件风格）
    #[default]
    Blurred,
    /// 纯透明无框浮空：关闭 DWM 模糊、零背景、零边框、文字悬浮壁纸
    PureTransparent,
}

/// 皮肤视觉微装饰与动态氛围效果
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkinDecoration {
    #[default]
    None,
    BlueprintGrid,
    Scanline,
    CornerFrame,
    AmbientGlow,
    Snowfall,
    SakuraPetals,
    NeonPulse,
    StarryTwilight,
}

/// 皮肤字体风格（无衬线 / 衬线报刊 / 等宽终端）
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkinFont {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl SkinFont {
    pub fn family(self) -> &'static str {
        match self {
            SkinFont::Sans => "Microsoft YaHei UI",
            SkinFont::Serif => "Georgia",
            SkinFont::Mono => "Consolas",
        }
    }
}

/// 皮肤几何与排版气质（控制卡片/控件/桌面小组件圆角与字体风格）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinShape {
    pub radius_card: f32,
    pub radius_control: f32,
    pub radius_widget: f32,
    pub font: SkinFont,
}

impl Default for SkinShape {
    fn default() -> Self {
        Self {
            radius_card: 10.0,
            radius_control: 6.0,
            radius_widget: 14.0,
            font: SkinFont::Sans,
        }
    }
}

/// 皮肤属性角标
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinBadge {
    Default,
    Dark,
    Transparent,
    Dual,
    Festive,
    Custom,
}

impl SkinBadge {
    pub fn label(self) -> &'static str {
        match self {
            SkinBadge::Default => "默认",
            SkinBadge::Dark => "深色",
            SkinBadge::Transparent => "通透",
            SkinBadge::Dual => "双色",
            SkinBadge::Festive => "节日",
            SkinBadge::Custom => "自定义",
        }
    }
}

/// 紧凑语义色板（纯 Copy，零堆分配，适合高频 render() 只读读取）
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub surface_mode: SurfaceMode,
    pub decoration: SkinDecoration,
    pub animations_enabled: bool,
    pub shape: SkinShape,

    // 表面层
    pub bg_base: Rgba,
    pub bg_sidebar: Rgba,
    pub bg_surface: Rgba,
    pub bg_elevated: Rgba,
    pub bg_hover: Rgba,

    // 边框与分割线
    pub border: Rgba,
    pub border_subtle: Rgba,

    // 文字层
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub text_on_accent: Rgba,

    // 强调与状态语义色
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,

    // 图表与画廊微缩预览多色条
    pub chart: [Rgba; 5],

    // 装饰与编辑态
    pub decoration_tint: Rgba,
    pub edit_bar_bg: Rgba,
    pub edit_border: Rgba,
}

impl ThemePalette {
    pub fn is_pure_transparent(&self) -> bool {
        self.surface_mode == SurfaceMode::PureTransparent
    }

    pub fn font_family(&self) -> &'static str {
        self.shape.font.family()
    }
}

/// 全局激活主题快照（双态分流：控制面板 panel 与桌面小组件 widget）
#[derive(Clone, Debug)]
pub struct ActiveTheme {
    pub skin_id: SharedString,
    pub skin_name: SharedString,
    pub is_dark: bool,
    pub panel: ThemePalette,
    pub widget: ThemePalette,
}

impl Global for ActiveTheme {}

/// 单个皮肤变体的原始基准色值（不含运行时不透明度与强调色覆盖）
#[derive(Clone, Copy, Debug)]
pub struct SkinVariant {
    pub is_dark: bool,
    pub bg_base: u32,
    pub bg_sidebar: u32,
    pub bg_surface: u32,
    pub bg_elevated: u32,
    pub bg_hover: u32,
    pub border: u32,
    pub border_subtle: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub accent: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub chart: [u32; 5],
    pub decoration_tint: u32,
}

/// 皮肤元信息与色板规格（内置皮肤与自定义 JSON 皮肤共用）
#[derive(Clone, Debug)]
pub struct SkinSpec {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub badge: SkinBadge,
    pub default_surface: SurfaceMode,
    pub decoration: SkinDecoration,
    pub shape: SkinShape,
    pub dark: SkinVariant,
    pub light: Option<SkinVariant>,
    pub is_custom: bool,
}

/// 预设强调色定义
pub struct AccentPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub hex: u32,
}

pub const ACCENT_PRESETS: [AccentPreset; 6] = [
    AccentPreset {
        id: "emerald",
        label: "翡翠绿",
        hex: 0x00d992,
    },
    AccentPreset {
        id: "sky",
        label: "天际蓝",
        hex: 0x38bdf8,
    },
    AccentPreset {
        id: "amber",
        label: "琥珀金",
        hex: 0xf59e0b,
    },
    AccentPreset {
        id: "violet",
        label: "星云紫",
        hex: 0xa855f7,
    },
    AccentPreset {
        id: "coral",
        label: "珊瑚红",
        hex: 0xf43f5e,
    },
    AccentPreset {
        id: "crimson",
        label: "朱砂橙",
        hex: 0xf97316,
    },
];

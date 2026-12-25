use crate::AppConfig;
use gpui::{AnyView, App, Global, Window};

/// 保存回调：由 app crate 注册，插件调用以立即落盘
pub struct SaveCallback(pub std::sync::Arc<dyn Fn(&AppConfig) + Send + Sync>);
impl Global for SaveCallback {}

/// 插件位置保存回调
pub struct SaveBoundsCallback(pub std::sync::Arc<dyn Fn(&mut App)>);
impl Global for SaveBoundsCallback {}

/// 插件加载卸载切换回调
#[derive(Clone)]
pub struct TogglePluginCallback(pub std::sync::Arc<dyn Fn(&mut App, &str, bool)>);
impl Global for TogglePluginCallback {}

/// 插件显示/隐藏切换回调（隐藏时销毁窗口释放显存与内存，显示时按需重建并恢复位置）
#[derive(Clone)]
pub struct SetPluginVisibleCallback(pub std::sync::Arc<dyn Fn(&mut App, &str, bool)>);
impl Global for SetPluginVisibleCallback {}

/// 按 plugin_id 构建内嵌于控制面板「设置 → 小组件」的插件设置视图
#[derive(Clone)]
pub struct BuildPluginSettingsViewCallback(
    pub std::sync::Arc<dyn Fn(&str, &mut Window, &mut App) -> Option<AnyView>>,
);
impl Global for BuildPluginSettingsViewCallback {}

/// 打开外部扩展目录的回调
#[derive(Clone)]
pub struct OpenExtensionsDirCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for OpenExtensionsDirCallback {}

/// 重新扫描加载外部扩展的回调
#[derive(Clone)]
pub struct ReloadExtensionsCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for ReloadExtensionsCallback {}

/// 重载单个外部 JS 扩展的回调：(cx, plugin_id)
#[derive(Clone)]
pub struct ReloadSingleExtensionCallback(pub std::sync::Arc<dyn Fn(&mut App, &str) + Send + Sync>);
impl Global for ReloadSingleExtensionCallback {}

/// 通过目录选择器链接本地开发扩展目录的回调
#[derive(Clone)]
pub struct LinkDevExtensionCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for LinkDevExtensionCallback {}

/// 取消链接本地开发扩展目录的回调：(cx, dev_dir)
#[derive(Clone)]
pub struct UnlinkDevExtensionCallback(
    pub std::sync::Arc<dyn Fn(&mut App, std::path::PathBuf) + Send + Sync>,
);
impl Global for UnlinkDevExtensionCallback {}

/// 关闭（隐藏）控制面板主窗口的回调
#[derive(Clone)]
pub struct CloseMainWindowCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for CloseMainWindowCallback {}

/// 安装或更新外部 JS 扩展后的热加载回调：(cx, plugin_id, ext_dir, is_update)
#[derive(Clone)]
pub struct InstallExtensionCallback(
    pub  std::sync::Arc<
        dyn Fn(&mut App, &str, std::path::PathBuf, bool) -> Result<(), String> + Send + Sync,
    >,
);
impl Global for InstallExtensionCallback {}

/// 卸载外部 JS 扩展回调：(cx, plugin_id)
#[derive(Clone)]
pub struct UninstallExtensionCallback(
    pub std::sync::Arc<dyn Fn(&mut App, &str) -> Result<(), String> + Send + Sync>,
);
impl Global for UninstallExtensionCallback {}

/// 打开指定插件本地目录的回调
#[derive(Clone)]
pub struct OpenPluginDirCallback(
    pub std::sync::Arc<dyn Fn(&mut App, std::path::PathBuf) + Send + Sync>,
);
impl Global for OpenPluginDirCallback {}

/// 同步全部桌面小组件窗口 Win32 DWM 表面材质的回调：(cx, surface_mode, blur_enabled)
#[derive(Clone)]
pub struct SyncWidgetSurfacesCallback(
    pub std::sync::Arc<dyn Fn(&mut App, crate::theme::SurfaceMode, bool) + Send + Sync>,
);
impl Global for SyncWidgetSurfacesCallback {}

/// 打开自定义主题目录的回调
#[derive(Clone)]
pub struct OpenThemesDirCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for OpenThemesDirCallback {}

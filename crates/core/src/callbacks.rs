use crate::AppConfig;
use gpui::{App, Global};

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

/// 打开插件设置窗口的回调
#[derive(Clone)]
pub struct OpenPluginSettingsCallback(pub std::sync::Arc<dyn Fn(&mut App, &str)>);
impl Global for OpenPluginSettingsCallback {}

/// 打开外部扩展目录的回调
#[derive(Clone)]
pub struct OpenExtensionsDirCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for OpenExtensionsDirCallback {}

/// 重新扫描加载外部扩展的回调
#[derive(Clone)]
pub struct ReloadExtensionsCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for ReloadExtensionsCallback {}

/// 关闭（隐藏）控制面板主窗口的回调
#[derive(Clone)]
pub struct CloseMainWindowCallback(pub std::sync::Arc<dyn Fn(&mut App) + Send + Sync>);
impl Global for CloseMainWindowCallback {}

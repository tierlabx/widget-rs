pub mod components;
pub mod layout;
pub mod main_window;
pub mod marketplace;
pub mod pages;
pub mod sidebar;
pub mod titlebar;
pub mod update;
mod update_install;

pub use main_window::MainWindow;
pub use marketplace::{
    clear_cache_with_notice, clear_marketplace_notice, ensure_marketplace_loaded,
    fetch_marketplace_index, install_marketplace_plugin, uninstall_external_plugin,
    MarketplaceBridge, MarketplaceIndexStatus, PluginInstallStatus,
};
pub use update::{
    check_for_update, close_update_window, download_update, open_update_window,
    MainWindowUpdateBridge, UpdateStatus,
};

/// 释放控制面板关闭后的闲置 UI 缓存（插件市场索引列表、已完结的更新检查文本等）
pub fn release_idle_ui_caches(cx: &mut gpui::App) {
    marketplace::release_idle_cache(cx);
    update::release_idle_cache(cx);
}

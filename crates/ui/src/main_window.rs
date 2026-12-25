use gpui::*;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed;

use crate::pages::dashboard::render_dashboard_content;
use crate::pages::settings::{render_settings_page, SettingsTab};
use crate::pages::widgets::render_widgets_content;
use crate::sidebar::render_sidebar;
use crate::titlebar::render_titlebar;

use gpui_component::input::{InputEvent, InputState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Dashboard,
    Widgets,
    Settings,
}

pub struct MainWindow {
    pub is_maximized: bool,
    pub nav_page: NavPage,
    pub settings_tab: SettingsTab,
    pub settings_search_input: Option<Entity<InputState>>,
    pub settings_collapsed_groups: [bool; 4],
    pub settings_anim_tokens: [u32; 4],
    pub active_plugin_settings: Option<(String, AnyView)>,
    pub pending_permission_plugin: Option<(widget_core::marketplace::MarketplacePlugin, bool)>,
    pub widgets_filter: crate::pages::widgets::WidgetsFilter,
    pub widgets_anim_token: u32,
    pub widgets_search_input: Option<Entity<InputState>>,
    pub confirm_uninstall_id: Option<String>,
    pub marketplace_url_input: Option<Entity<InputState>>,
    pub wallpaper_path_input: Option<Entity<InputState>>,
    pub logs_snapshot: Option<crate::pages::settings::logs::LogsSnapshot>,
    pub hovered_skin_id: Option<String>,
    pub theme_export_notice: Option<String>,
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl MainWindow {
    pub fn new() -> Self {
        Self {
            is_maximized: false,
            nav_page: NavPage::Dashboard,
            settings_tab: SettingsTab::General,
            settings_search_input: None,
            settings_collapsed_groups: [false; 4],
            settings_anim_tokens: [0; 4],
            active_plugin_settings: None,
            pending_permission_plugin: None,
            widgets_filter: crate::pages::widgets::WidgetsFilter::All,
            widgets_anim_token: 0,
            widgets_search_input: None,
            confirm_uninstall_id: None,
            marketplace_url_input: None,
            wallpaper_path_input: None,
            logs_snapshot: None,
            hovered_skin_id: None,
            theme_export_notice: None,
        }
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.nav_page == NavPage::Settings && self.settings_search_input.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索设置..."));
            cx.subscribe(
                &input,
                |_this: &mut Self, _input: Entity<InputState>, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        cx.notify();
                    }
                },
            )
            .detach();
            self.settings_search_input = Some(input);
        }

        if self.nav_page == NavPage::Widgets && self.widgets_search_input.is_none() {
            let input = cx
                .new(|cx| InputState::new(window, cx).placeholder("搜索小部件名称、作者或标签..."));
            cx.subscribe(
                &input,
                |_this: &mut Self, _input: Entity<InputState>, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        cx.notify();
                    }
                },
            )
            .detach();
            self.widgets_search_input = Some(input);
        }

        if self.nav_page == NavPage::Settings
            && self.settings_tab == SettingsTab::General
            && self.marketplace_url_input.is_none()
        {
            let initial_url = cx
                .try_global::<widget_core::AppConfig>()
                .map(|c| c.marketplace_url.clone())
                .unwrap_or_default();
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(initial_url)
                    .placeholder("留空使用官方 GitHub Raw + jsDelivr 加速源...")
            });
            self.marketplace_url_input = Some(input);
        }

        if self.nav_page == NavPage::Settings
            && self.settings_tab == SettingsTab::Appearance
            && self.wallpaper_path_input.is_none()
        {
            let initial_wp = cx
                .try_global::<widget_core::AppConfig>()
                .map(|c| c.theme.wallpaper_path.clone())
                .unwrap_or_default();
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(initial_wp)
                    .placeholder("输入本地图片路径（PNG/JPG/WebP），留空关闭壁纸...")
            });
            self.wallpaper_path_input = Some(input);
        }

        let is_visible = cx
            .try_global::<widget_core::UIState>()
            .is_none_or(|s| s.is_visible);
        let is_edit_mode = cx
            .try_global::<widget_core::UIState>()
            .is_some_and(|s| s.is_edit_mode);
        let nav_page = self.nav_page;

        // 维护内嵌插件设置视图缓存：卸载/停用时自动回退至通用设置，切页时释放视图句柄
        if nav_page != NavPage::Settings {
            self.active_plugin_settings = None;
        } else if let SettingsTab::Plugin(ref pid) = self.settings_tab {
            let valid = cx
                .try_global::<widget_core::PluginList>()
                .is_some_and(|list| {
                    list.0
                        .iter()
                        .any(|m| m.id.as_ref() == pid && m.has_settings)
                })
                && cx
                    .try_global::<widget_core::UIState>()
                    .is_none_or(|s| s.is_plugin_loaded(pid));
            if !valid {
                self.settings_tab = SettingsTab::General;
                self.active_plugin_settings = None;
            } else if self
                .active_plugin_settings
                .as_ref()
                .is_none_or(|(cached_id, _)| cached_id != pid)
            {
                let pid_owned = pid.clone();
                let builder = cx
                    .try_global::<widget_core::BuildPluginSettingsViewCallback>()
                    .cloned();
                let view = builder.and_then(|cb| (cb.0)(&pid_owned, window, cx));
                self.active_plugin_settings = view.map(|v| (pid_owned, v));
            }
        } else {
            self.active_plugin_settings = None;
        }
        let settings_tab = self.settings_tab.clone();

        let is_maximized = if let Ok(h) = window.window_handle() {
            if let RawWindowHandle::Win32(h) = h.as_raw() {
                unsafe { IsZoomed(h.hwnd.get() as _) != 0 }
            } else {
                false
            }
        } else {
            false
        };

        self.is_maximized = is_maximized;

        if !is_visible {
            return div().bg(rgba(0x00000000)).into_any_element();
        }

        if nav_page == NavPage::Settings && settings_tab == SettingsTab::Logs {
            if self.logs_snapshot.is_none() {
                self.logs_snapshot = Some(crate::pages::settings::logs::collect_logs_snapshot());
            }
        } else if self.logs_snapshot.is_some() {
            self.logs_snapshot = None;
        }

        let panel_theme = widget_core::theme::active_theme(cx).panel;
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family(panel_theme.font_family())
            .bg(panel_theme.bg_base)
            .border_1()
            .border_color(panel_theme.border)
            .child(crate::components::theme_backdrop::render_theme_backdrop(cx))
            .child(render_titlebar(window, cx, is_maximized))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .w_full()
                    .overflow_hidden()
                    .min_h_0()
                    .child(render_sidebar(nav_page, cx))
                    .child(match nav_page {
                        NavPage::Dashboard => div()
                            .id("page-scroll")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .p(px(24.0))
                            .gap(px(20.0))
                            .children(render_dashboard_content(is_edit_mode, cx))
                            .into_any_element(),
                        NavPage::Widgets => div()
                            .id("page-scroll")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .p(px(24.0))
                            .gap(px(20.0))
                            .children(render_widgets_content(
                                self.widgets_filter,
                                self.widgets_anim_token,
                                &self.widgets_search_input,
                                &self.confirm_uninstall_id,
                                &self.pending_permission_plugin,
                                cx,
                            ))
                            .into_any_element(),
                        NavPage::Settings => render_settings_page(
                            &settings_tab,
                            &self.settings_search_input,
                            &self.marketplace_url_input,
                            &self.wallpaper_path_input,
                            self.settings_collapsed_groups,
                            self.settings_anim_tokens,
                            self.logs_snapshot.as_ref(),
                            self.hovered_skin_id.as_deref(),
                            self.theme_export_notice.as_deref(),
                            self.active_plugin_settings.as_ref(),
                            cx,
                        )
                        .into_any_element(),
                    }),
            );

        root.into_any_element()
    }
}

pub mod about;
pub mod appearance;
pub mod appearance_card;
mod appearance_card_deco;
pub mod appearance_controls;
pub mod general;
pub mod logs;
pub mod menu;
pub mod shortcuts;
pub mod update_card;

pub use menu::SettingsTab;

use gpui::*;

pub fn render_settings_page(
    settings_tab: SettingsTab,
    search_input: &Option<Entity<gpui_component::input::InputState>>,
    marketplace_url_input: &Option<Entity<gpui_component::input::InputState>>,
    wallpaper_path_input: &Option<Entity<gpui_component::input::InputState>>,
    collapsed_groups: [bool; 3],
    anim_tokens: [u32; 3],
    logs_snapshot: Option<&logs::LogsSnapshot>,
    hovered_skin_id: Option<&str>,
    theme_export_notice: Option<&str>,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let right_content = match settings_tab {
        SettingsTab::General => general::render_general_settings(marketplace_url_input, cx),
        SettingsTab::Appearance => appearance::render_appearance_settings(
            hovered_skin_id,
            theme_export_notice,
            wallpaper_path_input,
            cx,
        ),
        SettingsTab::Logs => logs::render_logs_settings(logs_snapshot, cx),
        SettingsTab::Shortcuts => shortcuts::render_shortcuts_settings(),
        SettingsTab::About => about::render_about_settings(cx, true),
        SettingsTab::Update => vec![
            div()
                .flex()
                .justify_between()
                .items_center()
                .w_full()
                .child(crate::layout::page_header(
                    "软件更新",
                    "检查新版本与配置自动更新",
                ))
                .into_any_element(),
            update_card::render_update_section(cx).into_any_element(),
        ],
    };

    div()
        .flex()
        .flex_1()
        .size_full()
        .overflow_hidden()
        .child(menu::render_settings_menu(
            settings_tab,
            search_input,
            collapsed_groups,
            anim_tokens,
            cx,
        ))
        .child(
            div()
                .id("settings-page-scroll")
                .flex_1()
                .h_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .p(px(24.0))
                .gap(px(20.0))
                .children(right_content),
        )
}

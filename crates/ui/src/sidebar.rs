use crate::main_window::NavPage;
use gpui::prelude::FluentBuilder;
use gpui::*;

pub fn render_sidebar(
    nav_page: NavPage,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let status_bg = widget_core::theme::with_alpha(t.accent, 0.08);
    let status_border = widget_core::theme::with_alpha(t.accent, 0.25);

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(210.0))
        .h_full()
        .bg(t.bg_sidebar)
        .border_r_1()
        .border_color(t.border)
        .pt(px(24.0))
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .px(px(8.0))
                .gap(px(4.0))
                .child(nav_item(
                    "控制面板",
                    gpui_component::IconName::WindowMaximize,
                    NavPage::Dashboard,
                    nav_page,
                    t,
                    cx,
                ))
                .child(nav_item(
                    "小部件库",
                    gpui_component::IconName::LayoutDashboard,
                    NavPage::Widgets,
                    nav_page,
                    t,
                    cx,
                ))
                .child(nav_item(
                    "设置",
                    gpui_component::IconName::Settings,
                    NavPage::Settings,
                    nav_page,
                    t,
                    cx,
                )),
        )
        .child(div().flex_1())
        .child(
            div().flex().flex_col().w_full().p(px(16.0)).child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .p(px(12.0))
                    .gap(px(8.0))
                    .bg(status_bg)
                    .border_1()
                    .border_color(status_border)
                    .rounded(px(8.0))
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(t.accent))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.accent)
                            .child("系统运行中"),
                    ),
            ),
        )
}

fn nav_item(
    label: &'static str,
    icon: gpui_component::IconName,
    page: NavPage,
    current: NavPage,
    t: widget_core::theme::ThemePalette,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let active = page == current;
    let active_border = widget_core::theme::with_alpha(t.accent, 0.24);
    let hover_bg = t.bg_hover;
    let handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        this.nav_page = page;
        if page == NavPage::Settings {
            this.logs_snapshot = None;
        }
        if page == NavPage::Widgets {
            this.confirm_uninstall_id = None;
            cx.defer(|cx| {
                crate::marketplace::ensure_marketplace_loaded(cx);
            });
        }
        cx.notify();
    });
    div()
        .flex()
        .items_center()
        .w_full()
        .px(px(16.0))
        .py(px(10.0))
        .gap(px(16.0))
        .rounded(px(8.0))
        .when(active, |d: gpui::Div| {
            d.bg(t.accent_soft).border_1().border_color(active_border)
        })
        .id(ElementId::Name(label.into()))
        .cursor_pointer()
        .hover(move |s: gpui::StyleRefinement| if !active { s.bg(hover_bg) } else { s })
        .on_click(handler)
        .child(
            div()
                .text_color(if active { t.accent } else { t.text_secondary })
                .child(gpui_component::Icon::new(icon)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                })
                .child(label),
        )
}

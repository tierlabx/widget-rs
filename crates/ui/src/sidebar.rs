use crate::main_window::NavPage;
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::time::Duration;

pub fn render_sidebar(
    nav_page: NavPage,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> impl IntoElement {
    let t = widget_core::theme::active_theme(cx).panel;
    let status_bg = widget_core::theme::with_alpha(t.accent, 0.09);
    let status_border = widget_core::theme::with_alpha(t.accent, 0.26);

    let live_dot = div().w(px(8.0)).h(px(8.0)).rounded_full().bg(t.accent);
    let live_dot_el = if t.animations_enabled {
        live_dot
            .with_animation(
                ElementId::Name("sidebar-live-dot".into()),
                Animation::new(Duration::from_millis(2200)).repeat(),
                |el, delta| {
                    let pulse = 0.42 + 0.58 * (delta * std::f32::consts::TAU).sin().abs();
                    el.opacity(pulse)
                },
            )
            .into_any_element()
    } else {
        live_dot.into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(212.0))
        .h_full()
        .bg(t.bg_sidebar)
        .border_r_1()
        .border_color(t.border)
        .pt(px(22.0))
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .px(px(10.0))
                .gap(px(5.0))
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
            div().flex().flex_col().w_full().p(px(14.0)).child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .px(px(12.0))
                    .py(px(10.0))
                    .gap(px(9.0))
                    .bg(status_bg)
                    .border_1()
                    .border_color(status_border)
                    .rounded(px(t.shape.radius_control))
                    .child(live_dot_el)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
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
    let active_border = widget_core::theme::with_alpha(t.accent, 0.28);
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
        .relative()
        .flex()
        .items_center()
        .w_full()
        .px(px(14.0))
        .py(px(10.0))
        .gap(px(12.0))
        .rounded(px(t.shape.radius_control))
        .when(active, |d: gpui::Div| {
            d.bg(t.accent_soft).border_1().border_color(active_border)
        })
        .id(ElementId::Name(label.into()))
        .cursor_pointer()
        .hover(move |s: gpui::StyleRefinement| if !active { s.bg(hover_bg) } else { s })
        .on_click(handler)
        .when(active, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(8.0))
                    .bottom(px(8.0))
                    .w(px(3.0))
                    .rounded_full()
                    .bg(t.accent),
            )
        })
        .child(
            div()
                .text_color(if active { t.accent } else { t.text_secondary })
                .child(gpui_component::Icon::new(icon)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                })
                .child(label),
        )
}

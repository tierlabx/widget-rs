use crate::components::toggle::toggle_switch;
use crate::layout::{page_header, section_title, settings_card, settings_row};
use crate::pages::settings::appearance_card::render_skin_gallery;
use crate::pages::settings::appearance_controls::{
    action_button, mode_pill, render_accent_picker, row_label, step_pill,
};
use gpui::*;
use gpui_component::input::{Input, InputState};
use widget_core::theme::{
    all_skins, export_skin_template, reload_custom_skins, update_and_apply_theme, with_alpha,
    ThemeMode,
};

pub fn render_appearance_settings(
    hovered_skin_id: Option<&str>,
    export_notice: Option<&str>,
    wallpaper_path_input: &Option<Entity<InputState>>,
    cx: &mut Context<crate::main_window::MainWindow>,
) -> Vec<AnyElement> {
    let t = widget_core::theme::active_theme(cx).panel;
    let cfg = cx
        .try_global::<widget_core::AppConfig>()
        .map(|c| c.theme.clone())
        .unwrap_or_default();
    let skins = all_skins();

    let preview_skin = hovered_skin_id
        .and_then(|id| skins.iter().find(|s| s.id == id))
        .or_else(|| skins.iter().find(|s| s.id == cfg.skin_id))
        .or_else(|| skins.first());

    let tagline_text = preview_skin
        .map(|s| s.tagline.clone())
        .unwrap_or_else(|| "选择你喜欢的界面与桌面小组件风格".to_string());
    let active_is_dual = skins
        .iter()
        .find(|s| s.id == cfg.skin_id)
        .is_some_and(|s| s.light.is_some());

    let tagline_banner = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        .child(
            div()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(t.accent_soft)
                .border_1()
                .border_color(with_alpha(t.accent, 0.28))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(tagline_text),
        )
        .child(
            div()
                .text_xs()
                .text_color(t.text_muted)
                .child("主题色随之换成皮肤自己的"),
        );

    let mode_row = settings_row(true)
        .child(row_label(
            "外观模式",
            if active_is_dual {
                "当前皮肤支持深浅双色，可自由切换或跟随系统"
            } else {
                "仅对「双色」皮肤（纸墨、报刊、樱）生效"
            },
            t,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(mode_pill("mode-system", "跟随系统", ThemeMode::System, cfg.mode, t))
                .child(mode_pill("mode-light", "浅色", ThemeMode::Light, cfg.mode, t))
                .child(mode_pill("mode-dark", "深色", ThemeMode::Dark, cfg.mode, t)),
        );

    let accent_row = settings_row(true)
        .child(row_label(
            "强调色",
            "默认跟随当前皮肤，也可手动指定或同步 Windows 系统色",
            t,
        ))
        .child(render_accent_picker(&cfg, t));

    let opacity_pct = (cfg.widget_opacity * 100.0).round() as i32;
    let opacity_row = settings_row(true)
        .child(row_label(
            format!("小组件背景不透明度（{}%）", opacity_pct),
            "调节常规半透明与实底皮肤的小组件背景浓度",
            t,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([45u32, 66, 80, 92, 100].into_iter().map(|pct| {
                    let active = (opacity_pct - pct as i32).abs() <= 2;
                    let val = pct as f32 / 100.0;
                    step_pill(
                        SharedString::from(format!("opacity-{}", pct)),
                        format!("{}%", pct),
                        active,
                        t,
                        move |cx| {
                            update_and_apply_theme(cx, |c| c.widget_opacity = val);
                        },
                    )
                })),
        );

    let blur_row = settings_row(true)
        .child(row_label(
            "启用毛玻璃模糊",
            "为支持毛玻璃的皮肤开启 Windows Acrylic 背景模糊（纯透明皮肤自动关闭）",
            t,
        ))
        .child(toggle_switch(
            "appearance-blur-toggle",
            cfg.blur_enabled,
            |new_val, cx| {
                update_and_apply_theme(cx, |c| c.blur_enabled = new_val);
            },
        ));

    let scrim_pct = (cfg.transparent_scrim * 100.0).round() as i32;
    let scrim_row = settings_row(true)
        .child(row_label(
            format!("纯透明微衬底（{}%）", scrim_pct),
            "复杂高反差壁纸下可垫一层极淡暗纱增强文字清晰度",
            t,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([0u32, 8, 15, 25].into_iter().map(|pct| {
                    let active = (scrim_pct - pct as i32).abs() <= 2;
                    let val = pct as f32 / 100.0;
                    step_pill(
                        SharedString::from(format!("scrim-{}", pct)),
                        format!("{}%", pct),
                        active,
                        t,
                        move |cx| {
                            update_and_apply_theme(cx, |c| c.transparent_scrim = val);
                        },
                    )
                })),
        );

    let deco_row = settings_row(true)
        .child(row_label(
            "皮肤装饰纹路",
            "开启圣诞彩灯、蓝图网格、扫描线、取景框与氛围微光",
            t,
        ))
        .child(toggle_switch(
            "appearance-deco-toggle",
            cfg.decorations_enabled,
            |new_val, cx| {
                update_and_apply_theme(cx, |c| c.decorations_enabled = new_val);
            },
        ));

    let anim_row = settings_row(true)
        .child(row_label(
            "主题动态动画",
            "启用圣诞飘雪、樱花花瓣、霓虹呼吸与柔光律动等 GPU 动画",
            t,
        ))
        .child(toggle_switch(
            "appearance-anim-toggle",
            cfg.animations_enabled,
            |new_val, cx| {
                update_and_apply_theme(cx, |c| c.animations_enabled = new_val);
            },
        ));

    let wp_opacity_pct = (cfg.wallpaper_opacity * 100.0).round() as i32;
    let wp_apply_input = wallpaper_path_input.clone();
    let wp_clear_input = wallpaper_path_input.clone();
    let wallpaper_row = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(20.0))
        .gap(px(12.0))
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .child(row_label(
                    format!("控制面板背景壁纸（浓度 {}%）", wp_opacity_pct),
                    "指定本地图片路径作为面板氛围壁纸，并调节叠层浓度",
                    t,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children([15u32, 28, 45, 65].into_iter().map(|pct| {
                            let active = (wp_opacity_pct - pct as i32).abs() <= 3;
                            let val = pct as f32 / 100.0;
                            step_pill(
                                SharedString::from(format!("wp-opacity-{}", pct)),
                                format!("{}%", pct),
                                active,
                                t,
                                move |cx| {
                                    update_and_apply_theme(cx, |c| c.wallpaper_opacity = val);
                                },
                            )
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .children(wallpaper_path_input.as_ref().map(|input| {
                    div().flex_1().child(Input::new(input)).into_any_element()
                }))
                .child(
                    action_button("apply-wallpaper-btn", "应用壁纸", t).on_click(
                        move |_, _, cx| {
                            if let Some(ref input) = wp_apply_input {
                                let path = input.read(cx).value().trim().to_string();
                                update_and_apply_theme(cx, |c| c.wallpaper_path = path);
                            }
                        },
                    ),
                )
                .child(
                    action_button("clear-wallpaper-btn", "清除", t).on_click(
                        move |_, window, cx| {
                            if let Some(ref input) = wp_clear_input {
                                input.update(cx, |state, cx| state.set_value("", window, cx));
                            }
                            update_and_apply_theme(cx, |c| c.wallpaper_path.clear());
                        },
                    ),
                ),
        );

    let current_skin_for_export = skins.iter().find(|s| s.id == cfg.skin_id).cloned();
    let export_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        if let Some(ref spec) = current_skin_for_export {
            match export_skin_template(spec) {
                Ok(path) => {
                    reload_custom_skins();
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("custom.json");
                    this.theme_export_notice = Some(format!("已导出模板至 themes/{}", name));
                }
                Err(e) => {
                    this.theme_export_notice = Some(e);
                }
            }
            cx.notify();
        }
    });
    let reload_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        let count = reload_custom_skins().len();
        this.theme_export_notice = Some(format!("已扫描本地皮肤目录，共加载 {} 套自定义皮肤", count));
        if let Some(app_cfg) = cx.try_global::<widget_core::AppConfig>() {
            let theme_cfg = app_cfg.theme.clone();
            widget_core::theme::apply_theme(cx, &theme_cfg);
        }
        cx.notify();
    });

    let custom_row = settings_row(false)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child("自定义 JSON 皮肤包"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if export_notice.is_some() {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .child(
                            export_notice
                                .unwrap_or("在数据目录 themes/*.json 放入皮肤配置即可扩展画廊")
                                .to_string(),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(action_button("export-skin-btn", "导出模板", t).on_click(export_handler))
                .child(action_button("reload-skin-btn", "刷新皮肤", t).on_click(reload_handler))
                .child(action_button("open-themes-dir-btn", "打开目录", t).on_click(
                    |_, _, cx| {
                        if let Some(cb) =
                            cx.try_global::<widget_core::OpenThemesDirCallback>().cloned()
                        {
                            (cb.0)(cx);
                        }
                    },
                )),
        );

    vec![
        page_header("外观", "自由切换全局皮肤、桌面纯透明浮空效果与主题色").into_any_element(),
        section_title("皮肤").into_any_element(),
        tagline_banner.into_any_element(),
        render_skin_gallery(&skins, &cfg, t, cx).into_any_element(),
        section_title("细节微调").into_any_element(),
        settings_card()
            .child(mode_row)
            .child(accent_row)
            .child(opacity_row)
            .child(blur_row)
            .child(scrim_row)
            .child(deco_row)
            .child(anim_row)
            .child(wallpaper_row)
            .child(custom_row)
            .into_any_element(),
    ]
}

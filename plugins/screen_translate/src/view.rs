use crate::config::{ScreenTranslateConfig, PLUGIN_ID};
use crate::export;
use crate::history;
use crate::types::HistoryItem;
use crate::view_item::render_history_item;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Icon, IconName};
use widget_core::WidgetContent;

/// 查词历史变更版本号，驱动桌面小组件局部刷新
#[derive(Clone, Copy, Default)]
pub struct HistoryRevision(pub u64);
impl Global for HistoryRevision {}

pub struct TranslateWidget {
    search_input: Entity<InputState>,
    _search_sub: gpui::Subscription,
    starred_only: bool,
    expanded_id: Option<i64>,
    last_revision: u64,
    last_filter_text: String,
    items: Vec<HistoryItem>,
    copied_id: Option<i64>,
    hotkey_label: String,
    hotkey_enabled: bool,
    export_hint: Option<String>,
}

impl TranslateWidget {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = ScreenTranslateConfig::load_from_app(cx);
        let items = history::load_filtered_history(30, false, "").unwrap_or_default();
        let last_revision = cx.try_global::<HistoryRevision>().map(|r| r.0).unwrap_or(0);

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("过滤历史或回车查词..."));
        let search_sub = cx.subscribe_in(
            &search_input,
            window,
            |_this: &mut Self,
             input: &Entity<InputState>,
             event: &InputEvent,
             window: &mut Window,
             cx: &mut Context<Self>| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    let word = input.read(cx).value().trim().to_string();
                    if !word.is_empty() {
                        input.update(cx, |s, cx| s.set_value("", window, cx));
                        crate::trigger_manual_lookup(word, cx);
                    }
                }
            },
        );

        crate::set_widget_visible(true, cx);

        Self {
            search_input,
            _search_sub: search_sub,
            starred_only: false,
            expanded_id: None,
            last_revision,
            last_filter_text: String::new(),
            items,
            copied_id: None,
            hotkey_label: cfg.hotkey_label(),
            hotkey_enabled: cfg.hotkey_enabled,
            export_hint: None,
        }
    }

    fn refresh_if_needed(&mut self, cx: &App) {
        let rev = cx.try_global::<HistoryRevision>().map(|r| r.0).unwrap_or(0);
        let filter = self.search_input.read(cx).value().trim().to_string();
        if rev != self.last_revision || filter != self.last_filter_text {
            self.last_revision = rev;
            self.last_filter_text = filter.clone();
            self.items =
                history::load_filtered_history(30, self.starred_only, &filter).unwrap_or_default();
        }
        let cfg = ScreenTranslateConfig::load_from_app(cx);
        self.hotkey_label = cfg.hotkey_label();
        self.hotkey_enabled = cfg.hotkey_enabled;
    }

    pub(crate) fn reload_items(&mut self) {
        self.items = history::load_filtered_history(30, self.starred_only, &self.last_filter_text)
            .unwrap_or_default();
    }

    pub(crate) fn toggle_expanded(&mut self, id: i64) {
        self.expanded_id = if self.expanded_id == Some(id) {
            None
        } else {
            Some(id)
        };
    }

    pub(crate) fn set_copied(&mut self, id: i64) {
        self.copied_id = Some(id);
    }

    fn quick_export_anki(&mut self, cx: &mut Context<Self>) {
        let items = history::load_all_history(self.starred_only).unwrap_or_default();
        if items.is_empty() {
            self.export_hint = Some("暂无记录".to_string());
            cx.notify();
            return;
        }
        let path = export::default_export_path("apkg");
        match export::export_anki_apkg(&items, &path) {
            Ok(n) => {
                export::reveal_file_in_explorer(&path);
                self.export_hint = Some(format!("已导出 {n} 条"));
            }
            Err(_) => self.export_hint = Some("导出失败".to_string()),
        }
        cx.notify();
    }
}

impl Drop for TranslateWidget {
    fn drop(&mut self) {
        crate::notify_widget_dropped();
    }
}

impl WidgetContent for TranslateWidget {
    fn plugin_id(&self) -> &'static str {
        PLUGIN_ID
    }

    fn drag_label(&self) -> &str {
        "屏幕查词"
    }
}

impl Render for TranslateWidget {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_if_needed(cx);

        let status_color = if self.hotkey_enabled {
            rgb(0x3fb950)
        } else {
            rgb(0x8b949e)
        };
        let status_text = if self.hotkey_enabled {
            format!("{} 运行中", self.hotkey_label)
        } else {
            "热键已暂停".to_string()
        };

        let mut list = div()
            .id("translate-history-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(4.0))
            .overflow_y_scroll();

        if self.items.is_empty() {
            let empty_msg = if self.starred_only {
                "暂无收藏生词"
            } else if !self.last_filter_text.is_empty() {
                "无匹配记录，按回车直接查词"
            } else {
                "鼠标指向屏幕单词按热键，或在上方输入查词"
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .text_xs()
                    .text_color(rgb(0x8b949e))
                    .child(empty_msg),
            );
        } else {
            let items = self.items.clone();
            let copied_id = self.copied_id;
            let expanded_id = self.expanded_id;
            for item in &items {
                list = list.child(render_history_item(
                    item,
                    copied_id == Some(item.id),
                    expanded_id == Some(item.id),
                    cx,
                ));
            }
        }

        let t = widget_core::theme::active_theme(cx).widget;
        let is_pure_transparent = t.is_pure_transparent();

        div()
            .flex()
            .flex_col()
            .size_full()
            .p(px(12.0))
            .gap(px(8.0))
            .rounded(px(t.shape.radius_widget))
            .bg(t.bg_base)
            .when(!is_pure_transparent, |d| {
                d.border_1().border_color(t.border)
            })
            .text_color(t.text_primary)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(Icon::new(IconName::Search).size(px(14.0)))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child("屏幕查词"),
                            ),
                    )
                    .child(
                        div()
                            .id("translate-hotkey-toggle")
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(rgba(0xffffff0f))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xffffff1c)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut cfg = ScreenTranslateConfig::load_from_app(cx);
                                cfg.hotkey_enabled = !cfg.hotkey_enabled;
                                cfg.save_to_app(cx);
                                crate::reload_hotkey(cx);
                                this.hotkey_enabled = cfg.hotkey_enabled;
                                cx.notify();
                            }))
                            .child(div().size(px(6.0)).rounded(px(3.0)).bg(status_color))
                            .child(div().text_xs().text_color(rgb(0xc9d1d9)).child(status_text)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(rgba(0xffffff0d))
                    .border_1()
                    .border_color(rgba(0xffffff18))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                    )
                    .child(
                        div()
                            .id("translate-manual-submit")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .text_xs()
                            .bg(rgba(0x388bfd33))
                            .text_color(rgb(0x79c0ff))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let word = this.search_input.read(cx).value().trim().to_string();
                                if !word.is_empty() {
                                    this.search_input
                                        .update(cx, |s, cx| s.set_value("", window, cx));
                                    crate::trigger_manual_lookup(word, cx);
                                }
                            }))
                            .child("查"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x8b949e))
                            .child(if self.starred_only {
                                "生词本"
                            } else {
                                "最近查词"
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("translate-quick-anki")
                                    .text_xs()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .bg(rgba(0xffffff0d))
                                    .text_color(rgb(0x8b949e))
                                    .hover(|s| s.bg(rgba(0xffffff1a)).text_color(rgb(0xe6edf3)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.quick_export_anki(cx);
                                    }))
                                    .child(
                                        self.export_hint
                                            .clone()
                                            .unwrap_or_else(|| "导出Anki".to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .id("translate-starred-filter")
                                    .text_xs()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .bg(if self.starred_only {
                                        rgba(0xe3b34133)
                                    } else {
                                        rgba(0xffffff0d)
                                    })
                                    .text_color(if self.starred_only {
                                        rgb(0xe3b341)
                                    } else {
                                        rgb(0x8b949e)
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.starred_only = !this.starred_only;
                                        this.reload_items();
                                        cx.notify();
                                    }))
                                    .child(if self.starred_only {
                                        "显示全部"
                                    } else {
                                        "仅生词"
                                    }),
                            ),
                    ),
            )
            .child(list)
    }
}

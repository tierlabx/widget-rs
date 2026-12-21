use crate::overlay_body::render_overlay_body;
use crate::overlay_win32::apply_no_activate_style;
use crate::types::{ContextExplain, DictEntry, LoadState};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{Icon, IconName};
use std::time::Duration;
use widget_core::Rect;

/// 查词浮层的只读渲染快照（Global）
#[derive(Clone, Debug, Default)]
pub struct LookupOverlaySnapshot {
    pub seq: u64,
    pub visible: bool,
    pub pinned: bool,
    pub starred: bool,
    pub word: String,
    pub context_line: String,
    pub source_badge: String,
    pub status_notice: Option<String>,
    pub dict_state: LoadState<DictEntry>,
    pub ai_state: LoadState<ContextExplain>,
    pub anchor_phys_rect: Option<Rect>,
    pub highlight_target: bool,
    pub max_width: f32,
}

impl Global for LookupOverlaySnapshot {}

pub struct LookupOverlay {
    styled: bool,
    target_phys: (i32, i32, i32, i32),
    copied_word: bool,
    copied_trans: bool,
    _focus: FocusHandle,
}

impl LookupOverlay {
    pub fn new(target_phys: (i32, i32, i32, i32), cx: &mut Context<Self>) -> Self {
        Self {
            styled: false,
            target_phys,
            copied_word: false,
            copied_trans: false,
            _focus: cx.focus_handle(),
        }
    }
}

impl Render for LookupOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.styled {
            self.styled = true;
            apply_no_activate_style(window, self.target_phys);
        }

        let snap = cx
            .try_global::<LookupOverlaySnapshot>()
            .cloned()
            .unwrap_or_default();
        if !snap.visible {
            return div().id("lookup-overlay-empty").into_any_element();
        }

        let t = widget_core::theme::active_theme(cx).widget;
        let card_bg = widget_core::theme::with_alpha(t.bg_base, 0.96);
        let card_radius = t.shape.radius_widget.min(12.0);

        if let Some(notice) = snap.status_notice.clone() {
            return div()
                .id("lookup-overlay-notice")
                .flex()
                .items_center()
                .justify_between()
                .size_full()
                .px(px(12.0))
                .py(px(10.0))
                .gap(px(8.0))
                .rounded(px(card_radius))
                .font_family(t.font_family())
                .bg(card_bg)
                .border_1()
                .border_color(t.border)
                .text_color(t.text_primary)
                .child(div().text_xs().text_color(t.text_secondary).child(notice))
                .child(
                    div()
                        .id("overlay-notice-close")
                        .p(px(3.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_color(t.text_secondary)
                        .hover(move |s| s.bg(t.bg_hover))
                        .on_click(|_, _, cx| crate::close_active_overlay(cx))
                        .child(Icon::new(IconName::Close).size(px(12.0))),
                )
                .into_any_element();
        }

        let phonetic = match &snap.dict_state {
            LoadState::Ready(d) => d.phonetic.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let trans_for_copy = match (&snap.ai_state, &snap.dict_state) {
            (LoadState::Ready(ai), _) => ai.meaning_in_context.clone(),
            (_, LoadState::Ready(d)) => d.translation.clone(),
            _ => snap.word.clone(),
        };
        let word_for_copy = snap.word.clone();
        let word_for_speak = snap.word.clone();
        let word_for_star = snap.word.clone();
        let body = render_overlay_body(&snap);

        let ctx_text = if !snap.context_line.is_empty() && snap.context_line != snap.word {
            snap.context_line.clone()
        } else {
            "Esc 或点击外部关闭".to_string()
        };

        let card = div()
            .id(SharedString::from(format!(
                "lookup-overlay-card-{}",
                snap.seq
            )))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .p(px(12.0))
            .gap(px(8.0))
            .rounded(px(card_radius))
            .font_family(t.font_family())
            .bg(card_bg)
            .border_1()
            .border_color(if snap.pinned { t.accent } else { t.border })
            .text_color(t.text_primary)
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(1.5))
                    .bg(widget_core::theme::with_alpha(t.accent, 0.65)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xf0f6fc))
                                    .truncate()
                                    .child(snap.word.clone()),
                            )
                            .when(!phonetic.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x8b949e))
                                        .child(format!("/{phonetic}/")),
                                )
                            })
                            .when(!snap.source_badge.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(rgba(0x388bfd22))
                                        .text_xs()
                                        .text_color(rgb(0x79c0ff))
                                        .child(snap.source_badge.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("overlay-speak-btn")
                                    .px(px(5.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(rgb(0x8b949e))
                                    .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xe6edf3)))
                                    .on_click(move |_, _, _| {
                                        crate::tts::speak_word_async(word_for_speak.clone());
                                    })
                                    .child("读"),
                            )
                            .child(
                                div()
                                    .id("overlay-copy-btn")
                                    .p(px(4.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .text_color(if self.copied_word {
                                        rgb(0x3fb950)
                                    } else {
                                        rgb(0x8b949e)
                                    })
                                    .hover(|s| s.bg(rgb(0x21262d)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            word_for_copy.clone(),
                                        ));
                                        this.copied_word = true;
                                        cx.notify();
                                    }))
                                    .child(
                                        Icon::new(if self.copied_word {
                                            IconName::Check
                                        } else {
                                            IconName::Copy
                                        })
                                        .size(px(13.0)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("overlay-star-btn")
                                    .p(px(4.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .text_color(if snap.starred {
                                        rgb(0xe3b341)
                                    } else {
                                        rgb(0x8b949e)
                                    })
                                    .hover(|s| s.bg(rgb(0x21262d)))
                                    .on_click(move |_, _, cx| {
                                        if let Ok(starred) =
                                            crate::history::toggle_starred_by_word(&word_for_star)
                                        {
                                            cx.update_global::<LookupOverlaySnapshot, _>(|s, _| {
                                                s.starred = starred;
                                            });
                                            crate::bump_history_revision(cx);
                                        }
                                    })
                                    .child(Icon::new(IconName::Star).size(px(13.0))),
                            )
                            .child(
                                div()
                                    .id("overlay-pin-btn")
                                    .px(px(5.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if snap.pinned {
                                        rgba(0x388bfd33)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .text_color(if snap.pinned {
                                        rgb(0x79c0ff)
                                    } else {
                                        rgb(0x8b949e)
                                    })
                                    .hover(|s| s.bg(rgb(0x21262d)))
                                    .on_click(|_, _, cx| crate::toggle_overlay_pinned(cx))
                                    .child(if snap.pinned { "已钉" } else { "钉住" }),
                            )
                            .child(
                                div()
                                    .id("overlay-close-btn")
                                    .p(px(4.0))
                                    .rounded(px(4.0))
                                    .cursor_pointer()
                                    .text_color(rgb(0x8b949e))
                                    .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xf85149)))
                                    .on_click(|_, _, cx| crate::close_active_overlay(cx))
                                    .child(Icon::new(IconName::Close).size(px(13.0))),
                            ),
                    ),
            )
            .child(body)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(rgb(0x21262d))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(rgb(0x6e7681))
                            .truncate()
                            .child(ctx_text),
                    )
                    .child(
                        div()
                            .id("overlay-copy-trans")
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if self.copied_trans {
                                rgb(0x3fb950)
                            } else {
                                rgb(0x8b949e)
                            })
                            .hover(|s| s.bg(rgb(0x21262d)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    trans_for_copy.clone(),
                                ));
                                this.copied_trans = true;
                                cx.notify();
                            }))
                            .child(if self.copied_trans {
                                "已复制"
                            } else {
                                "复制释义"
                            }),
                    ),
            );

        if t.animations_enabled {
            card.with_animation(
                ElementId::Name(format!("overlay-pop-{}", snap.seq).into()),
                Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_out_quint()),
                |el, delta| {
                    let p = delta.clamp(0.0, 1.0);
                    el.opacity(p).mt(px((1.0 - p) * 6.0))
                },
            )
            .into_any_element()
        } else {
            card.into_any_element()
        }
    }
}

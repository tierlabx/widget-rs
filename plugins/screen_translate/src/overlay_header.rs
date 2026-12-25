use crate::overlay::{LookupOverlay, LookupOverlaySnapshot};
use crate::types::CandidateKind;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{Icon, IconName};
use widget_core::theme::ThemePalette;

/// 渲染浮层顶部精简词头（仅保留大号目标词、淡色音标与右侧紧凑操作栏）
pub(crate) fn render_overlay_header(
    snap: &LookupOverlaySnapshot,
    phonetic: &str,
    copied_word: bool,
    t: &ThemePalette,
    fs: f32,
    cx: &mut Context<LookupOverlay>,
) -> impl IntoElement {
    let accent_soft = widget_core::theme::with_alpha(t.accent, 0.16);
    let hover_bg = t.bg_hover;
    let word_for_copy = snap.word.clone();
    let word_for_speak = snap.word.clone();
    let word_for_star = snap.word.clone();

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .w_full()
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(6.0))
                .min_w_0()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex_shrink_0()
                        .max_w(px(210.0))
                        .text_size(px(15.0 * fs))
                        .line_height(px(20.0 * fs))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .truncate()
                        .child(snap.word.clone()),
                )
                .when(!phonetic.is_empty(), |el| {
                    el.child(
                        div()
                            .min_w_0()
                            .text_size(px(11.0 * fs))
                            .text_color(t.text_muted)
                            .truncate()
                            .child(format!("/{phonetic}/")),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .id("overlay-speak-btn")
                        .px(px(5.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_size(px(11.0))
                        .text_color(t.text_secondary)
                        .hover(move |s| s.bg(hover_bg).text_color(t.text_primary))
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
                        .text_color(if copied_word {
                            t.success
                        } else {
                            t.text_secondary
                        })
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(word_for_copy.clone()));
                            this.mark_word_copied(cx);
                        }))
                        .child(
                            Icon::new(if copied_word {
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
                            t.warning
                        } else {
                            t.text_secondary
                        })
                        .hover(move |s| s.bg(hover_bg))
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
                        .text_size(px(11.0))
                        .bg(if snap.pinned {
                            accent_soft
                        } else {
                            rgba(0x00000000)
                        })
                        .text_color(if snap.pinned {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(|_, _, cx| crate::toggle_overlay_pinned(cx))
                        .child(if snap.pinned { "已钉" } else { "钉住" }),
                )
                .child(
                    div()
                        .id("overlay-close-btn")
                        .p(px(4.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_color(t.text_secondary)
                        .hover(move |s| s.bg(hover_bg).text_color(t.danger))
                        .on_click(|_, _, cx| crate::close_active_overlay(cx))
                        .child(Icon::new(IconName::Close).size(px(13.0))),
                ),
        )
}

/// 渲染单行轻量候选词/短语切换条（不折行、不抢占主释义视觉层级）
pub(crate) fn render_candidate_strip(
    snap: &LookupOverlaySnapshot,
    t: &ThemePalette,
    fs: f32,
) -> Option<Div> {
    if snap.candidates.len() <= 1 {
        return None;
    }
    let accent_soft = widget_core::theme::with_alpha(t.accent, 0.14);
    let hover_bg = t.bg_hover;
    let chips = snap.candidates.iter().enumerate().map(|(idx, cand)| {
        let is_active = idx == snap.active_candidate_idx;
        let label = match cand.kind {
            CandidateKind::Line => "整句".to_string(),
            _ if cand.text.chars().count() > 14 => {
                let s: String = cand.text.chars().take(13).collect();
                format!("{s}…")
            }
            _ => cand.text.clone(),
        };
        div()
            .id(SharedString::from(format!("overlay-cand-{idx}")))
            .flex_shrink_0()
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(999.0))
            .cursor_pointer()
            .bg(if is_active {
                accent_soft
            } else {
                widget_core::theme::with_alpha(t.bg_hover, 0.45)
            })
            .hover(move |s| if is_active { s } else { s.bg(hover_bg) })
            .text_size(px(10.5 * fs))
            .line_height(px(15.0 * fs))
            .text_color(if is_active { t.accent } else { t.text_muted })
            .on_click(move |_, _, cx| crate::lookup::select_candidate(idx, cx))
            .child(label)
    });
    Some(
        div()
            .flex()
            .flex_nowrap()
            .items_center()
            .flex_shrink_0()
            .gap(px(6.0))
            .w_full()
            .overflow_hidden()
            .children(chips),
    )
}

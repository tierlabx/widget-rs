use crate::overlay_body::render_overlay_body;
use crate::overlay_header::{render_candidate_strip, render_overlay_header};
use crate::overlay_win32::{apply_no_activate_style, reposition_overlay_window};
use crate::types::{ContextExplain, DictEntry, LoadState, TermCandidate};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{Icon, IconName};
use std::time::Duration;
use widget_core::Rect;

/// 查词浮层的只读渲染快照（Global）
#[derive(Clone, Debug)]
pub struct LookupOverlaySnapshot {
    pub seq: u64,
    pub visible: bool,
    pub pinned: bool,
    pub starred: bool,
    pub word: String,
    pub context_line: String,
    pub context_paragraph: String,
    pub source_app: String,
    pub source_badge: String,
    pub engine_badge: String,
    pub status_notice: Option<String>,
    pub dict_state: LoadState<DictEntry>,
    pub ai_state: LoadState<ContextExplain>,
    pub anchor_phys_rect: Option<Rect>,
    pub highlight_target: bool,
    pub max_width: f32,
    pub font_scale: f32,
    pub placed_above: bool,
    pub pointer_offset_x: f32,
    pub candidates: Vec<TermCandidate>,
    pub active_candidate_idx: usize,
    pub desired_phys_rect: Option<(i32, i32, i32, i32)>,
    pub desired_logical_size: Option<(f32, f32)>,
}

impl Default for LookupOverlaySnapshot {
    fn default() -> Self {
        Self {
            seq: 0,
            visible: false,
            pinned: false,
            starred: false,
            word: String::new(),
            context_line: String::new(),
            context_paragraph: String::new(),
            source_app: String::new(),
            source_badge: String::new(),
            engine_badge: String::new(),
            status_notice: None,
            dict_state: LoadState::Idle,
            ai_state: LoadState::Idle,
            anchor_phys_rect: None,
            highlight_target: false,
            max_width: 380.0,
            font_scale: 1.0,
            placed_above: false,
            pointer_offset_x: 40.0,
            candidates: Vec::new(),
            active_candidate_idx: 0,
            desired_phys_rect: None,
            desired_logical_size: None,
        }
    }
}

impl Global for LookupOverlaySnapshot {}

pub struct LookupOverlay {
    styled: bool,
    target_phys: (i32, i32, i32, i32),
    last_logical_size: Option<(f32, f32)>,
    copied_word: bool,
    copied_trans: bool,
    last_seq: u64,
    _focus: FocusHandle,
}

impl LookupOverlay {
    pub fn new(target_phys: (i32, i32, i32, i32), cx: &mut Context<Self>) -> Self {
        Self {
            styled: false,
            target_phys,
            last_logical_size: None,
            copied_word: false,
            copied_trans: false,
            last_seq: 0,
            _focus: cx.focus_handle(),
        }
    }

    pub(crate) fn mark_word_copied(&mut self, cx: &mut Context<Self>) {
        self.copied_word = true;
        cx.notify();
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

        // 先同步 GPUI 逻辑视口再调整 Win32 物理窗口，避免异步长高后仍按旧高度裁切
        if let Some(next_logical) = snap.desired_logical_size {
            if self.last_logical_size != Some(next_logical) {
                self.last_logical_size = Some(next_logical);
                window.resize(size(px(next_logical.0), px(next_logical.1)));
            }
        }
        if let Some(next_phys) = snap.desired_phys_rect {
            if next_phys != self.target_phys {
                self.target_phys = next_phys;
                reposition_overlay_window(window, next_phys);
            }
        }
        if snap.seq != self.last_seq {
            self.last_seq = snap.seq;
            self.copied_word = false;
            self.copied_trans = false;
        }

        let t = widget_core::theme::active_theme(cx).widget;
        let card_bg = widget_core::theme::with_alpha(t.bg_base, 0.97);
        let card_radius = t.shape.radius_widget.min(12.0);
        let divider_color = widget_core::theme::with_alpha(t.border, 0.55);
        let hover_bg = t.bg_hover;
        let fs = snap.font_scale.clamp(0.85, 1.3);

        if let Some(notice) = snap.status_notice.clone() {
            return div()
                .id("lookup-overlay-notice")
                .flex()
                .items_center()
                .justify_between()
                .size_full()
                .px(px(14.0))
                .py(px(10.0))
                .gap(px(8.0))
                .rounded(px(card_radius))
                .font_family(t.font_family())
                .bg(card_bg)
                .border_1()
                .border_color(t.border)
                .text_color(t.text_primary)
                .child(
                    div()
                        .text_size(px(12.0 * fs))
                        .text_color(t.text_secondary)
                        .child(notice),
                )
                .child(
                    div()
                        .id("overlay-notice-close")
                        .p(px(3.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_color(t.text_secondary)
                        .hover(move |s| s.bg(hover_bg))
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

        let meta_parts: Vec<&str> = [snap.engine_badge.as_str(), snap.source_badge.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let meta_text = if meta_parts.is_empty() {
            "Esc 或点击外部关闭".to_string()
        } else {
            meta_parts.join(" · ")
        };

        let header = render_overlay_header(&snap, &phonetic, self.copied_word, &t, fs, cx);
        let body = render_overlay_body(&snap, &t, fs);
        let candidate_strip = render_candidate_strip(&snap, &t, fs);

        let card = div()
            .id(SharedString::from(format!(
                "lookup-overlay-card-{}",
                snap.seq
            )))
            .flex()
            .flex_col()
            .size_full()
            .px(px(14.0))
            .py(px(12.0))
            .gap(px(8.0))
            .rounded(px(card_radius))
            .font_family(t.font_family())
            .bg(card_bg)
            .border_1()
            .border_color(if snap.pinned { t.accent } else { t.border })
            .text_color(t.text_primary)
            .overflow_hidden()
            .child(header)
            .child(body)
            .when_some(candidate_strip, |el, strip| el.child(strip))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(divider_color)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(10.5 * fs))
                            .text_color(t.text_muted)
                            .truncate()
                            .child(meta_text),
                    )
                    .child(
                        div()
                            .id("overlay-copy-trans")
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .text_color(if self.copied_trans {
                                t.success
                            } else {
                                t.text_secondary
                            })
                            .hover(move |s| s.bg(hover_bg))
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

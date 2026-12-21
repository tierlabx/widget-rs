use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::model::{FenceItem, FencesData, FencesModel};
use crate::ui::add_modal::{render_add_url_modal, AddUrlModalState};
use crate::ui::drop_handler::{handle_external_drop, spawn_icon_warming};
use crate::ui::section::render_category_section;

pub struct FencesWidget {
    pub(crate) data: FencesData,
    /// 记录各分类栏目的手风琴展开平滑进度：0.0 (完全折叠) ~ 1.0 (完全展开)
    pub(crate) expand_progress: Vec<f32>,
    pub(crate) add_url_modal: Option<AddUrlModalState>,
    pub(crate) click_animations: std::collections::HashMap<(usize, usize), f32>,
    accordion_tasks: std::collections::HashMap<usize, Task<()>>,
    click_anim_tasks: std::collections::HashMap<(usize, usize), Task<()>>,
}

impl FencesWidget {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data = FencesModel::load(cx);
        let expand_progress = data
            .categories
            .iter()
            .map(|cat| if cat.collapsed { 0.0 } else { 1.0 })
            .collect();

        // 后台并发预热提取已有项目的原生图标与网站 Favicon（默默执行，零阻塞）
        let items_to_warm: Vec<String> = data
            .categories
            .iter()
            .flat_map(|c| c.items.iter().map(|it| it.path.clone()))
            .collect();

        if !items_to_warm.is_empty() {
            spawn_icon_warming(items_to_warm, cx);
        }

        Self {
            data,
            expand_progress,
            add_url_modal: None,
            click_animations: std::collections::HashMap::new(),
            accordion_tasks: std::collections::HashMap::new(),
            click_anim_tasks: std::collections::HashMap::new(),
        }
    }

    /// 打开 GPUI 原生添加网址弹窗
    pub fn open_add_url_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_url_modal = Some(AddUrlModalState::new(window, cx));
        cx.notify();
    }

    /// 关闭添加网址弹窗
    pub fn close_add_url_modal(&mut self, cx: &mut Context<Self>) {
        self.add_url_modal = None;
        cx.notify();
    }

    /// 确认添加网址书签到“程序”栏目：先关闭弹窗并立刻展现，后台默默抓取 Favicon 替换
    pub fn confirm_add_url(&mut self, url: String, name: String, cx: &mut Context<Self>) {
        // 1. 立即关闭弹窗并更新列表（0 延迟响应）
        self.add_url_modal = None;

        if let Some(cat) = self.data.categories.get_mut(0) {
            cat.collapsed = false;
            if !self.expand_progress.is_empty() {
                self.expand_progress[0] = 1.0;
            }
            cat.items.push(FenceItem {
                name,
                path: url.clone(),
                is_dir: false,
            });
            FencesModel::save(&self.data, cx);
        }
        cx.notify();

        // 2. 调度到后台线程池静默抓取 Favicon，绝不阻塞主线程
        spawn_icon_warming(vec![url], cx);
    }

    /// 触发指定分类的手风琴平滑折叠/展开动画（新任务覆盖旧任务防止连续点击抖动）
    pub fn toggle_category_accordion(&mut self, cat_idx: usize, cx: &mut Context<Self>) {
        if cat_idx >= self.data.categories.len() {
            return;
        }

        let cat = &mut self.data.categories[cat_idx];
        cat.collapsed = !cat.collapsed;
        let is_now_collapsed = cat.collapsed;
        let target_val = if is_now_collapsed { 0.0 } else { 1.0 };
        let start_val = self.expand_progress.get(cat_idx).copied().unwrap_or(1.0);

        FencesModel::save(&self.data, cx);

        // 启动平滑插值动画（约 200ms，60fps 缓动过渡）
        let entity_weak = cx.weak_entity();
        let app_cx: &mut App = cx;
        let task = app_cx.spawn(async move |async_cx| {
            let total_steps = 14;
            let step_dur = Duration::from_millis(14);

            for step in 1..=total_steps {
                async_cx.background_executor().timer(step_dur).await;
                let t = step as f32 / total_steps as f32;
                let ease_t = t * t * (3.0 - 2.0 * t);
                let current_p = start_val + (target_val - start_val) * ease_t;

                let is_active = async_cx.update(|cx| {
                    if let Some(entity) = entity_weak.upgrade() {
                        entity.update(cx, |this, cx| {
                            if cat_idx < this.expand_progress.len() {
                                this.expand_progress[cat_idx] = current_p;
                                cx.notify();
                            }
                        });
                        true
                    } else {
                        false
                    }
                });

                if !is_active {
                    break;
                }
            }

            async_cx.update(|cx| {
                if let Some(entity) = entity_weak.upgrade() {
                    entity.update(cx, |this, cx| {
                        if cat_idx < this.expand_progress.len() {
                            this.expand_progress[cat_idx] = target_val;
                            cx.notify();
                        }
                    });
                }
            });
        });
        self.accordion_tasks.insert(cat_idx, task);
    }

    /// 触发指定项目的点击动画（不阻塞主线程，且新点击覆盖旧任务）
    pub fn trigger_click_animation(
        &mut self,
        cat_idx: usize,
        item_idx: usize,
        cx: &mut Context<Self>,
    ) {
        self.click_animations.insert((cat_idx, item_idx), 1.0);
        let entity_weak = cx.weak_entity();
        let app_cx: &mut App = cx;
        let task = app_cx.spawn(async move |async_cx| {
            let total_steps = 10;
            let step_dur = std::time::Duration::from_millis(15);

            for step in 1..=total_steps {
                async_cx.background_executor().timer(step_dur).await;
                let t = 1.0 - (step as f32 / total_steps as f32);

                let is_active = async_cx.update(|cx| {
                    if let Some(entity) = entity_weak.upgrade() {
                        entity.update(cx, |this, cx| {
                            this.click_animations.insert((cat_idx, item_idx), t);
                            cx.notify();
                        });
                        true
                    } else {
                        false
                    }
                });

                if !is_active {
                    break;
                }
            }

            async_cx.update(|cx| {
                if let Some(entity) = entity_weak.upgrade() {
                    entity.update(cx, |this, cx| {
                        this.click_animations.remove(&(cat_idx, item_idx));
                        cx.notify();
                    });
                }
            });
        });
        self.click_anim_tasks.insert((cat_idx, item_idx), task);
    }
}

impl widget_core::WidgetContent for FencesWidget {
    fn plugin_id(&self) -> &'static str {
        "fences_widget"
    }

    fn drag_label(&self) -> &'static str {
        "拖拽移动桌面收纳"
    }
}

impl Render for FencesWidget {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak_this = cx.weak_entity();
        let expand_progress = &self.expand_progress;
        let click_animations = &self.click_animations;
        let sections: Vec<_> = self
            .data
            .categories
            .iter()
            .enumerate()
            .map(|(cat_idx, cat)| {
                let progress = expand_progress
                    .get(cat_idx)
                    .copied()
                    .unwrap_or(if cat.collapsed { 0.0 } else { 1.0 });

                render_category_section(
                    cat_idx,
                    cat,
                    progress,
                    click_animations,
                    weak_this.clone(),
                    cx,
                )
            })
            .collect();

        let t = widget_core::theme::active_theme(cx).widget;
        let is_pure_transparent = t.is_pure_transparent();

        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .bg(t.bg_base)
            .text_color(t.text_primary)
            .rounded(px(t.shape.radius_widget))
            .when(!is_pure_transparent, |d| {
                d.border_1().border_color(t.border)
            })
            .overflow_hidden()
            .min_h_0()
            .when(!is_pure_transparent, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(1.0))
                        .bg(t.border_subtle),
                )
            })
            // 智能拖拽归类：程序、快捷方式、网页URL归入第0栏；文件夹归入第1栏；其他归入第2栏
            .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _, cx| {
                handle_external_drop(this, paths, cx);
            }))
            // ── 主容器：纵向三栏依据手风琴进度平滑分配空间 ─────────────────
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .size_full()
                    .p(px(6.0))
                    .gap(px(6.0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .children(sections),
            );

        // 若当前处于添加网址状态，在最顶层浮层叠加渲染 GPUI 原生弹窗
        if let Some(modal) = &self.add_url_modal {
            root = root.child(render_add_url_modal(
                modal,
                |this: &mut FencesWidget, _window, cx, url, name| {
                    this.confirm_add_url(url, name, cx);
                },
                |this: &mut FencesWidget, _window, cx| {
                    this.close_add_url_modal(cx);
                },
                |this: &mut FencesWidget, cx, err| {
                    if let Some(ref mut m) = this.add_url_modal {
                        m.error_msg = err;
                        cx.notify();
                    }
                },
                cx,
            ));
        }

        root
    }
}

use std::rc::Rc;

use gpui::*;

use crate::model::{ReminderRule, TodoModel};
use crate::view::TodoWidget;

/// 待办项交互回调集合
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct ItemCardCallbacks<V: 'static> {
    pub on_toggle_done: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize)>,
    pub on_toggle_expand: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize)>,
    pub on_start_edit: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize)>,
    pub on_confirm_edit: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize)>,
    pub on_delete_item: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize)>,
    pub on_change_tag: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize, String)>,
    pub on_set_reminder:
        Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize, Option<ReminderRule>)>,
    pub on_set_color: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, usize, usize)>,
    pub on_reorder_item: Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, String, String)>,
}

/// 构建 `TodoWidget` 列表卡片所需交互回调集合
pub(crate) fn build_item_callbacks() -> ItemCardCallbacks<TodoWidget> {
    ItemCardCallbacks {
        on_toggle_done: Rc::new(|this: &mut TodoWidget, _, cx, idx| {
            if let Some(it) = this.data.items.get_mut(idx) {
                it.done = !it.done;
            }
            TodoModel::save(&this.data, cx);
            cx.notify();
        }),
        on_toggle_expand: Rc::new(|this: &mut TodoWidget, _, cx, idx| {
            this.expanded_idx = if this.expanded_idx == Some(idx) {
                None
            } else {
                Some(idx)
            };
            cx.notify();
        }),
        on_start_edit: Rc::new(|this: &mut TodoWidget, window, cx, idx| {
            if let Some(item) = this.data.items.get(idx) {
                let current = item.text.clone();
                this.edit_input.update(cx, |state, cx| {
                    state.set_value(current, window, cx);
                });
                this.editing_idx = Some(idx);
                cx.notify();
            }
        }),
        on_confirm_edit: Rc::new(|this: &mut TodoWidget, window, cx, idx| {
            this.commit_edit(idx, window, cx);
        }),
        on_delete_item: Rc::new(|this: &mut TodoWidget, window, cx, idx| {
            if this.editing_idx == Some(idx) {
                this.finish_editing(window, cx);
            }
            if this.expanded_idx == Some(idx) {
                this.expanded_idx = None;
            }
            if idx < this.data.items.len() {
                this.data.items.remove(idx);
            }
            TodoModel::save(&this.data, cx);
            cx.notify();
        }),
        on_change_tag: Rc::new(|this: &mut TodoWidget, _, cx, idx, tag_id| {
            if let Some(it) = this.data.items.get_mut(idx) {
                it.tag_id = tag_id;
                TodoModel::save(&this.data, cx);
                cx.notify();
            }
        }),
        on_set_reminder: Rc::new(|this: &mut TodoWidget, _, cx, idx, rule| {
            if let Some(it) = this.data.items.get_mut(idx) {
                it.reminder = rule;
                TodoModel::save(&this.data, cx);
                cx.notify();
            }
        }),
        on_set_color: Rc::new(|this: &mut TodoWidget, _, cx, idx, color_idx| {
            if let Some(it) = this.data.items.get_mut(idx) {
                it.gantt_color = color_idx;
                TodoModel::save(&this.data, cx);
                cx.notify();
            }
        }),
        on_reorder_item: Rc::new(|this: &mut TodoWidget, window, cx, src_id, dst_id| {
            if this.data.reorder_item(&src_id, &dst_id) {
                if this.editing_idx.is_some() {
                    this.finish_editing(window, cx);
                }
                this.expanded_idx = None;
                TodoModel::save(&this.data, cx);
                cx.notify();
            }
        }),
    }
}

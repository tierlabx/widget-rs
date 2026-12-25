use gpui::*;
use gpui_shell::{ShellRoot, ShellRuntime, Watcher};
use std::rc::Rc;

use crate::js_plugin::config_store::get_js_config_revision;
use crate::js_plugin::manifest::JsWidgetManifest;
use crate::WidgetContent;

/// 托管并渲染 gpui-shell 根视图的通用小组件内容容器（支持主题/配置变更自动刷新与开发热重载）
pub struct JsWidgetContent {
    manifest: JsWidgetManifest,
    runtime: Rc<ShellRuntime>,
    root: Entity<ShellRoot>,
    _watcher: Option<Watcher>,
    last_theme_key: String,
    last_config_rev: u64,
}

impl JsWidgetContent {
    pub fn new(
        manifest: JsWidgetManifest,
        runtime: Rc<ShellRuntime>,
        root: Entity<ShellRoot>,
        watcher: Option<Watcher>,
        cx: &App,
    ) -> Self {
        Self {
            last_theme_key: theme_signature(cx),
            last_config_rev: get_js_config_revision(cx, &manifest.id),
            manifest,
            runtime,
            root,
            _watcher: watcher,
        }
    }

    pub fn manifest(&self) -> &JsWidgetManifest {
        &self.manifest
    }

    pub fn root(&self) -> &Entity<ShellRoot> {
        &self.root
    }
}

fn theme_signature(cx: &App) -> String {
    let active = crate::theme::active_theme(cx);
    let w = active.widget;
    format!(
        "{}:{}:{:?}:{}:{}:{}",
        active.skin_id,
        w.is_dark,
        w.surface_mode,
        crate::theme::format_hex_color(w.accent),
        crate::theme::format_hex_color(w.bg_surface),
        crate::theme::format_hex_color(w.text_primary),
    )
}

impl WidgetContent for JsWidgetContent {
    fn plugin_id(&self) -> &str {
        &self.manifest.id
    }

    fn drag_label(&self) -> &str {
        &self.manifest.name
    }

    fn show_drag_handle(&self) -> bool {
        true
    }
}

impl Render for JsWidgetContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_theme_key = theme_signature(cx);
        let cur_config_rev = get_js_config_revision(cx, &self.manifest.id);

        if cur_theme_key != self.last_theme_key || cur_config_rev != self.last_config_rev {
            self.last_theme_key = cur_theme_key;
            self.last_config_rev = cur_config_rev;
            let runtime = Rc::clone(&self.runtime);
            let root = self.root.clone();
            cx.defer(move |cx| {
                let _ = runtime.refresh(&root, cx);
            });
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(self.root.clone())
    }
}

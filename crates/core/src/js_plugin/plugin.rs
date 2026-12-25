use gpui::*;
use std::path::Path;

use crate::js_plugin::dev_links;
use crate::js_plugin::manifest::JsWidgetManifest;
use crate::js_plugin::runtime::build_plugin_policy;
use crate::js_plugin::settings_view::JsSettingsView;
use crate::js_plugin::view::JsWidgetContent;
use crate::{
    default_widget_window_options, default_widget_window_options_blurred, Plugin, WidgetWindow,
};

/// 动态 JavaScript 小部件插件实例
pub struct JsPlugin {
    manifest: JsWidgetManifest,
}

impl JsPlugin {
    /// 从插件目录加载实例化
    pub fn load_from_dir<P: AsRef<Path>>(dir: P) -> anyhow::Result<Self> {
        let manifest = JsWidgetManifest::load_from_dir(dir)?;
        Ok(Self { manifest })
    }

    /// 从已解析的清单构建
    pub fn new(manifest: JsWidgetManifest) -> Self {
        Self { manifest }
    }

    pub fn manifest(&self) -> &JsWidgetManifest {
        &self.manifest
    }
}

impl Plugin for JsPlugin {
    fn id(&self) -> &str {
        &self.manifest.id
    }

    fn name(&self) -> &str {
        &self.manifest.name
    }

    fn description(&self) -> &str {
        &self.manifest.description
    }

    fn icon(&self) -> gpui_component::IconName {
        self.manifest.parse_icon()
    }

    fn version(&self) -> &str {
        &self.manifest.version
    }

    fn author(&self) -> &str {
        &self.manifest.author
    }

    fn estimated_memory(&self) -> usize {
        1024 * 1024 * 5 // 预估约 5MB (含嵌入式 QuickJS VM 及上下文缓存)
    }

    fn is_external(&self) -> bool {
        true
    }

    fn root_dir(&self) -> Option<std::path::PathBuf> {
        Some(self.manifest.root_dir.clone())
    }

    fn permissions(&self) -> Vec<String> {
        self.manifest.permissions.clone()
    }

    fn has_settings(&self) -> bool {
        self.manifest.has_effective_settings()
    }

    fn build_settings_view(&self, window: &mut Window, cx: &mut App) -> Option<AnyView> {
        if !self.manifest.has_effective_settings() {
            return None;
        }
        let manifest = self.manifest.clone();
        let view = cx.new(|cx| JsSettingsView::new(manifest, window, cx));
        Some(view.into())
    }

    fn spawn_window(&self, cx: &mut App) -> AnyWindowHandle {
        let manifest = self.manifest.clone();
        let plugin_id = manifest.id.clone();
        let default_size = (200.0, 200.0, manifest.window.width, manifest.window.height);

        let window_options = if manifest.window.blurred {
            default_widget_window_options_blurred(cx, &plugin_id, default_size)
        } else {
            default_widget_window_options(cx, &plugin_id, default_size)
        };

        let runtime =
            crate::js_plugin::ensure_shell_runtime(cx).expect("初始化 gpui-shell 脚本引擎失败");
        let root_dir = manifest.root_dir.clone();

        cx.open_window(window_options, move |window, cx| {
            // 为该插件实例注入独立的冻结 Policy（域名白名单、私有配置读写与桌面能力隔离）
            let plugin_policy = build_plugin_policy(&manifest);
            gpui_shell::policy::set_default(plugin_policy);
            let root = runtime.load(&root_dir, window, cx);
            gpui_shell::policy::set_default(gpui_shell::policy::Policy::new());

            // 仅对通过 Dev Link 注册的本地开发目录开启热重载文件监听
            let watcher = if dev_links::is_dev_extension_dir(&root_dir) {
                runtime.watch(&root, window, cx).ok()
            } else {
                None
            };

            let content = cx.new(|cx| {
                JsWidgetContent::new(manifest, std::rc::Rc::clone(&runtime), root, watcher, cx)
            });
            let widget_window = cx.new(|_| WidgetWindow::new(content));
            cx.new(|cx| gpui_component::Root::new(widget_window, window, cx))
        })
        .expect("创建 JS 小组件窗口失败")
        .into()
    }
}

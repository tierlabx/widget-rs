use gpui::*;

use crate::{start_window_drag, update_window_edit_mode, UIState};

/// 插件内容 trait — 插件只需实现此 trait，由 WidgetWindow 统一包装
///
/// 实现该 trait 后，插件无需自行处理编辑模式检测、拖拽条渲染、
/// 窗口边框切换等窗口级通用逻辑，这些全部由 `WidgetWindow<T>` 统一管理。
pub trait WidgetContent: Render + Sized + 'static {
    /// 返回此内容对应的插件 ID（与 Plugin::id 一致）
    fn plugin_id(&self) -> &str;

    /// 返回编辑模式拖拽条上的标签文字（如 "拖拽移动便签"、"拖拽移动待办"）
    fn drag_label(&self) -> &str {
        "拖拽移动"
    }

    /// 是否显示编辑模式拖拽条（默认跟随编辑模式）
    ///
    /// 某些插件在特定状态下不希望显示拖拽条（如 stretchly 休息中），
    /// 可覆盖此方法返回 `false`。
    fn show_drag_handle(&self) -> bool {
        true
    }
}

/// 小组件窗口通用容器
///
/// 封装所有小组件窗口共享的行为：
/// - 编辑模式检测与窗口样式切换（`WS_THICKFRAME`）
/// - 编辑模式拖拽条（绿色 `#00d992`，支持原生窗口拖拽）
/// - 编辑模式边框高亮
///
/// 插件只需提供一个实现了 `WidgetContent` 的内容组件，
/// `WidgetWindow` 会自动在其上方叠加窗口级 UI。
pub struct WidgetWindow<T: WidgetContent> {
    content: Entity<T>,
    last_edit_mode: Option<bool>,
    theme_sub: Option<Subscription>,
}

impl<T: WidgetContent> WidgetWindow<T> {
    /// 创建一个新的小组件窗口容器
    ///
    /// # 参数
    /// * `content` - 实现了 `WidgetContent` 的插件内容 Entity
    pub fn new(content: Entity<T>) -> Self {
        Self {
            content,
            last_edit_mode: None,
            theme_sub: None,
        }
    }
}

impl<T: WidgetContent> Render for WidgetWindow<T> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 首次渲染时订阅全局 ActiveTheme，主题切换时通过 GPUI 原生 notify 链路同时通知外层容器与插件内容视图，
        // 确保非激活桌面小组件无需点击即可实时重绘新主题。
        if self.theme_sub.is_none() {
            let content = self.content.clone();
            self.theme_sub = Some(cx.observe_global::<crate::theme::ActiveTheme>(
                move |_this, cx| {
                    content.update(cx, |_, cx| cx.notify());
                    cx.notify();
                },
            ));
        }

        let is_edit_mode = cx.try_global::<UIState>().is_some_and(|s| s.is_edit_mode);

        // 仅在编辑模式状态发生变化时更新窗口样式（WS_THICKFRAME 切换），避免每帧调用 GetWindowLongW
        if self.last_edit_mode != Some(is_edit_mode) {
            self.last_edit_mode = Some(is_edit_mode);
            update_window_edit_mode(window, is_edit_mode);
        }

        let content = self.content.read(cx);
        let plugin_id = content.plugin_id();
        let is_enabled = cx
            .try_global::<UIState>()
            .map(|s| s.is_plugin_enabled(plugin_id))
            .unwrap_or(false);

        if !is_enabled {
            return div().size_full().bg(rgba(0x00000000));
        }

        let drag_label = content.drag_label();
        let show_drag = content.show_drag_handle();

        let widget_theme = crate::theme::active_theme(cx).widget;

        // 编辑模式拖拽条
        let drag_handle = if is_edit_mode && show_drag {
            let bar_bg = widget_theme.edit_bar_bg;
            let bar_hover = crate::theme::with_alpha(bar_bg, 0.82);
            Some(
                div()
                    .w_full()
                    .h(px(28.0))
                    .bg(bar_bg)
                    .flex()
                    .justify_center()
                    .items_center()
                    .flex_shrink_0()
                    .id(SharedString::from(format!("{}-drag", plugin_id)))
                    .cursor_pointer()
                    .hover(move |s| s.bg(bar_hover))
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        start_window_drag(window);
                    })
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(widget_theme.text_on_accent)
                            .child(format!(":: {} ::", drag_label)),
                    ),
            )
        } else {
            None
        };

        let root = div()
            .flex()
            .flex_col()
            .size_full()
            .font_family(widget_theme.font_family());
        let root = if is_edit_mode {
            root.border_1().border_color(widget_theme.edit_border)
        } else {
            root
        };

        root.children(drag_handle).child(self.content.clone())
    }
}

/// 创建标准小组件窗口选项（纯透明背景，适合有自身背景色的组件如 Sticky）
///
/// 封装所有插件窗口共用的 `WindowOptions` 样板配置：
/// 无标题栏、透明背景、PopUp 类型、不可缩放。
/// 位置由 `resolve_plugin_bounds` 从已保存配置中恢复。
///
/// # 参数
/// * `cx` - GPUI 应用上下文
/// * `plugin_id` - 插件 ID，用于从配置中读取已保存位置
/// * `default_bounds` - 默认位置和大小 `(x, y, width, height)`
pub fn default_widget_window_options(
    cx: &App,
    plugin_id: &str,
    default_bounds: (f32, f32, f32, f32),
) -> WindowOptions {
    let resolved = crate::resolve_plugin_window_bounds(cx, plugin_id, default_bounds);

    WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        // 桌面小组件常驻非激活态，静止时 GPUI 不会重绘；禁用非激活节流确保切主题首帧立即上屏
        inactive_frame_interval: None,
        display_id: resolved.display_id,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(px(resolved.x), px(resolved.y)),
            size(px(resolved.width), px(resolved.height)),
        ))),
        ..Default::default()
    }
}

/// 创建按当前主题自适应材质的小组件窗口选项
///
/// - 当主题为 `SurfaceMode::Blurred` 时使用 `WindowBackgroundAppearance::Blurred`
/// - 当主题为 `SurfaceMode::PureTransparent` 或 `SurfaceMode::Solid` 时使用 `Transparent`
pub fn default_widget_window_options_themed(
    cx: &App,
    plugin_id: &str,
    default_bounds: (f32, f32, f32, f32),
) -> WindowOptions {
    let resolved = crate::resolve_plugin_window_bounds(cx, plugin_id, default_bounds);
    let _ = crate::theme::active_theme(cx);

    WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::PopUp,
        is_resizable: false,
        // 桌面小组件常驻非激活态，静止时 GPUI 不会重绘；禁用非激活节流确保切主题首帧立即上屏
        inactive_frame_interval: None,
        display_id: resolved.display_id,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::new(px(resolved.x), px(resolved.y)),
            size(px(resolved.width), px(resolved.height)),
        ))),
        ..Default::default()
    }
}

/// 创建标准小组件窗口选项（根据当前主题自动适配毛玻璃或纯透明背景）
pub fn default_widget_window_options_blurred(
    cx: &App,
    plugin_id: &str,
    default_bounds: (f32, f32, f32, f32),
) -> WindowOptions {
    default_widget_window_options_themed(cx, plugin_id, default_bounds)
}

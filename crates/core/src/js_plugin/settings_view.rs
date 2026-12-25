use gpui::*;
use gpui_component::input::InputState;
use serde_json::{Map, Value};
use std::collections::HashMap;

use super::config_store::{
    bump_js_config_revision, load_effective_config_map, write_plugin_config_to_dir,
};
use super::manifest::{JsSettingFieldType, JsWidgetManifest};
use super::settings_fields::render_field;
use crate::{settings_card, settings_page_header, settings_section_header};

/// 根据 `manifest.settings_schema` 自动生成的控制面板内嵌设置视图
pub struct JsSettingsView {
    pub(super) manifest: JsWidgetManifest,
    pub(super) text_inputs: HashMap<String, Entity<InputState>>,
    pub(super) bool_values: HashMap<String, bool>,
    pub(super) select_values: HashMap<String, String>,
    notice: Option<(bool, String)>,
}

impl JsSettingsView {
    pub fn new(manifest: JsWidgetManifest, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let effective = load_effective_config_map(&manifest.root_dir, &manifest);
        let mut text_inputs = HashMap::new();
        let mut bool_values = HashMap::new();
        let mut select_values = HashMap::new();

        for field in &manifest.settings_schema {
            let current = effective.get(&field.key).unwrap_or(&field.default);
            match field.field_type {
                JsSettingFieldType::Boolean => {
                    bool_values.insert(field.key.clone(), current.as_bool().unwrap_or(false));
                }
                JsSettingFieldType::Select => {
                    let initial = current
                        .as_str()
                        .map(|s| s.to_string())
                        .or_else(|| field.options.first().cloned())
                        .unwrap_or_default();
                    select_values.insert(field.key.clone(), initial);
                }
                JsSettingFieldType::Text
                | JsSettingFieldType::Number
                | JsSettingFieldType::Secret => {
                    let initial = value_to_input_string(current);
                    let placeholder = field.placeholder.clone().unwrap_or_default();
                    let is_secret = field.field_type == JsSettingFieldType::Secret;
                    let input = cx.new(|cx| {
                        let mut s = InputState::new(window, cx).placeholder(placeholder);
                        if is_secret {
                            s = s.masked(true);
                        }
                        s.set_value(initial, window, cx);
                        s
                    });
                    text_inputs.insert(field.key.clone(), input);
                }
            }
        }

        Self {
            manifest,
            text_inputs,
            bool_values,
            select_values,
            notice: None,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let mut obj: Map<String, Value> =
            load_effective_config_map(&self.manifest.root_dir, &self.manifest);

        for field in &self.manifest.settings_schema {
            match field.field_type {
                JsSettingFieldType::Boolean => {
                    let val = *self.bool_values.get(&field.key).unwrap_or(&false);
                    obj.insert(field.key.clone(), Value::Bool(val));
                }
                JsSettingFieldType::Select => {
                    let val = self
                        .select_values
                        .get(&field.key)
                        .cloned()
                        .unwrap_or_default();
                    obj.insert(field.key.clone(), Value::String(val));
                }
                JsSettingFieldType::Text | JsSettingFieldType::Secret => {
                    let val = self
                        .text_inputs
                        .get(&field.key)
                        .map(|i| i.read(cx).value().trim().to_string())
                        .unwrap_or_default();
                    obj.insert(field.key.clone(), Value::String(val));
                }
                JsSettingFieldType::Number => {
                    let raw = self
                        .text_inputs
                        .get(&field.key)
                        .map(|i| i.read(cx).value().trim().to_string())
                        .unwrap_or_default();
                    let Some(mut clamped) = raw.parse::<f64>().ok().filter(|n| n.is_finite())
                    else {
                        self.notice = Some((false, format!("「{}」请输入合法数值", field.label)));
                        cx.notify();
                        return;
                    };
                    if let Some(min) = field.min {
                        clamped = clamped.max(min);
                    }
                    if let Some(max) = field.max {
                        clamped = clamped.min(max);
                    }
                    let json_num = if clamped.fract() == 0.0 && field.default.is_i64() {
                        Value::from(clamped as i64)
                    } else {
                        serde_json::Number::from_f64(clamped)
                            .map(Value::Number)
                            .unwrap_or_else(|| Value::from(0))
                    };
                    obj.insert(field.key.clone(), json_num);
                }
            }
        }

        let raw = Value::Object(obj).to_string();
        match write_plugin_config_to_dir(&self.manifest.root_dir, &raw) {
            Ok(()) => {
                bump_js_config_revision(cx, &self.manifest.id);
                self.notice = Some((true, "配置已保存并同步至小组件".to_string()));
                cx.refresh_windows();
            }
            Err(err) => {
                self.notice = Some((false, format!("保存失败：{err}")));
            }
        }
        cx.notify();
    }

    fn reset_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in &self.manifest.settings_schema {
            let def = if !field.default.is_null() {
                &field.default
            } else {
                self.manifest
                    .settings
                    .get(&field.key)
                    .unwrap_or(&Value::Null)
            };
            match field.field_type {
                JsSettingFieldType::Boolean => {
                    self.bool_values
                        .insert(field.key.clone(), def.as_bool().unwrap_or(false));
                }
                JsSettingFieldType::Select => {
                    let v = def
                        .as_str()
                        .map(|s| s.to_string())
                        .or_else(|| field.options.first().cloned())
                        .unwrap_or_default();
                    self.select_values.insert(field.key.clone(), v);
                }
                JsSettingFieldType::Text
                | JsSettingFieldType::Number
                | JsSettingFieldType::Secret => {
                    if let Some(input) = self.text_inputs.get(&field.key) {
                        let s = value_to_input_string(def);
                        input.update(cx, |state, cx| {
                            state.set_value(s, window, cx);
                        });
                    }
                }
            }
        }
        self.notice = Some((true, "已恢复默认值，点击「保存配置」生效".to_string()));
        cx.notify();
    }
}

fn value_to_input_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

impl Render for JsSettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::theme::active_theme(cx).panel;
        let accent_hover = crate::theme::with_alpha(t.accent, 0.86);
        let hover_bg = t.bg_hover;
        let subtitle = if self.manifest.description.trim().is_empty() {
            "管理此 JavaScript 扩展的运行参数".to_string()
        } else {
            self.manifest.description.clone()
        };
        let fields = self.manifest.settings_schema.clone();
        let last_idx = fields.len().saturating_sub(1);
        let (notice_ok, notice_text) = match &self.notice {
            Some((ok, msg)) => (*ok, msg.clone()),
            None => (true, String::new()),
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(14.0))
            .child(settings_page_header(self.manifest.name.clone(), subtitle))
            .child(settings_section_header("扩展参数"))
            .child(
                settings_card().children(
                    fields
                        .iter()
                        .enumerate()
                        .map(|(idx, field)| render_field(self, field, idx < last_idx, cx)),
                ),
            )
            .child(
                div()
                    .pt(px(12.0))
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if notice_ok { t.success } else { t.danger })
                            .child(notice_text),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("js-settings-reset-btn")
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .rounded(px(t.shape.radius_control))
                                    .border_1()
                                    .border_color(t.border)
                                    .bg(t.bg_elevated)
                                    .hover(move |s| s.bg(hover_bg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reset_defaults(window, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text_primary)
                                            .child("恢复默认"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("js-settings-save-btn")
                                    .px(px(18.0))
                                    .py(px(8.0))
                                    .rounded(px(t.shape.radius_control))
                                    .bg(t.accent)
                                    .hover(move |s| s.bg(accent_hover))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save(cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_on_accent)
                                            .child("保存配置"),
                                    ),
                            ),
                    ),
            )
    }
}

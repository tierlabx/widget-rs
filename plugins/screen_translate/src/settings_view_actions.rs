use crate::config::ScreenTranslateConfig;
use crate::dict_installer;
use crate::export;
use crate::history;
use crate::ocr_assets;
use crate::settings_view::TranslateSettingsView;
use gpui::*;
use std::time::Duration;

impl TranslateSettingsView {
    pub(crate) fn ensure_download_poll(&mut self, cx: &mut Context<Self>) {
        if self.polling_downloads {
            return;
        }
        self.polling_downloads = true;
        cx.spawn(
            async move |this: WeakEntity<Self>, cx: &mut AsyncApp| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let active =
                    ocr_assets::is_paddle_downloading() || dict_installer::is_dict_downloading();
                let updated = this.update(cx, |view, cx| {
                    if !active {
                        view.polling_downloads = false;
                    }
                    cx.notify();
                });
                if updated.is_err() || !active {
                    break;
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_and_apply(&mut self, cx: &mut Context<Self>) {
        let raw_color = self.highlight_color_input.read(cx).value().to_string();
        if let Some(normalized) = ScreenTranslateConfig::normalize_hex_color(&raw_color) {
            self.config.highlight_color = normalized;
        } else {
            self.config.highlight_color = "#fde047".to_string();
        }
        self.config.dict_db_path = self.dict_path_input.read(cx).value().trim().to_string();
        self.config.ai_base_url = self.ai_url_input.read(cx).value().trim().to_string();
        self.config.ai_model = self.ai_model_input.read(cx).value().trim().to_string();
        self.config.ai_vision_model = self
            .ai_vision_model_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        self.config.ai_api_key = self.ai_key_input.read(cx).value().trim().to_string();
        self.config.save_to_app(cx);
        crate::reload_hotkey(cx);
        self.saved_notice = Some("配置已保存并生效".to_string());
    }

    pub(crate) fn begin_hotkey_recording(
        &mut self,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recording_hotkey = true;
        focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn handle_hotkey_keydown(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if !self.recording_hotkey {
            return;
        }
        let key = ev.keystroke.key.to_ascii_lowercase();
        if key == "escape" {
            self.recording_hotkey = false;
            cx.notify();
            return;
        }
        if matches!(key.as_str(), "control" | "alt" | "shift" | "platform") {
            return;
        }

        let mut mods = Vec::new();
        if ev.keystroke.modifiers.control {
            mods.push("Ctrl".to_string());
        }
        if ev.keystroke.modifiers.alt {
            mods.push("Alt".to_string());
        }
        if ev.keystroke.modifiers.shift {
            mods.push("Shift".to_string());
        }
        if ev.keystroke.modifiers.platform {
            mods.push("Win".to_string());
        }
        if mods.is_empty() && !key.starts_with('f') {
            self.saved_notice =
                Some("请至少搭配 Ctrl / Alt / Shift / Win 中的一个修饰键".to_string());
            cx.notify();
            return;
        }

        let norm_key = match key.as_str() {
            "space" => "Space".to_string(),
            "tab" => "Tab".to_string(),
            "insert" => "Insert".to_string(),
            "delete" => "Delete".to_string(),
            "home" => "Home".to_string(),
            "end" => "End".to_string(),
            "pageup" => "PageUp".to_string(),
            "pagedown" => "PageDown".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            s if s.starts_with('f') || s.len() == 1 => s.to_ascii_uppercase(),
            _ => {
                self.saved_notice = Some(format!("不支持的主键：{key}"));
                cx.notify();
                return;
            }
        };

        self.config.hotkey_modifiers = mods;
        self.config.hotkey_key = norm_key;
        self.recording_hotkey = false;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn reset_default_hotkey(&mut self, cx: &mut Context<Self>) {
        self.config.hotkey_modifiers = vec!["Alt".to_string()];
        self.config.hotkey_key = "D".to_string();
        self.recording_hotkey = false;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn set_ocr_engine(&mut self, engine: String, cx: &mut Context<Self>) {
        if self.config.ocr_engine == "paddle_onnx" && engine != "paddle_onnx" {
            crate::ocr_paddle::release_paddle_sessions();
        }
        self.config.ocr_engine = engine;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn toggle_uia_first(&mut self, cx: &mut Context<Self>) {
        self.config.uia_first = !self.config.uia_first;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn start_paddle_download(&mut self, cx: &mut Context<Self>) {
        ocr_assets::start_paddle_download_async(cx);
        self.ensure_download_poll(cx);
        cx.notify();
    }

    pub(crate) fn clean_paddle_assets(&mut self, cx: &mut Context<Self>) {
        let _ = ocr_assets::delete_paddle_assets();
        self.saved_notice = Some("已清理本地 PaddleOCR 模型".to_string());
        cx.notify();
    }

    pub(crate) fn cycle_ocr_language(&mut self, opts: &[String], cx: &mut Context<Self>) {
        let idx = opts
            .iter()
            .position(|l| l == &self.config.ocr_language)
            .map(|i| (i + 1) % opts.len())
            .unwrap_or(0);
        self.config.ocr_language = opts[idx].clone();
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn cycle_capture_preset(&mut self, cx: &mut Context<Self>) {
        self.config.capture_preset = match self.config.capture_preset.as_str() {
            "compact" => "standard".to_string(),
            "standard" => "wide".to_string(),
            _ => "compact".to_string(),
        };
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn start_dict_download(&mut self, cx: &mut Context<Self>) {
        dict_installer::start_dict_download_async(cx);
        self.ensure_download_poll(cx);
        cx.notify();
    }

    pub(crate) fn delete_default_dict(&mut self, cx: &mut Context<Self>) {
        let _ = dict_installer::delete_default_dict();
        self.saved_notice = Some("已删除默认离线词典".to_string());
        cx.notify();
    }

    pub(crate) fn toggle_ai_enabled(&mut self, cx: &mut Context<Self>) {
        self.config.ai_enabled = !self.config.ai_enabled;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn toggle_ai_include_screenshot(&mut self, cx: &mut Context<Self>) {
        self.config.ai_include_screenshot = !self.config.ai_include_screenshot;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn toggle_save_screenshots(&mut self, cx: &mut Context<Self>) {
        self.config.save_screenshots = !self.config.save_screenshots;
        self.save_and_apply(cx);
        cx.notify();
    }

    pub(crate) fn toggle_export_starred_only(&mut self, cx: &mut Context<Self>) {
        self.export_starred_only = !self.export_starred_only;
        cx.notify();
    }

    pub(crate) fn run_export(&mut self, ext: &str, cx: &mut Context<Self>) {
        let items = history::load_all_history(self.export_starred_only).unwrap_or_default();
        if items.is_empty() {
            self.export_notice = Some("暂无可导出的查词记录".to_string());
            cx.notify();
            return;
        }
        let path = export::default_export_path(ext);
        let res = match ext {
            "csv" => export::export_csv(&items, &path),
            "json" => export::export_json(&items, &path),
            _ => export::export_anki_apkg(&items, &path),
        };
        match res {
            Ok(count) => {
                export::reveal_file_in_explorer(&path);
                self.export_notice = Some(format!("已导出 {count} 条：{}", path.display()));
            }
            Err(e) => self.export_notice = Some(format!("导出失败：{e}")),
        }
        cx.notify();
    }
}

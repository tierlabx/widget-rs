use gpui::{App, BorrowAppContext, Global};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;

use super::manifest::JsWidgetManifest;

/// 插件私有 `config.json` 允许的最大字节数（256 KB）
pub const MAX_CONFIG_BYTES: usize = 256 * 1024;

/// 全局 JS 插件配置修订号（设置页保存或 JS 调用 `write_config` 后递增，驱动小组件实时刷新）
#[derive(Default, Clone)]
pub struct JsConfigRevision(pub HashMap<String, u64>);
impl Global for JsConfigRevision {}

/// 递增指定 JS 插件的配置修订号
pub fn bump_js_config_revision(cx: &mut App, plugin_id: &str) {
    if cx.try_global::<JsConfigRevision>().is_none() {
        cx.set_global(JsConfigRevision::default());
    }
    cx.update_global::<JsConfigRevision, _>(|rev, _| {
        let entry = rev.0.entry(plugin_id.to_string()).or_insert(0);
        *entry = entry.wrapping_add(1);
    });
}

/// 读取指定 JS 插件的配置修订号
pub fn get_js_config_revision(cx: &App, plugin_id: &str) -> u64 {
    cx.try_global::<JsConfigRevision>()
        .and_then(|rev| rev.0.get(plugin_id).copied())
        .unwrap_or(0)
}

/// 校验插件 ID 是否安全（禁止路径穿越、`..`、斜杠与盘符）
pub fn validate_plugin_id(id: &str) -> bool {
    crate::marketplace::validate_plugin_id(id).is_ok()
}

/// 读取指定插件目录下的有效配置 JSON 字符串（优先 `config.json`，其次回退 `manifest.settings`）
pub fn read_plugin_config_for_dir(root_dir: &Path, manifest_settings: &Value) -> String {
    let config_path = root_dir.join("config.json");
    if config_path.is_file() {
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            if content.len() <= MAX_CONFIG_BYTES {
                return content;
            }
        }
    }
    if !manifest_settings.is_null() {
        return manifest_settings.to_string();
    }
    "{}".to_string()
}

/// 合并 schema 默认值、`manifest.settings` 与私有 `config.json`，生成完整配置对象
pub fn load_effective_config_map(
    root_dir: &Path,
    manifest: &JsWidgetManifest,
) -> Map<String, Value> {
    let mut map = Map::new();
    for field in &manifest.settings_schema {
        if !field.default.is_null() {
            map.insert(field.key.clone(), field.default.clone());
        }
    }
    if let Value::Object(obj) = &manifest.settings {
        for (k, v) in obj {
            map.insert(k.clone(), v.clone());
        }
    }
    let config_path = root_dir.join("config.json");
    if config_path.is_file() {
        if let Ok(raw) = std::fs::read_to_string(&config_path) {
            if raw.len() <= MAX_CONFIG_BYTES {
                if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw) {
                    for (k, v) in obj {
                        map.insert(k, v);
                    }
                }
            }
        }
    }
    map
}

/// 原子写入插件私有 `config.json`（校验 <= 256 KB 与合法 JSON 对象，Windows 使用 `MoveFileExW` 覆盖替换）
pub fn write_plugin_config_to_dir(root_dir: &Path, raw_json: &str) -> Result<(), String> {
    if raw_json.len() > MAX_CONFIG_BYTES {
        return Err(format!("配置体积超出上限（{} 字节）", MAX_CONFIG_BYTES));
    }
    let parsed: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("配置不是合法 JSON: {e}"))?;
    if !parsed.is_object() {
        return Err("插件配置根节点必须为 JSON 对象".to_string());
    }
    let pretty =
        serde_json::to_string_pretty(&parsed).map_err(|e| format!("序列化配置失败: {e}"))?;
    if pretty.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "格式化后配置体积超出上限（{} 字节）",
            MAX_CONFIG_BYTES
        ));
    }

    if !root_dir.exists() {
        return Err("插件目录不存在".to_string());
    }
    let target = root_dir.join("config.json");
    let tmp = root_dir.join("config.json.tmp");
    std::fs::write(&tmp, pretty.as_bytes()).map_err(|e| format!("写入临时配置文件失败: {e}"))?;

    if let Err(err) = atomic_replace_file(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("原子替换配置文件失败: {err}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let src_w: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::rename(src, dst).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_plugin_id_blocks_traversal() {
        assert!(validate_plugin_id("clock"));
        assert!(validate_plugin_id("weather-clock_v2"));
        assert!(!validate_plugin_id(""));
        assert!(!validate_plugin_id("."));
        assert!(!validate_plugin_id(".."));
        assert!(!validate_plugin_id("../secret"));
        assert!(!validate_plugin_id("a\\b"));
        assert!(!validate_plugin_id("a/b"));
        assert!(!validate_plugin_id("C:test"));
    }

    #[test]
    fn test_atomic_write_config_rejects_invalid_and_overwrites() {
        let dir =
            std::env::temp_dir().join(format!("widget-rs-cfg-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert!(write_plugin_config_to_dir(&dir, "not-json").is_err());
        assert!(write_plugin_config_to_dir(&dir, "[1,2,3]").is_err());
        let huge = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_CONFIG_BYTES + 16));
        assert!(write_plugin_config_to_dir(&dir, &huge).is_err());

        write_plugin_config_to_dir(&dir, r#"{"city":"上海"}"#).unwrap();
        // 第二次覆盖写入验证 Windows MoveFileExW 正确替换
        write_plugin_config_to_dir(&dir, r#"{"city":"北京","unit":"C"}"#).unwrap();
        let saved = read_plugin_config_for_dir(&dir, &Value::Null);
        let parsed: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(parsed["city"], "北京");
        assert_eq!(parsed["unit"], "C");
        assert!(!dir.join("config.json.tmp").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

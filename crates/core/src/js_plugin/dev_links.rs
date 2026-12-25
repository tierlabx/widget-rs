use std::path::{Path, PathBuf};

use super::manifest::JsWidgetManifest;

fn dev_links_file() -> PathBuf {
    crate::get_data_dir().join("dev_extensions.json")
}

fn normalize_dir(dir: &Path) -> PathBuf {
    dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf())
}

fn load_from_path(file: &Path) -> Vec<PathBuf> {
    if !file.is_file() {
        return Vec::new();
    }
    let Ok(raw) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) else {
        return Vec::new();
    };
    list.into_iter().map(PathBuf::from).collect()
}

fn save_to_path(file: &Path, dirs: &[PathBuf]) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败: {e}"))?;
    }
    let list: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    let json = serde_json::to_string_pretty(&list).map_err(|e| format!("序列化失败: {e}"))?;
    std::fs::write(file, json).map_err(|e| format!("写入 dev_extensions.json 失败: {e}"))
}

/// 读取当前注册的全部本地开发扩展目录（自动过滤已删除的无效路径）
pub fn load_dev_extension_dirs() -> Vec<PathBuf> {
    load_from_path(&dev_links_file())
        .into_iter()
        .filter(|p| p.is_dir())
        .collect()
}

/// 注册一个新的本地开发扩展目录（校验存在且清单可解析）
pub fn add_dev_extension_dir(dir: &Path) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err("所选路径不是有效目录".to_string());
    }
    JsWidgetManifest::load_from_dir(dir).map_err(|e| format!("扩展清单校验失败: {e}"))?;
    let norm = normalize_dir(dir);
    let file = dev_links_file();
    let mut list = load_from_path(&file);
    if !list.iter().any(|p| normalize_dir(p) == norm) {
        list.push(norm.clone());
        save_to_path(&file, &list)?;
    }
    Ok(norm)
}

/// 取消链接指定本地开发扩展目录
pub fn remove_dev_extension_dir(dir: &Path) -> Result<bool, String> {
    let norm = normalize_dir(dir);
    let file = dev_links_file();
    let mut list = load_from_path(&file);
    let before = list.len();
    list.retain(|p| normalize_dir(p) != norm);
    let changed = list.len() < before;
    if changed {
        save_to_path(&file, &list)?;
    }
    Ok(changed)
}

/// 判断给定目录是否属于本地开发链接目录（用于自动开启热重载 Watcher）
pub fn is_dev_extension_dir(dir: &Path) -> bool {
    let norm = normalize_dir(dir);
    load_dev_extension_dirs()
        .into_iter()
        .any(|p| normalize_dir(&p) == norm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dev_links_save_load_dedup_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("widget-rs-devlinks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let file = tmp.join("dev_extensions.json");

        let dirs = vec![tmp.join("ext_a"), tmp.join("ext_b")];
        save_to_path(&file, &dirs).unwrap();
        let loaded = load_from_path(&file);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0], dirs[0]);
        assert_eq!(loaded[1], dirs[1]);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

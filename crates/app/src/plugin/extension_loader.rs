use std::path::{Path, PathBuf};
use std::sync::Arc;
use widget_core::js_plugin::{load_dev_extension_dirs, JsPlugin, JsWidgetManifest};
use widget_core::marketplace::is_newer_version;
use widget_core::Plugin;

/// 从指定目录加载单个外部 JS 扩展插件
pub fn load_single_extension(dir: &Path) -> anyhow::Result<Arc<dyn Plugin>> {
    let js_plugin = JsPlugin::load_from_dir(dir)?;
    Ok(Arc::new(js_plugin))
}

/// 扫描并发现所有外部 JS 扩展插件（本地开发链接目录优先）
pub fn scan_and_load_extensions() -> Vec<Arc<dyn Plugin>> {
    // 启动时尝试同步随安装包分发的内置扩展（若版本更高则更新代码并保留用户 config.json）
    sync_builtin_extensions();

    let mut plugins: Vec<Arc<dyn Plugin>> = Vec::new();
    let mut scanned_paths: Vec<PathBuf> = Vec::new();
    let mut loaded_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    // 1. 优先加载通过 Dev Link 注册的本地开发目录（支持热重载）
    for dev_dir in load_dev_extension_dirs() {
        load_extension_dir(&dev_dir, &mut plugins, &mut scanned_paths, &mut loaded_ids);
    }

    // 2. 扫描所有已知的扩展根目录（AppData > exe 同级 > resources > 本地开发目录）
    for ext_dir in widget_core::get_all_extension_dirs() {
        scan_directory(&ext_dir, &mut plugins, &mut scanned_paths, &mut loaded_ids);
    }

    println!(
        "[ExtensionLoader] 扫描完成，成功装载 {} 个外部 JS 扩展小组件",
        plugins.len()
    );
    plugins
}

fn scan_directory(
    base_dir: &Path,
    plugins: &mut Vec<Arc<dyn Plugin>>,
    scanned_paths: &mut Vec<PathBuf>,
    loaded_ids: &mut std::collections::HashSet<String>,
) {
    if !base_dir.exists() || !base_dir.is_dir() {
        return;
    }

    let entries = match std::fs::read_dir(base_dir) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("[ExtensionLoader] 读取目录 {:?} 失败: {}", base_dir, err);
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_extension_dir(&path, plugins, scanned_paths, loaded_ids);
        }
    }
}

fn load_extension_dir(
    path: &Path,
    plugins: &mut Vec<Arc<dyn Plugin>>,
    scanned_paths: &mut Vec<PathBuf>,
    loaded_ids: &mut std::collections::HashSet<String>,
) {
    let has_manifest = path.join("manifest.json").exists()
        || path.join("widget.json").exists()
        || path.join("gpui-shell.json").exists();
    if !has_manifest {
        return;
    }

    if let Ok(canonical) = path.canonicalize() {
        if scanned_paths.contains(&canonical) {
            return;
        }
        scanned_paths.push(canonical);
    }

    match JsPlugin::load_from_dir(path) {
        Ok(js_plugin) => {
            let id = js_plugin.id().to_string();
            if loaded_ids.contains(&id) {
                return;
            }
            loaded_ids.insert(id);

            println!(
                "[ExtensionLoader] 成功加载外部 JS 扩展: [{}] {} (版本 {})",
                js_plugin.id(),
                js_plugin.name(),
                js_plugin.version()
            );
            plugins.push(Arc::new(js_plugin));
        }
        Err(err) => {
            eprintln!("[ExtensionLoader] 加载扩展目录 {:?} 失败: {}", path, err);
        }
    }
}

/// 同步随安装包分发的内置扩展到用户数据目录：新装全量复制，旧版升级时跳过用户 `config.json`
fn sync_builtin_extensions() {
    let app_data_ext = widget_core::get_extensions_dir();

    let mut candidate_sources = Vec::new();
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidate_sources.push(exe_dir.join("extensions"));
            candidate_sources.push(exe_dir.join("resources").join("extensions"));
        }
    }
    candidate_sources.push(PathBuf::from("extensions"));

    for src_dir in candidate_sources {
        if !src_dir.exists() || !src_dir.is_dir() {
            continue;
        }
        if let (Ok(src_c), Ok(dst_c)) = (src_dir.canonicalize(), app_data_ext.canonicalize()) {
            if src_c == dst_c {
                continue;
            }
        }

        if let Ok(entries) = std::fs::read_dir(&src_dir) {
            for entry in entries.flatten() {
                let src_item = entry.path();
                if !src_item.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let dst_item = app_data_ext.join(&name);
                if !dst_item.exists() {
                    let _ = copy_dir_all(&src_item, &dst_item, false);
                } else if should_upgrade_builtin(&src_item, &dst_item) {
                    let _ = copy_dir_all(&src_item, &dst_item, true);
                }
            }
        }
    }
}

fn should_upgrade_builtin(src_dir: &Path, dst_dir: &Path) -> bool {
    let Ok(src_manifest) = JsWidgetManifest::load_from_dir(src_dir) else {
        return false;
    };
    let Ok(dst_manifest) = JsWidgetManifest::load_from_dir(dst_dir) else {
        return false;
    };
    src_manifest.id == dst_manifest.id
        && is_newer_version(&src_manifest.version, &dst_manifest.version)
}

fn copy_dir_all(src: &Path, dst: &Path, preserve_user_config: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_name = entry.file_name();
        if preserve_user_config && file_name == "config.json" {
            continue;
        }
        let ty = entry.file_type()?;
        let dst_child = dst.join(&file_name);
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst_child, preserve_user_config)?;
        } else {
            std::fs::copy(entry.path(), dst_child)?;
        }
    }
    Ok(())
}

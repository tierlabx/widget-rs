use gpui::*;
use std::path::{Path, PathBuf};

/// 解压 Zip 更新包并返回可执行文件路径
pub(crate) fn extract_zip_update(zip_path: &Path, base_dir: &Path) -> Result<PathBuf, String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("打开 zip 失败: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 zip 失败: {}", e))?;

    let extract_dir = base_dir.join("extracted");
    let _ = std::fs::create_dir_all(&extract_dir);

    let mut target_exe = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("读取 zip 项失败: {}", e))?;
        let outpath = match entry.enclosed_name() {
            Some(path) => extract_dir.join(path),
            None => continue,
        };

        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&outpath);
        } else {
            if let Some(p) = outpath.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut outfile =
                std::fs::File::create(&outpath).map_err(|e| format!("创建解压文件失败: {}", e))?;
            std::io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("写入解压文件失败: {}", e))?;

            if outpath
                .file_name()
                .is_some_and(|name| name == "widget-rs.exe")
            {
                target_exe = Some(outpath);
            }
        }
    }

    target_exe.ok_or_else(|| "未在更新包中找到 widget-rs.exe".to_string())
}

/// 启动独立 Updater Helper 完成无缝更新并退出当前应用
pub fn apply_update_and_restart(new_exe_path: &Path, is_installer: bool, cx: &mut App) {
    // 退出前先优雅保存当前所有运行中小部件的窗口位置与 loaded 状态
    widget_core::save_bounds_now(cx);

    if is_installer {
        // 降级模式：启动安装器向导并退出
        let _ = std::process::Command::new(new_exe_path).spawn();
        cx.quit();
        return;
    }

    let current_exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("[update] 无法获取当前程序路径: {}", e);
            return;
        }
    };

    let helper_dir = std::env::temp_dir().join("widget-rs-helper");
    let _ = std::fs::create_dir_all(&helper_dir);
    let helper_exe = helper_dir.join("widget-rs-updater.exe");

    // 将新版可执行文件复制一份作为独立 helper 进程启动
    if let Err(e) = std::fs::copy(new_exe_path, &helper_exe) {
        // 若复制失败，尝试复制当前 exe
        let _ = std::fs::copy(&current_exe, &helper_exe);
        eprintln!("[update] 准备 updater helper: {}", e);
    }

    let pid = std::process::id();
    let _ = std::process::Command::new(&helper_exe)
        .arg("--update-helper")
        .arg("--wait-pid")
        .arg(pid.to_string())
        .arg("--source")
        .arg(new_exe_path)
        .arg("--target")
        .arg(&current_exe)
        .spawn();

    cx.quit();
}

use std::path::Path;
use std::process::Command;

/// 运行 git 命令并返回 stdout
pub(super) fn git_cmd(args: &[&str], workspace_root: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(workspace_root)
        .output()
        .map_err(|e| format!("无法执行 git 命令: {}", e))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("git {} 失败: {}", args.join(" "), stderr.trim()))
    }
}

/// 获取最新的 v* tag
pub(super) fn get_latest_tag(workspace_root: &Path) -> Option<String> {
    git_cmd(
        &["describe", "--tags", "--abbrev=0", "--match", "v*"],
        workspace_root,
    )
    .ok()
}

/// 获取从指定 tag（或从项目开始）到 HEAD 的所有 commit 消息
pub(super) fn get_commits_since(tag: Option<&str>, workspace_root: &Path) -> Vec<String> {
    let range = match tag {
        Some(t) => format!("{}..HEAD", t),
        None => "HEAD".to_string(),
    };

    let args = vec!["log", &range, "--format=%s"];
    let output = git_cmd(&args, workspace_root).unwrap_or_default();

    if output.is_empty() {
        return Vec::new();
    }

    output.lines().map(|s| s.to_string()).collect()
}

/// 获取今天的日期（YYYY-MM-DD 格式）
pub(super) fn get_today_date() -> String {
    let output = Command::new("git")
        .args(["log", "-1", "--format=%cd", "--date=short"])
        .output();

    match output {
        Ok(o) if o.status.success() => {
            let date = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if date.len() == 10 {
                return date;
            }
            fallback_date()
        }
        _ => fallback_date(),
    }
}

/// 回退日期获取方式
fn fallback_date() -> String {
    let output = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output();

    match output {
        Ok(_) => {
            let ps = Command::new("powershell")
                .args(["-Command", "Get-Date -Format yyyy-MM-dd"])
                .output();
            match ps {
                Ok(o) if o.status.success() => {
                    String::from_utf8_lossy(&o.stdout).trim().to_string()
                }
                _ => "unknown".to_string(),
            }
        }
        _ => "unknown".to_string(),
    }
}

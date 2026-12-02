mod changelog;
mod git;

use std::path::Path;
use std::process::Command;

use changelog::{
    get_repo_url, parse_commit, update_cargo_toml, update_changelog, BumpLevel, CommitCategory,
    ParsedCommit, SemVer,
};
use git::{get_commits_since, get_latest_tag, git_cmd};

/// 执行版本发布流程
pub fn run_release(workspace_root: &Path, manual_version: Option<&str>, dry_run: bool) {
    println!("正在分析提交历史...\n");

    let latest_tag = get_latest_tag(workspace_root);
    let current_version = match &latest_tag {
        Some(tag) => SemVer::parse(tag).unwrap_or_else(|| {
            eprintln!("无法解析 tag '{}' 为语义版本号", tag);
            std::process::exit(1);
        }),
        None => {
            println!("未找到任何 v* tag，将从 0.0.0 开始");
            SemVer {
                major: 0,
                minor: 0,
                patch: 0,
            }
        }
    };

    println!("当前版本: v{}", current_version);
    if let Some(tag) = &latest_tag {
        println!("最新 tag:  {}", tag);
    }

    let raw_commits = get_commits_since(latest_tag.as_deref(), workspace_root);
    if raw_commits.is_empty() {
        println!("\n自上次 tag 以来没有新的提交，无需发布。");
        return;
    }

    println!("发现 {} 条新提交\n", raw_commits.len());

    let parsed: Vec<ParsedCommit> = raw_commits.iter().map(|m| parse_commit(m)).collect();

    let max_bump = parsed
        .iter()
        .map(|c| c.bump)
        .max()
        .unwrap_or(BumpLevel::None);

    if max_bump == BumpLevel::None && manual_version.is_none() {
        println!("所有提交均为非功能性变更 (chore/docs/ci 等)，无需发布。");
        println!("如需强制发布，请使用 --version 手动指定版本号。");
        return;
    }

    let new_version = match manual_version {
        Some(v) => SemVer::parse(v).unwrap_or_else(|| {
            eprintln!("无效的版本号格式: '{}'，期望格式: x.y.z", v);
            std::process::exit(1);
        }),
        None => current_version.bump(max_bump),
    };

    println!("下一个版本: v{}", new_version);

    let changelog_commits: Vec<_> = parsed
        .iter()
        .filter(|c| c.category != CommitCategory::Skip)
        .collect();

    if !changelog_commits.is_empty() {
        println!("\nCHANGELOG 条目:");
        for c in &changelog_commits {
            println!("  [{}] {}", c.category, c.message);
        }
    }

    if dry_run {
        println!("\n(dry-run 模式，未做任何修改)");
        return;
    }

    let version_str = new_version.to_string();

    println!("\n正在更新 Cargo.toml...");
    if let Err(e) = update_cargo_toml(workspace_root, &version_str, &current_version.to_string()) {
        eprintln!("更新 Cargo.toml 失败: {}", e);
        std::process::exit(1);
    }
    println!("Cargo.toml 已更新");

    println!("正在更新 CHANGELOG.md...");
    let repo_url = get_repo_url(workspace_root);
    let changelog_entries: Vec<_> = parsed
        .iter()
        .filter(|c| c.category != CommitCategory::Skip)
        .cloned()
        .collect();
    if let Err(e) = update_changelog(workspace_root, &version_str, &changelog_entries, &repo_url) {
        eprintln!("更新 CHANGELOG.md 失败: {}", e);
        std::process::exit(1);
    }
    println!("CHANGELOG.md 已更新");

    println!("正在更新 Cargo.lock...");
    let _ = Command::new("cargo")
        .args(["check", "--workspace"])
        .current_dir(workspace_root)
        .status();
    println!("Cargo.lock 已更新");

    println!("\n正在提交变更...");
    let commit_msg = format!("chore: release v{}", version_str);

    if let Err(e) = git_cmd(
        &["add", "Cargo.toml", "Cargo.lock", "CHANGELOG.md"],
        workspace_root,
    ) {
        eprintln!("git add 失败: {}", e);
        std::process::exit(1);
    }
    if let Err(e) = git_cmd(&["commit", "-m", &commit_msg], workspace_root) {
        eprintln!("git commit 失败: {}", e);
        std::process::exit(1);
    }

    let tag_name = format!("v{}", version_str);
    if let Err(e) = git_cmd(&["tag", &tag_name], workspace_root) {
        eprintln!("git tag 失败: {}", e);
        std::process::exit(1);
    }
    println!("已创建 tag: {}", tag_name);

    println!("\n正在推送到远程仓库...");
    if let Err(e) = git_cmd(&["push"], workspace_root) {
        eprintln!("git push 失败: {}", e);
        eprintln!("请手动执行: git push && git push --tags");
        std::process::exit(1);
    }
    if let Err(e) = git_cmd(&["push", "--tags"], workspace_root) {
        eprintln!("git push --tags 失败: {}", e);
        eprintln!("请手动执行: git push --tags");
        std::process::exit(1);
    }

    println!("\n发布完成! v{} 已推送到远程仓库。", version_str);
    println!("GitHub Actions 将自动触发打包流程。");
}

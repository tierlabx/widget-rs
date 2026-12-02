use std::fmt;
use std::fs;
use std::path::Path;

use super::git::get_today_date;

/// 版本号 bump 类型，按优先级从高到低排列
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BumpLevel {
    None,
    Patch,
    Minor,
    Major,
}

/// Conventional Commit 的分类结果
#[derive(Debug, Clone)]
pub(super) struct ParsedCommit {
    pub(super) message: String,
    pub(super) category: CommitCategory,
    pub(super) bump: BumpLevel,
}

/// CHANGELOG 分组类别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CommitCategory {
    Added,
    Fixed,
    Changed,
    Other,
    Skip,
}

impl fmt::Display for CommitCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommitCategory::Added => write!(f, "Added"),
            CommitCategory::Fixed => write!(f, "Fixed"),
            CommitCategory::Changed => write!(f, "Changed"),
            CommitCategory::Other => write!(f, "Other"),
            CommitCategory::Skip => write!(f, "Skip"),
        }
    }
}

/// 语义版本号
#[derive(Debug, Clone)]
pub(super) struct SemVer {
    pub(super) major: u64,
    pub(super) minor: u64,
    pub(super) patch: u64,
}

impl SemVer {
    /// 从字符串解析版本号（如 "0.1.5" 或 "v0.1.5"）
    pub(super) fn parse(s: &str) -> Option<SemVer> {
        let s = s.strip_prefix('v').unwrap_or(s);
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        Some(SemVer {
            major: parts[0].parse().ok()?,
            minor: parts[1].parse().ok()?,
            patch: parts[2].parse().ok()?,
        })
    }

    /// 根据 bump 级别计算下一个版本
    pub(super) fn bump(&self, level: BumpLevel) -> SemVer {
        match level {
            BumpLevel::Major => SemVer {
                major: self.major + 1,
                minor: 0,
                patch: 0,
            },
            BumpLevel::Minor => SemVer {
                major: self.major,
                minor: self.minor + 1,
                patch: 0,
            },
            BumpLevel::Patch => SemVer {
                major: self.major,
                minor: self.minor,
                patch: self.patch + 1,
            },
            BumpLevel::None => self.clone(),
        }
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// 解析单条 commit 消息，返回分类和 bump 级别
pub(super) fn parse_commit(message: &str) -> ParsedCommit {
    let msg = message.trim();

    if msg.contains("BREAKING CHANGE") || msg.contains("BREAKING-CHANGE") || msg.contains("!:") {
        return ParsedCommit {
            message: msg.to_string(),
            category: CommitCategory::Changed,
            bump: BumpLevel::Major,
        };
    }

    let prefix = extract_prefix(msg);
    match prefix {
        Some("feat") => ParsedCommit {
            message: extract_description(msg),
            category: CommitCategory::Added,
            bump: BumpLevel::Minor,
        },
        Some("fix") | Some("perf") => ParsedCommit {
            message: extract_description(msg),
            category: CommitCategory::Fixed,
            bump: BumpLevel::Patch,
        },
        Some("refactor") => ParsedCommit {
            message: extract_description(msg),
            category: CommitCategory::Changed,
            bump: BumpLevel::Patch,
        },
        Some("chore" | "docs" | "ci" | "style" | "test" | "build") => ParsedCommit {
            message: extract_description(msg),
            category: CommitCategory::Skip,
            bump: BumpLevel::None,
        },
        _ => ParsedCommit {
            message: msg.to_string(),
            category: CommitCategory::Other,
            bump: BumpLevel::Patch,
        },
    }
}

/// 提取 conventional commit 前缀（如 "feat"、"fix(scope)" → "fix"）
fn extract_prefix(msg: &str) -> Option<&str> {
    let colon_pos = msg.find(':')?;
    let prefix_part = &msg[..colon_pos];
    let prefix = if let Some(paren_pos) = prefix_part.find('(') {
        &prefix_part[..paren_pos]
    } else {
        prefix_part
    };
    let prefix = prefix.strip_suffix('!').unwrap_or(prefix);
    Some(prefix.trim())
}

/// 从 commit 消息中提取描述部分（去掉前缀）
fn extract_description(msg: &str) -> String {
    if let Some(pos) = msg.find(':') {
        msg[pos + 1..].trim().to_string()
    } else {
        msg.to_string()
    }
}

/// 更新根 Cargo.toml 中的所有版本号
pub(super) fn update_cargo_toml(
    workspace_root: &Path,
    new_version: &str,
    old_version: &str,
) -> Result<(), String> {
    let cargo_path = workspace_root.join("Cargo.toml");
    let content =
        fs::read_to_string(&cargo_path).map_err(|e| format!("无法读取 Cargo.toml: {}", e))?;

    let old_ver_quoted = format!("\"{}\"", old_version);
    let new_ver_quoted = format!("\"{}\"", new_version);

    let mut result = Vec::new();
    let mut in_workspace_package = false;
    let mut in_workspace_deps = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_workspace_package = trimmed == "[workspace.package]";
            in_workspace_deps = trimmed == "[workspace.dependencies]";
        }

        if (in_workspace_package
            && trimmed.starts_with("version")
            && trimmed.contains(&old_ver_quoted))
            || (in_workspace_deps && trimmed.contains("path") && trimmed.contains(&old_ver_quoted))
        {
            result.push(line.replace(&old_ver_quoted, &new_ver_quoted));
        } else {
            result.push(line.to_string());
        }
    }

    let mut output = result.join("\n");
    if content.ends_with('\n') {
        output.push('\n');
    }

    fs::write(&cargo_path, output).map_err(|e| format!("无法写入 Cargo.toml: {}", e))?;
    Ok(())
}

/// 生成 CHANGELOG 条目并更新文件
pub(super) fn update_changelog(
    workspace_root: &Path,
    version: &str,
    commits: &[ParsedCommit],
    repo_url: &str,
) -> Result<(), String> {
    let changelog_path = workspace_root.join("CHANGELOG.md");

    let today = get_today_date();
    let mut entry = format!("\n## [{version}]({repo_url}/releases/tag/v{version}) - {today}\n");

    for (cat, heading) in [
        (CommitCategory::Added, "Added"),
        (CommitCategory::Fixed, "Fixed"),
        (CommitCategory::Changed, "Changed"),
        (CommitCategory::Other, "Other"),
    ] {
        let items: Vec<_> = commits.iter().filter(|c| c.category == cat).collect();
        if !items.is_empty() {
            entry.push_str(&format!("\n### {heading}\n\n"));
            for c in items {
                entry.push_str(&format!("- {}\n", c.message));
            }
        }
    }

    let existing = if changelog_path.exists() {
        fs::read_to_string(&changelog_path).map_err(|e| format!("无法读取 CHANGELOG.md: {}", e))?
    } else {
        "# Changelog\n\nAll notable changes to this project will be documented in this file.\n\n\
             The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),\n\
             and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).\n\n\
             ## [Unreleased]\n"
            .to_string()
    };

    let new_content = if let Some(pos) = existing.find("## [Unreleased]") {
        let after_unreleased = pos + "## [Unreleased]".len();
        let insert_pos = existing[after_unreleased..]
            .find('\n')
            .map(|p| after_unreleased + p)
            .unwrap_or(after_unreleased);
        format!(
            "{}{}{}",
            &existing[..insert_pos],
            entry,
            &existing[insert_pos..]
        )
    } else {
        format!("{}\n{}", existing.trim(), entry)
    };

    fs::write(&changelog_path, new_content).map_err(|e| format!("无法写入 CHANGELOG.md: {}", e))?;
    Ok(())
}

/// 从 Cargo.toml 中提取 repository URL
pub(super) fn get_repo_url(workspace_root: &Path) -> String {
    let cargo_path = workspace_root.join("Cargo.toml");
    let content = fs::read_to_string(&cargo_path).unwrap_or_default();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("repository") && trimmed.contains('=') {
            if let Some(val) = trimmed.split('=').nth(1) {
                let url = val.trim().trim_matches('"').trim_end_matches(".git");
                if url.starts_with("http") {
                    return url.to_string();
                }
            }
        }
    }

    "https://github.com/tierlabx/widget-rs".to_string()
}

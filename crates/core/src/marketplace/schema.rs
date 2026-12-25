use gpui_component::IconName;
use serde::{Deserialize, Serialize};

/// 插件市场索引条目（对应远端 `marketplace.json` 中的单个插件元数据）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MarketplacePlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_author")]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub min_app_version: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    pub download_url: String,
    #[serde(default)]
    pub mirror_urls: Vec<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub permissions: Vec<String>,
}

fn default_author() -> String {
    "社区开发者".to_string()
}

fn default_icon() -> String {
    "WindowMaximize".to_string()
}

/// 插件市场索引本地缓存结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceCache {
    pub fetched_at_unix: u64,
    pub source_url: String,
    pub plugins: Vec<MarketplacePlugin>,
}

/// 兼容数组 `[...]` 或包装对象 `{ "plugins": [...] }` 两种远端索引格式
#[derive(Deserialize)]
#[serde(untagged)]
enum MarketplaceIndexEnvelope {
    List(Vec<MarketplacePlugin>),
    Wrapped { plugins: Vec<MarketplacePlugin> },
}

/// 解析远端市场 JSON 文本为插件列表，并自动过滤 ID 非法的条目
pub fn parse_marketplace_json(raw: &str) -> anyhow::Result<Vec<MarketplacePlugin>> {
    let envelope: MarketplaceIndexEnvelope = serde_json::from_str(raw)?;
    let list = match envelope {
        MarketplaceIndexEnvelope::List(items) => items,
        MarketplaceIndexEnvelope::Wrapped { plugins } => plugins,
    };

    let mut valid = Vec::with_capacity(list.len());
    let mut seen = std::collections::HashSet::new();
    for item in list {
        if validate_plugin_id(&item.id).is_ok() && seen.insert(item.id.clone()) {
            valid.push(item);
        }
    }
    Ok(valid)
}

impl MarketplacePlugin {
    /// 将图标字符串映射为 GPUI Component 图标
    pub fn parse_icon(&self) -> IconName {
        parse_icon_name(&self.icon)
    }

    /// 返回按优先级排序的去重下载候选 URL 列表（主源 + 镜像）
    pub fn candidate_download_urls(&self) -> Vec<String> {
        let mut urls = Vec::new();
        let mut push_unique = |u: &str| {
            let trimmed = u.trim();
            if !trimmed.is_empty() && !urls.iter().any(|existing| existing == trimmed) {
                urls.push(trimmed.to_string());
            }
        };

        push_unique(&self.download_url);
        for mirror in &self.mirror_urls {
            push_unique(mirror);
        }
        urls
    }
}

/// 将清单或市场图标名称映射为已验证的 `gpui_component::IconName`
pub fn parse_icon_name(icon: &str) -> IconName {
    match icon.trim().to_ascii_lowercase().as_str() {
        "folder" => IconName::Folder,
        "globe" | "web" => IconName::Globe,
        "check" | "done" => IconName::Check,
        "circlecheck" => IconName::CircleCheck,
        "palette" | "theme" => IconName::Palette,
        "plus" | "add" => IconName::Plus,
        "file" | "doc" => IconName::File,
        "star" | "favorite" => IconName::Star,
        "settings" | "gear" => IconName::Settings,
        "dashboard" | "layout" | "grid" => IconName::LayoutDashboard,
        "search" => IconName::Search,
        _ => IconName::WindowMaximize,
    }
}

/// 宽松解析语义化版本（自动剥离前导 `v`/`V` 并兼容 `x.y` 短版本号）
pub fn parse_semver_lenient(version: &str) -> Option<semver::Version> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(v) = semver::Version::parse(trimmed) {
        return Some(v);
    }

    // 兼容 "1.2" 形式，补全 patch 位后再次尝试解析
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() == 2 {
        let normalized = format!("{}.{}.0", parts[0], parts[1]);
        return semver::Version::parse(&normalized).ok();
    }
    None
}

/// 判断远端版本是否严格高于本地已安装版本
pub fn is_newer_version(remote: &str, local: &str) -> bool {
    match (parse_semver_lenient(remote), parse_semver_lenient(local)) {
        (Some(r), Some(l)) => r > l,
        _ => {
            let r = remote.trim().trim_start_matches(['v', 'V']);
            let l = local.trim().trim_start_matches(['v', 'V']);
            !r.is_empty() && r != l
        }
    }
}

/// 判断当前宿主应用版本是否满足插件声明的最低版本要求
pub fn is_app_version_compatible(min_app_version: Option<&str>, current_app_version: &str) -> bool {
    let Some(required_raw) = min_app_version.map(str::trim).filter(|s| !s.is_empty()) else {
        return true;
    };
    match (
        parse_semver_lenient(current_app_version),
        parse_semver_lenient(required_raw),
    ) {
        (Some(cur), Some(req)) => cur >= req,
        _ => true,
    }
}

/// 校验插件 ID 合法性，防止路径穿越和非法文件名字符
pub fn validate_plugin_id(id: &str) -> anyhow::Result<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        anyhow::bail!("插件 ID 长度必须在 1 到 64 个字符之间");
    }
    if trimmed != id {
        anyhow::bail!("插件 ID 首尾不能包含空白字符");
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        anyhow::bail!("插件 ID 包含非法路径片段");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        anyhow::bail!("插件 ID 仅允许字母、数字、下划线和连字符");
    }
    Ok(())
}

/// 格式化字节数为人类可读文本
pub fn format_size_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "未知大小".to_string();
    }
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// 将权限标识格式化为面向用户的中文说明
pub fn format_permission_label(perm: &str) -> String {
    let trimmed = perm.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "network:fetch" || lower == "network" {
        return "网络请求".to_string();
    }
    if let Some(host) = lower.strip_prefix("network:") {
        if !host.is_empty() {
            return format!("网络访问: {host}");
        }
    }
    match lower.as_str() {
        "storage" => "本地存储".to_string(),
        "desktop:open_url" => "打开外部网页 (http/https)".to_string(),
        "desktop:clipboard_write" => "写入系统剪贴板".to_string(),
        "desktop:notify" => "发送系统桌面通知".to_string(),
        "system:stats" => "只读系统状态 (CPU/内存/运行时长)".to_string(),
        _ => trimmed.to_string(),
    }
}

/// 判断某权限是否属于需要用户重点知情确认的敏感能力
pub fn is_sensitive_permission(perm: &str) -> bool {
    let lower = perm.trim().to_ascii_lowercase();
    lower.starts_with("network:")
        || matches!(
            lower.as_str(),
            "desktop:open_url" | "desktop:clipboard_write" | "desktop:notify" | "system:stats"
        )
}

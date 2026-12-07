use crate::marketplace::schema::{parse_marketplace_json, MarketplaceCache, MarketplacePlugin};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 官方插件市场索引候选源（GitHub Raw 主源 + jsDelivr 国内加速镜像）
pub const DEFAULT_MARKETPLACE_URLS: &[&str] = &[
    "https://raw.githubusercontent.com/tierlabx/widget-rs/main/marketplace/marketplace.json",
    "https://cdn.jsdelivr.net/gh/tierlabx/widget-rs@main/marketplace/marketplace.json",
];

/// 本地市场索引缓存有效期（12 小时）
pub const DEFAULT_CACHE_TTL_SECS: u64 = 12 * 3600;

/// 索引拉取结果
#[derive(Debug, Clone)]
pub struct MarketplaceFetchResult {
    pub plugins: Vec<MarketplacePlugin>,
    pub from_cache: bool,
    pub stale_fallback: bool,
    pub source_url: String,
    pub warning: Option<String>,
}

/// 清除本地插件市场缓存文件
pub fn clear_marketplace_cache() -> anyhow::Result<()> {
    let cache_path = crate::get_marketplace_cache_path();
    if cache_path.exists() {
        std::fs::remove_file(cache_path)?;
    }
    Ok(())
}

/// 使用全局默认缓存路径拉取插件市场索引
pub fn fetch_index(
    custom_url: Option<&str>,
    force_refresh: bool,
) -> anyhow::Result<MarketplaceFetchResult> {
    let cache_path = crate::get_marketplace_cache_path();
    fetch_index_with_cache(
        custom_url,
        force_refresh,
        &cache_path,
        DEFAULT_CACHE_TTL_SECS,
    )
}

/// 拉取插件市场索引（支持自定义缓存路径与 TTL，便于测试与离线回退）
pub fn fetch_index_with_cache(
    custom_url: Option<&str>,
    force_refresh: bool,
    cache_path: &Path,
    ttl_secs: u64,
) -> anyhow::Result<MarketplaceFetchResult> {
    let custom_trimmed = custom_url.map(str::trim).filter(|s| !s.is_empty());
    let expected_source_key = custom_trimmed.unwrap_or("default");
    let now_unix = current_unix_secs();

    // 1. 非强制刷新时，优先尝试读取未过期的本地缓存
    let existing_cache = read_cache_file(cache_path);
    if !force_refresh {
        if let Some(cache) = existing_cache.as_ref() {
            if cache.source_url == expected_source_key
                && now_unix.saturating_sub(cache.fetched_at_unix) < ttl_secs
            {
                return Ok(MarketplaceFetchResult {
                    plugins: cache.plugins.clone(),
                    from_cache: true,
                    stale_fallback: false,
                    source_url: cache.source_url.clone(),
                    warning: None,
                });
            }
        }
    }

    // 2. 构造候选请求源列表
    let candidates: Vec<String> = if let Some(url) = custom_trimmed {
        vec![url.to_string()]
    } else {
        DEFAULT_MARKETPLACE_URLS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    };

    // 3. 依次尝试从候选源拉取并解析索引
    let mut errors = Vec::new();
    for url in &candidates {
        match fetch_raw_index(url).and_then(|raw| parse_marketplace_json(&raw)) {
            Ok(plugins) => {
                let cache = MarketplaceCache {
                    fetched_at_unix: now_unix,
                    source_url: expected_source_key.to_string(),
                    plugins: plugins.clone(),
                };
                let _ = write_cache_file(cache_path, &cache);
                return Ok(MarketplaceFetchResult {
                    plugins,
                    from_cache: false,
                    stale_fallback: false,
                    source_url: url.clone(),
                    warning: None,
                });
            }
            Err(err) => {
                errors.push(format!("{url}: {err}"));
            }
        }
    }

    // 4. 所有网络源均失败时，若存在同源历史缓存，优雅降级返回缓存内容并附带离线提示
    if let Some(stale) = existing_cache {
        if stale.source_url == expected_source_key && !stale.plugins.is_empty() {
            return Ok(MarketplaceFetchResult {
                plugins: stale.plugins,
                from_cache: true,
                stale_fallback: true,
                source_url: stale.source_url,
                warning: Some("网络连接失败，已展示本地缓存的插件列表".to_string()),
            });
        }
    }

    anyhow::bail!("无法获取插件市场索引: {}", errors.join(" | "))
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_cache_file(path: &Path) -> Option<MarketplaceCache> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_cache_file(path: &Path, cache: &MarketplaceCache) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cache)?;
    std::fs::write(path, json)?;
    Ok(())
}

/// 从远端 URL 或本地文件路径读取索引原文
pub fn fetch_raw_index(url: &str) -> anyhow::Result<String> {
    if let Some(local_path) = parse_local_file_url(url) {
        return Ok(std::fs::read_to_string(local_path)?);
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into();

    let user_agent = format!("widget-rs-marketplace/{}", env!("CARGO_PKG_VERSION"));
    let mut resp = agent
        .get(url)
        .header("User-Agent", &user_agent)
        .header("Accept", "application/json")
        .call()?;

    let body = resp.body_mut().read_to_string()?;
    Ok(body)
}

/// 解析 `file://` URL 或直接存在的本地文件路径，方便开发测试
pub(crate) fn parse_local_file_url(url: &str) -> Option<std::path::PathBuf> {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("file:///") {
        // Windows 下 file:///C:/path 保留盘符；Unix 下补回前导 '/'
        #[cfg(windows)]
        {
            return Some(std::path::PathBuf::from(rest.replace('/', "\\")));
        }
        #[cfg(not(windows))]
        {
            return Some(std::path::PathBuf::from(format!("/{rest}")));
        }
    }
    if let Some(rest) = trimmed.strip_prefix("file://") {
        return Some(std::path::PathBuf::from(rest));
    }
    let path = Path::new(trimmed);
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") && path.exists() {
        return Some(path.to_path_buf());
    }
    None
}

pub mod client;
pub mod installer;
pub mod schema;

#[cfg(test)]
mod tests;

pub use client::{
    clear_marketplace_cache, fetch_index, fetch_index_with_cache, MarketplaceFetchResult,
    DEFAULT_CACHE_TTL_SECS, DEFAULT_MARKETPLACE_URLS,
};
pub use installer::{
    compute_file_sha256, download_and_install_plugin, extract_zip_safely, uninstall_extension_dir,
    DownloadProgress,
};
pub use schema::{
    format_permission_label, format_size_bytes, is_app_version_compatible, is_newer_version,
    is_sensitive_permission, parse_icon_name, parse_marketplace_json, parse_semver_lenient,
    validate_plugin_id, MarketplaceCache, MarketplacePlugin,
};

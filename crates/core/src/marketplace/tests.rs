use super::*;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_test_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("widget_rs_mkt_{prefix}_{nanos}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn to_file_url(path: &std::path::Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn create_zip_from_entries(zip_path: &std::path::Path, entries: &[(&str, &str)]) {
    let file = std::fs::File::create(zip_path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, content) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn test_parse_marketplace_json_variants_and_filters_invalid_ids() {
    let array_json = r#"[
        {
            "id": "clock",
            "name": "极简时钟",
            "version": "1.2.0",
            "download_url": "https://example.com/clock.zip",
            "tags": ["时钟", "天气"],
            "permissions": ["network:fetch"]
        },
        {
            "id": "../bad_plugin",
            "name": "恶意插件",
            "version": "1.0.0",
            "download_url": "https://example.com/bad.zip"
        }
    ]"#;
    let parsed = parse_marketplace_json(array_json).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "clock");
    assert_eq!(parsed[0].tags, vec!["时钟", "天气"]);

    let wrapped_json = r#"{
        "plugins": [
            {
                "id": "pomodoro",
                "name": "番茄钟",
                "version": "v0.2.0",
                "download_url": "https://example.com/pomo.zip",
                "mirror_urls": ["https://mirror.example.com/pomo.zip", "https://example.com/pomo.zip"]
            }
        ]
    }"#;
    let wrapped = parse_marketplace_json(wrapped_json).unwrap();
    assert_eq!(wrapped.len(), 1);
    assert_eq!(
        wrapped[0].candidate_download_urls(),
        vec![
            "https://example.com/pomo.zip".to_string(),
            "https://mirror.example.com/pomo.zip".to_string(),
        ]
    );
}

#[test]
fn test_version_and_id_validation() {
    assert!(is_newer_version("1.2.0", "1.1.0"));
    assert!(is_newer_version("v1.2.0", "v1.1"));
    assert!(!is_newer_version("1.1.0", "1.1.0"));
    assert!(!is_newer_version("1.0.9", "1.1.0"));

    assert!(is_app_version_compatible(Some("0.10.4"), "0.10.6"));
    assert!(is_app_version_compatible(None, "0.10.6"));
    assert!(!is_app_version_compatible(Some("0.11.0"), "0.10.6"));

    assert!(validate_plugin_id("clock_v2-beta").is_ok());
    assert!(validate_plugin_id("").is_err());
    assert!(validate_plugin_id("../etc").is_err());
    assert!(validate_plugin_id("a/b").is_err());
    assert!(validate_plugin_id("a\\b").is_err());
}

#[test]
fn test_fetch_index_cache_and_ttl() {
    let dir = temp_test_dir("cache");
    let index_path = dir.join("marketplace.json");
    let cache_path = dir.join("cache.json");

    let json_v1 = r#"[{"id":"clock","name":"时钟","version":"1.0.0","download_url":"https://example.com/c.zip"}]"#;
    std::fs::write(&index_path, json_v1).unwrap();

    let url = to_file_url(&index_path);
    let r1 = fetch_index_with_cache(Some(&url), false, &cache_path, 3600).unwrap();
    assert!(!r1.from_cache);
    assert_eq!(r1.plugins[0].version, "1.0.0");

    // 修改源文件但走缓存命中
    let json_v2 = r#"[{"id":"clock","name":"时钟","version":"2.0.0","download_url":"https://example.com/c.zip"}]"#;
    std::fs::write(&index_path, json_v2).unwrap();

    let r2 = fetch_index_with_cache(Some(&url), false, &cache_path, 3600).unwrap();
    assert!(r2.from_cache);
    assert_eq!(r2.plugins[0].version, "1.0.0");

    // 强制刷新获取新版本
    let r3 = fetch_index_with_cache(Some(&url), true, &cache_path, 3600).unwrap();
    assert!(!r3.from_cache);
    assert_eq!(r3.plugins[0].version, "2.0.0");

    // 删除源文件，测试离线缓存优雅降级
    std::fs::remove_file(&index_path).unwrap();
    let r4 = fetch_index_with_cache(Some(&url), true, &cache_path, 3600).unwrap();
    assert!(r4.from_cache);
    assert!(r4.stale_fallback);
    assert!(r4.warning.is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_extract_zip_safely_blocks_zip_slip_and_unwraps_single_dir() {
    let dir = temp_test_dir("zip_slip");
    let evil_zip = dir.join("evil.zip");
    create_zip_from_entries(
        &evil_zip,
        &[
            ("../escape.txt", "oops"),
            ("manifest.json", r#"{"id":"evil","name":"evil"}"#),
        ],
    );
    let out_evil = dir.join("out_evil");
    assert!(extract_zip_safely(&evil_zip, &out_evil).is_err());

    let nested_zip = dir.join("nested.zip");
    create_zip_from_entries(
        &nested_zip,
        &[
            ("demo/manifest.json", r#"{"id":"demo","name":"Demo"}"#),
            ("demo/main.js", "export default class Demo {}"),
        ],
    );
    let out_nested = dir.join("out_nested");
    extract_zip_safely(&nested_zip, &out_nested).unwrap();
    assert!(out_nested.join("manifest.json").is_file());
    assert!(out_nested.join("main.js").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_download_install_update_preserves_config_and_uninstall() {
    let dir = temp_test_dir("install");
    let ext_dir = dir.join("extensions");
    let downloads_dir = dir.join("downloads");
    let zip_v1 = dir.join("demo_v1.zip");
    create_zip_from_entries(
        &zip_v1,
        &[
            (
                "manifest.json",
                r#"{"id":"demo","name":"示例","version":"1.0.0","entry":"main.js"}"#,
            ),
            ("main.js", "export default class Demo {}"),
        ],
    );
    let sha_v1 = compute_file_sha256(&zip_v1).unwrap();

    // 校验 SHA256 失败时阻止安装
    let bad_plugin = MarketplacePlugin {
        id: "demo".to_string(),
        name: "示例".to_string(),
        version: "1.0.0".to_string(),
        author: "tester".to_string(),
        description: String::new(),
        icon: "clock".to_string(),
        tags: vec![],
        min_app_version: None,
        homepage: None,
        download_url: to_file_url(&zip_v1),
        mirror_urls: vec![],
        sha256: Some("00000000000000000000000000000000".to_string()),
        size_bytes: 0,
        permissions: vec![],
    };
    assert!(download_and_install_plugin(&bad_plugin, &ext_dir, &downloads_dir, |_| {}).is_err());
    assert!(!ext_dir.join("demo").exists());

    // 正常安装 v1
    let mut ok_plugin = bad_plugin.clone();
    ok_plugin.sha256 = Some(sha_v1);
    let mut saw_stages = Vec::new();
    let installed_path = download_and_install_plugin(&ok_plugin, &ext_dir, &downloads_dir, |p| {
        saw_stages.push(p);
    })
    .unwrap();
    assert!(installed_path.join("manifest.json").is_file());
    assert!(saw_stages.contains(&DownloadProgress::Verifying));
    assert!(saw_stages.contains(&DownloadProgress::Extracting));

    // 写入用户私有 config.json，然后模拟更新到 v2
    std::fs::write(installed_path.join("config.json"), r#"{"city":"Beijing"}"#).unwrap();
    let zip_v2 = dir.join("demo_v2.zip");
    create_zip_from_entries(
        &zip_v2,
        &[
            (
                "manifest.json",
                r#"{"id":"demo","name":"示例","version":"1.1.0","entry":"main.js"}"#,
            ),
            ("main.js", "export default class Demo { /* v2 */ }"),
        ],
    );
    ok_plugin.version = "1.1.0".to_string();
    ok_plugin.download_url = to_file_url(&zip_v2);
    ok_plugin.sha256 = Some(compute_file_sha256(&zip_v2).unwrap());

    download_and_install_plugin(&ok_plugin, &ext_dir, &downloads_dir, |_| {}).unwrap();
    let preserved_cfg = std::fs::read_to_string(installed_path.join("config.json")).unwrap();
    assert_eq!(preserved_cfg, r#"{"city":"Beijing"}"#);

    // 卸载删除扩展目录
    assert!(uninstall_extension_dir("demo", &ext_dir).unwrap());
    assert!(!installed_path.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

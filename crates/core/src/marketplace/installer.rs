use crate::js_plugin::JsWidgetManifest;
use crate::marketplace::client::parse_local_file_url;
use crate::marketplace::schema::{validate_plugin_id, MarketplacePlugin};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_EXTRACTED_FILES: usize = 1000;
const MAX_EXTRACTED_TOTAL_BYTES: u64 = 50 * 1024 * 1024;

/// 安装过程实时进度状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadProgress {
    Downloading {
        percent: u8,
        downloaded: u64,
        total: Option<u64>,
        source_index: usize,
        source_count: usize,
    },
    Verifying,
    Extracting,
}

/// 计算文件的 SHA-256 十六进制摘要（小写）
pub fn compute_file_sha256(path: &Path) -> anyhow::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// 从市场条目下载扩展包、校验 SHA-256、安全解压并原子安装到扩展目录
pub fn download_and_install_plugin<F>(
    plugin: &MarketplacePlugin,
    extensions_dir: &Path,
    downloads_dir: &Path,
    mut on_progress: F,
) -> anyhow::Result<PathBuf>
where
    F: FnMut(DownloadProgress),
{
    validate_plugin_id(&plugin.id)?;
    std::fs::create_dir_all(extensions_dir)?;
    std::fs::create_dir_all(downloads_dir)?;

    let urls = plugin.candidate_download_urls();
    if urls.is_empty() {
        anyhow::bail!("插件 {} 未提供有效的下载地址", plugin.id);
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let temp_zip = downloads_dir.join(format!("{}_{}.zip.part", plugin.id, stamp));

    // 1. 多源容灾流式下载
    let mut download_errors = Vec::new();
    let mut actual_sha256 = None;
    let source_count = urls.len();
    for (idx, url) in urls.iter().enumerate() {
        let _ = std::fs::remove_file(&temp_zip);
        match download_to_file(url, &temp_zip, idx, source_count, &mut on_progress) {
            Ok(digest) => {
                actual_sha256 = Some(digest);
                break;
            }
            Err(err) => {
                download_errors.push(format!("源 {}: {err}", idx + 1));
                let _ = std::fs::remove_file(&temp_zip);
            }
        }
    }

    let actual_sha256 = match actual_sha256 {
        Some(hash) => hash,
        None => {
            anyhow::bail!(
                "下载插件包失败（已尝试 {} 个源）: {}",
                source_count,
                download_errors.join("；")
            );
        }
    };

    // 2. SHA-256 完整性校验
    on_progress(DownloadProgress::Verifying);
    if let Some(expected_raw) = plugin.sha256.as_deref() {
        let expected = expected_raw.trim().to_ascii_lowercase();
        if !expected.is_empty() && expected != actual_sha256 {
            let _ = std::fs::remove_file(&temp_zip);
            anyhow::bail!(
                "SHA-256 校验失败：期望 {}，实际 {}",
                expected,
                actual_sha256
            );
        }
    }

    // 3. 安全解压到暂存目录
    on_progress(DownloadProgress::Extracting);
    let staging_dir = extensions_dir.join(format!(".staging_{}_{}", plugin.id, stamp));
    if staging_dir.exists() {
        let _ = std::fs::remove_dir_all(&staging_dir);
    }

    if let Err(err) = extract_zip_safely(&temp_zip, &staging_dir) {
        let _ = std::fs::remove_file(&temp_zip);
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(err);
    }
    let _ = std::fs::remove_file(&temp_zip);

    // 4. 校验解压后清单与入口文件完整性
    let manifest = match JsWidgetManifest::load_from_dir(&staging_dir) {
        Ok(m) => m,
        Err(err) => {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };
    if manifest.id != plugin.id {
        let _ = std::fs::remove_dir_all(&staging_dir);
        anyhow::bail!(
            "扩展包清单 ID 不匹配：期望 {}，实际 {}",
            plugin.id,
            manifest.id
        );
    }
    if !manifest.entry_path().is_file() {
        let _ = std::fs::remove_dir_all(&staging_dir);
        anyhow::bail!("扩展包缺少脚本入口文件: {}", manifest.entry);
    }

    // 5. 保留用户私有 config.json 并原子替换目标目录
    let target_dir = extensions_dir.join(&plugin.id);
    let existing_cfg = target_dir.join("config.json");
    let staging_cfg = staging_dir.join("config.json");
    if existing_cfg.is_file() && !staging_cfg.exists() {
        let _ = std::fs::copy(&existing_cfg, &staging_cfg);
    }

    let backup_dir = extensions_dir.join(format!(".backup_{}_{}", plugin.id, stamp));
    let mut moved_old = false;
    if target_dir.exists() {
        if let Err(err) = std::fs::rename(&target_dir, &backup_dir) {
            let _ = std::fs::remove_dir_all(&staging_dir);
            anyhow::bail!("备份旧版本目录失败: {err}");
        }
        moved_old = true;
    }

    if let Err(err) = std::fs::rename(&staging_dir, &target_dir) {
        if moved_old && backup_dir.exists() {
            let _ = std::fs::rename(&backup_dir, &target_dir);
        }
        let _ = std::fs::remove_dir_all(&staging_dir);
        anyhow::bail!("写入扩展目录失败: {err}");
    }

    if moved_old && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    Ok(target_dir)
}

/// 安全卸载外部扩展目录（仅删除 extensions_dir 内部对应插件目录）
pub fn uninstall_extension_dir(plugin_id: &str, extensions_dir: &Path) -> anyhow::Result<bool> {
    validate_plugin_id(plugin_id)?;
    let target_dir = extensions_dir.join(plugin_id);
    if !target_dir.exists() {
        return Ok(false);
    }

    let root_canon = extensions_dir.canonicalize()?;
    let target_canon = target_dir.canonicalize()?;
    if !target_canon.starts_with(&root_canon) || target_canon == root_canon {
        anyhow::bail!("拒绝删除扩展根目录之外的路径");
    }

    std::fs::remove_dir_all(&target_canon)?;
    Ok(true)
}

/// 带 Zip-Slip 防御与单层顶目录自动铺平的安全解压器
pub fn extract_zip_safely(zip_path: &Path, dest_dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dest_dir)?;
    let dest_canon = dest_dir.canonicalize()?;

    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_EXTRACTED_FILES {
        anyhow::bail!("压缩包条目数量超过安全限制 ({MAX_EXTRACTED_FILES})");
    }

    // 检查是否所有条目都包在同一个单层子目录中（如 clock/manifest.json），若是则自动剥离前缀
    let strip_prefix = detect_single_wrapper_prefix(&mut archive)?;

    let mut total_written: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_symlink() {
            anyhow::bail!("压缩包包含不受支持的符号链接条目");
        }

        let Some(enclosed) = entry.enclosed_name() else {
            let raw_name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            anyhow::bail!("压缩包包含非法越界路径: {raw_name}");
        };

        let rel_path = if let Some(prefix) = strip_prefix.as_deref() {
            match enclosed.strip_prefix(prefix) {
                Ok(stripped) => stripped.to_path_buf(),
                Err(_) => enclosed,
            }
        } else {
            enclosed
        };

        if rel_path.as_os_str().is_empty() {
            continue;
        }

        let out_path = dest_canon.join(&rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            let out_canon = out_path.canonicalize()?;
            if !out_canon.starts_with(&dest_canon) {
                anyhow::bail!("解压目录越界: {:?}", out_path);
            }
            continue;
        }

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
            let parent_canon = parent.canonicalize()?;
            if !parent_canon.starts_with(&dest_canon) {
                anyhow::bail!("解压父目录越界: {:?}", parent);
            }
        }

        let mut out_file = std::fs::File::create(&out_path)?;
        let mut buf = [0u8; 32 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total_written = total_written.saturating_add(n as u64);
            if total_written > MAX_EXTRACTED_TOTAL_BYTES {
                anyhow::bail!("解压后体积超过 50 MB 安全限制");
            }
            out_file.write_all(&buf[..n])?;
        }
    }

    Ok(())
}

fn detect_single_wrapper_prefix(
    archive: &mut zip::ZipArchive<std::fs::File>,
) -> anyhow::Result<Option<String>> {
    let mut first_root: Option<String> = None;
    let mut has_nested_manifest = false;

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let Some(enclosed) = entry.enclosed_name() else {
            let raw_name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            anyhow::bail!("压缩包包含非法越界路径: {raw_name}");
        };

        let mut comps = enclosed.components();
        let Some(Component::Normal(first)) = comps.next() else {
            continue;
        };
        let first_str = first.to_string_lossy().to_string();
        if let Some(existing) = &first_root {
            if existing != &first_str {
                return Ok(None);
            }
        } else {
            first_root = Some(first_str);
        }

        if let Some(Component::Normal(second)) = comps.next() {
            if comps.next().is_none()
                && matches!(
                    second.to_string_lossy().as_ref(),
                    "manifest.json" | "widget.json" | "gpui-shell.json"
                )
            {
                has_nested_manifest = true;
            }
        }
    }

    if has_nested_manifest {
        Ok(first_root)
    } else {
        Ok(None)
    }
}

fn download_to_file<F>(
    url: &str,
    dest: &Path,
    source_index: usize,
    source_count: usize,
    on_progress: &mut F,
) -> anyhow::Result<String>
where
    F: FnMut(DownloadProgress),
{
    if let Some(local_path) = parse_local_file_url(url) {
        let total = std::fs::metadata(&local_path).ok().map(|m| m.len());
        let mut src = std::fs::File::open(&local_path)?;
        let mut dst = std::fs::File::create(dest)?;
        let digest = copy_with_hash_and_progress(
            &mut src,
            &mut dst,
            total,
            source_index,
            source_count,
            on_progress,
        )?;
        return Ok(digest);
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();

    let user_agent = format!("widget-rs-marketplace/{}", env!("CARGO_PKG_VERSION"));
    let resp = agent.get(url).header("User-Agent", &user_agent).call()?;

    let total: Option<u64> = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let mut reader = resp.into_body().into_reader();
    let mut dst = std::fs::File::create(dest)?;
    copy_with_hash_and_progress(
        &mut reader,
        &mut dst,
        total,
        source_index,
        source_count,
        on_progress,
    )
}

fn copy_with_hash_and_progress<R: Read, W: Write, F: FnMut(DownloadProgress)>(
    reader: &mut R,
    writer: &mut W,
    total: Option<u64>,
    source_index: usize,
    source_count: usize,
    on_progress: &mut F,
) -> anyhow::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_percent: u8 = 0;

    on_progress(DownloadProgress::Downloading {
        percent: 0,
        downloaded: 0,
        total,
        source_index,
        source_count,
    });

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        downloaded = downloaded.saturating_add(n as u64);

        let percent = match total {
            Some(t) if t > 0 => ((downloaded as f64 / t as f64) * 100.0).min(100.0) as u8,
            _ => 0,
        };
        if percent > last_percent || total.is_none() {
            last_percent = percent;
            on_progress(DownloadProgress::Downloading {
                percent,
                downloaded,
                total,
                source_index,
                source_count,
            });
        }
    }

    writer.flush()?;
    Ok(hex::encode(hasher.finalize()))
}

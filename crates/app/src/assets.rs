use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

const MAX_EXT_ASSET_CACHE_ENTRIES: usize = 256;

struct ExtAssetPathCache {
    generation: u64,
    entries: HashMap<String, Option<PathBuf>>,
}

static EXT_ASSET_PATH_CACHE: LazyLock<Mutex<ExtAssetPathCache>> = LazyLock::new(|| {
    Mutex::new(ExtAssetPathCache {
        generation: 0,
        entries: HashMap::new(),
    })
});

#[derive(rust_embed::RustEmbed)]
#[folder = "../../assets"]
#[include = "logos/*"]
pub struct LocalAssets;

pub struct AppAssets;

fn resolve_extension_asset_path(path: &str) -> Option<PathBuf> {
    let gen = widget_core::extension_dirs_generation();
    if let Ok(mut cache) = EXT_ASSET_PATH_CACHE.lock() {
        if cache.generation != gen {
            cache.entries.clear();
            cache.generation = gen;
        } else if let Some(cached) = cache.entries.get(path) {
            return cached.clone();
        }
    }

    let mut found: Option<PathBuf> = None;
    'outer: for base_dir in widget_core::get_all_extension_dirs() {
        // 1. 尝试直接相对扩展根目录查找（例如 extensions/icons/xxx.png）
        let direct_ext = base_dir.join(path);
        if direct_ext.is_file() {
            found = Some(direct_ext);
            break;
        }

        // 2. 尝试在各个插件子目录中匹配（例如 extensions/clock/icons/sunny.png）
        if let Ok(entries) = std::fs::read_dir(&base_dir) {
            for entry in entries.flatten() {
                let sub_path = entry.path().join(path);
                if sub_path.is_file() {
                    found = Some(sub_path);
                    break 'outer;
                }
            }
        }
    }

    if let Ok(mut cache) = EXT_ASSET_PATH_CACHE.lock() {
        if cache.generation == gen {
            if cache.entries.len() >= MAX_EXT_ASSET_CACHE_ENTRIES {
                cache.entries.clear();
            }
            cache.entries.insert(path.to_string(), found.clone());
        }
    }

    found
}

impl gpui::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(file) = LocalAssets::get(path) {
            return Ok(Some(file.data));
        }

        // 优先查询框架内置图标资源，命中后直接返回，避免每次渲染内置图标触发磁盘扫描
        if let Ok(Some(builtin)) = gpui_kit_assets::Assets.load(path) {
            return Ok(Some(builtin));
        }

        // 尝试作为本地磁盘文件读取
        let direct_path = std::path::Path::new(path);
        if direct_path.is_file() {
            if let Ok(bytes) = std::fs::read(direct_path) {
                return Ok(Some(std::borrow::Cow::Owned(bytes)));
            }
        }

        // 命中代次缓存的扩展目录资源路径，避免每次渲染重复扫盘
        if let Some(ext_file) = resolve_extension_asset_path(path) {
            if let Ok(bytes) = std::fs::read(&ext_file) {
                return Ok(Some(std::borrow::Cow::Owned(bytes)));
            }
        }

        Ok(None)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        let mut list = gpui_kit_assets::Assets.list(path).unwrap_or_default();
        for file in LocalAssets::iter() {
            if file.starts_with(path) {
                list.push(file.to_string().into());
            }
        }
        Ok(list)
    }
}

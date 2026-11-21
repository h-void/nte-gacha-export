use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use reqwest::Client;
use tokio::sync::Semaphore;

const OFFICIAL_ASSETS_BASE: &str = "https://raw.githubusercontent.com/Waifus-Grace/NTE_Assets/main";
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
const MAX_ICON_BYTES: usize = 4 * 1024 * 1024;
const CACHED_EXTENSIONS: [&str; 4] = ["png", "webp", "jpg", "gif"];

/// Validates that an icon asset relative path is strictly under `UI_Icon/` or `UI/`
/// with no traversal segments.
pub fn is_safe_icon_rel_path(rel: &str) -> bool {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.contains("..") || trimmed.contains('\\') {
        return false;
    }
    (trimmed.starts_with("UI_Icon/") || trimmed.starts_with("UI/")) && trimmed.ends_with(".png")
}

/// Validates image magic bytes so HTML 404 or error responses are never cached on disk.
pub fn detect_image_format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(("image/png", "png"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("image/webp", "webp"));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(("image/jpeg", "jpg"));
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Some(("image/gif", "gif"));
    }
    None
}

pub fn bytes_to_data_uri(bytes: &[u8]) -> Option<String> {
    let (mime, _) = detect_image_format(bytes)?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn sanitize_cache_stem(item_id: &str) -> Option<String> {
    let safe: String = item_id
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if safe.is_empty() { None } else { Some(safe) }
}

/// Disk-backed runtime cache for official NTE character avatars & Arc icons.
/// Fetches on-demand from `Waifus-Grace/NTE_Assets` using paths recorded in `dict-pack/core.json`.
#[derive(Debug, Clone)]
pub struct NteIconCache {
    cache_dir: PathBuf,
}

impl NteIconCache {
    pub fn new(base_data_dir: impl AsRef<Path>) -> Self {
        Self {
            cache_dir: base_data_dir.as_ref().join("icon-cache"),
        }
    }

    fn ensure_dir(&self) -> Result<(), String> {
        fs::create_dir_all(&self.cache_dir).map_err(|e| e.to_string())
    }

    pub fn read_cached_icon(&self, item_id: &str) -> Option<String> {
        let stem = sanitize_cache_stem(item_id)?;
        for ext in CACHED_EXTENSIONS {
            let path = self.cache_dir.join(format!("{stem}.{ext}"));
            if let Ok(bytes) = fs::read(&path) {
                if let Some(uri) = bytes_to_data_uri(&bytes) {
                    return Some(uri);
                }
                let _ = fs::remove_file(&path);
            }
        }
        None
    }

    pub fn write_cached_icon(&self, item_id: &str, bytes: &[u8]) -> Option<String> {
        let stem = sanitize_cache_stem(item_id)?;
        let (mime, ext) = detect_image_format(bytes)?;
        let _ = self.ensure_dir();
        let path = self.cache_dir.join(format!("{stem}.{ext}"));
        let _ = fs::write(path, bytes);
        Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
    }

    /// Resolves `item_id -> data:image/...;base64,...` from local disk cache or on-demand download.
    pub async fn get_icons(&self, items: Vec<(String, String)>) -> BTreeMap<String, String> {
        if items.is_empty() {
            return BTreeMap::new();
        }

        let mut resolved = BTreeMap::new();
        let mut missing = Vec::new();

        for (item_id, rel_path) in items {
            if let Some(uri) = self.read_cached_icon(&item_id) {
                resolved.insert(item_id, uri);
            } else if is_safe_icon_rel_path(&rel_path) {
                missing.push((item_id, rel_path));
            }
        }

        if missing.is_empty() {
            return resolved;
        }

        let Ok(client) = Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent(format!("nte-gacha-export/{}", env!("CARGO_PKG_VERSION")))
            .build()
        else {
            return resolved;
        };

        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS));
        let mut handles = Vec::new();

        for (item_id, rel_path) in missing {
            let client_clone = client.clone();
            let cache_clone = self.clone();
            let sem_clone = Arc::clone(&semaphore);

            handles.push(tokio::spawn(async move {
                let Ok(_permit) = sem_clone.acquire_owned().await else {
                    return None;
                };
                let url = format!("{OFFICIAL_ASSETS_BASE}/{rel_path}");
                let resp = client_clone.get(&url).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let bytes = resp.bytes().await.ok()?;
                let uri = cache_clone.write_cached_icon(&item_id, &bytes)?;
                Some((item_id, uri))
            }));
        }

        for handle in handles {
            if let Ok(Some((id, uri))) = handle.await {
                resolved.insert(id, uri);
            }
        }

        resolved
    }
}

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use nte_core::{ItemCategory, PoolGroup, Rarity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Official non-redundant NTE game locales from `Waifus-Grace/NTE_Assets`.
pub const SUPPORTED_LOCALES: &[&str] = &[
    "de", "en", "es", "fr", "ja", "ko", "ru", "zh-Hans", "zh-Hant",
];

const BUNDLED_MANIFEST: &str = include_str!("../../../dict-pack/manifest.json");
const BUNDLED_CORE: &str = include_str!("../../../dict-pack/core.json");
const BUNDLED_OCCURRENCES: &str = include_str!("../../../dict-pack/banner-occurrences.json");

const BUNDLED_LOCALES: &[(&str, &str)] = &[
    ("de", include_str!("../../../dict-pack/locales/de.json")),
    ("en", include_str!("../../../dict-pack/locales/en.json")),
    ("es", include_str!("../../../dict-pack/locales/es.json")),
    ("fr", include_str!("../../../dict-pack/locales/fr.json")),
    ("ja", include_str!("../../../dict-pack/locales/ja.json")),
    ("ko", include_str!("../../../dict-pack/locales/ko.json")),
    ("ru", include_str!("../../../dict-pack/locales/ru.json")),
    (
        "zh-Hans",
        include_str!("../../../dict-pack/locales/zh-Hans.json"),
    ),
    (
        "zh-Hant",
        include_str!("../../../dict-pack/locales/zh-Hant.json"),
    ),
];

/// Normalizes BCP-47 / platform locale aliases (e.g. `zh-CN`, `zh-TW`, `en-US`)
/// to one of the 9 official NTE dictionary locale codes.
pub fn normalize_locale_code(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase().replace('_', "-");
    if lower == "zh-hant"
        || lower.starts_with("zh-tw")
        || lower.starts_with("zh-hk")
        || lower.starts_with("zh-mo")
    {
        return "zh-Hant".to_string();
    }
    if lower == "zh-hans" || lower == "zh-cn" || lower.starts_with("zh-sg") || lower == "zh" {
        return "zh-Hans".to_string();
    }
    let primary = lower.split('-').next().unwrap_or(&lower);
    match primary {
        "de" => "de".to_string(),
        "en" => "en".to_string(),
        "es" => "es".to_string(),
        "fr" => "fr".to_string(),
        "ja" => "ja".to_string(),
        "ko" => "ko".to_string(),
        "ru" => "ru".to_string(),
        _ => trimmed.to_string(),
    }
}

#[derive(Debug, Error)]
pub enum DictError {
    #[error("failed to parse dictionary JSON ({0}): {1}")]
    Parse(&'static str, #[source] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported locale: {0}")]
    UnsupportedLocale(String),
    #[error("checksum mismatch for {file}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        file: String,
        expected: String,
        actual: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictManifest {
    pub schema: String,
    pub schema_version: u32,
    pub pack_version: String,
    pub generated_at: String,
    pub game_version: String,
    pub source: String,
    pub locales: Vec<String>,
    pub item_count: usize,
    pub checksums_sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreItemMeta {
    pub category: ItemCategory,
    pub rarity: Rarity,
    pub pool_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolMeta {
    pub pool_group: PoolGroup,
    pub rule_id: String,
    #[serde(default)]
    pub pickup_item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreDocument {
    pub schema: String,
    pub schema_version: u32,
    pub pools: BTreeMap<String, PoolMeta>,
    pub items: BTreeMap<String, CoreItemMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BannerOccurrence {
    pub occurrence_id: String,
    pub source_id: String,
    pub pool_group: PoolGroup,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BannerOccurrencesDocument {
    pub schema: String,
    pub schema_version: u32,
    pub occurrences: Vec<BannerOccurrence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalizedItemName {
    pub name: String,
    pub prefixed_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocaleDocument {
    pub schema: String,
    pub schema_version: u32,
    pub locale: String,
    pub labels: BTreeMap<String, String>,
    pub banners: BTreeMap<String, String>,
    pub items: BTreeMap<String, LocalizedItemName>,
}

#[derive(Debug, Clone)]
pub struct DictPack {
    pub manifest: DictManifest,
    pub core: CoreDocument,
    pub occurrences: BannerOccurrencesDocument,
    pub locales: BTreeMap<String, LocaleDocument>,
    item_id_index: HashMap<String, String>,
}

impl DictPack {
    fn build(
        manifest: DictManifest,
        core: CoreDocument,
        occurrences: BannerOccurrencesDocument,
        locales: BTreeMap<String, LocaleDocument>,
    ) -> Self {
        let item_id_index = core
            .items
            .keys()
            .map(|id| (id.to_ascii_lowercase(), id.clone()))
            .collect();
        Self {
            manifest,
            core,
            occurrences,
            locales,
            item_id_index,
        }
    }

    /// Loads the embedded baseline 9-locale dictionary pack compiled into the binary.
    pub fn load_bundled() -> Result<Self, DictError> {
        let manifest: DictManifest =
            serde_json::from_str(BUNDLED_MANIFEST).map_err(|e| DictError::Parse("manifest", e))?;
        let core: CoreDocument =
            serde_json::from_str(BUNDLED_CORE).map_err(|e| DictError::Parse("core", e))?;
        let occurrences: BannerOccurrencesDocument = serde_json::from_str(BUNDLED_OCCURRENCES)
            .map_err(|e| DictError::Parse("occurrences", e))?;

        let mut locales = BTreeMap::new();
        for &(code, raw) in BUNDLED_LOCALES {
            let doc: LocaleDocument =
                serde_json::from_str(raw).map_err(|e| DictError::Parse("locale", e))?;
            locales.insert(code.to_string(), doc);
        }

        Ok(Self::build(manifest, core, occurrences, locales))
    }

    /// Loads a hot-updated dictionary pack from disk and verifies every SHA-256 checksum.
    pub fn load_from_dir(dir: &Path) -> Result<Self, DictError> {
        let manifest_bytes = fs::read(dir.join("manifest.json"))?;
        let manifest: DictManifest =
            serde_json::from_slice(&manifest_bytes).map_err(|e| DictError::Parse("manifest", e))?;

        for (rel, expected) in &manifest.checksums_sha256 {
            let bytes = fs::read(dir.join(rel))?;
            let actual = hex::encode(Sha256::digest(&bytes));
            if &actual != expected {
                return Err(DictError::ChecksumMismatch {
                    file: rel.clone(),
                    expected: expected.clone(),
                    actual,
                });
            }
        }

        let core: CoreDocument = serde_json::from_slice(&fs::read(dir.join("core.json"))?)
            .map_err(|e| DictError::Parse("core", e))?;
        let occurrences: BannerOccurrencesDocument =
            serde_json::from_slice(&fs::read(dir.join("banner-occurrences.json"))?)
                .map_err(|e| DictError::Parse("occurrences", e))?;

        let mut locales = BTreeMap::new();
        for code in &manifest.locales {
            let raw = fs::read(dir.join(format!("locales/{code}.json")))?;
            let doc: LocaleDocument =
                serde_json::from_slice(&raw).map_err(|e| DictError::Parse("locale", e))?;
            locales.insert(code.clone(), doc);
        }

        Ok(Self::build(manifest, core, occurrences, locales))
    }

    pub fn locale(&self, locale: &str) -> Result<&LocaleDocument, DictError> {
        let normalized = normalize_locale_code(locale);
        self.locales
            .get(&normalized)
            .ok_or_else(|| DictError::UnsupportedLocale(locale.to_string()))
    }

    /// Case-insensitive lookup for an item ID decoded from network packets or community JSON.
    ///
    /// Returns the canonical ID casing from `core.json` along with its metadata.
    pub fn lookup_item_ci(&self, raw_id: &str) -> Option<(&str, &CoreItemMeta)> {
        if let Some((k, v)) = self.core.items.get_key_value(raw_id) {
            return Some((k.as_str(), v));
        }
        let canonical = self.item_id_index.get(&raw_id.to_ascii_lowercase())?;
        self.core
            .items
            .get_key_value(canonical)
            .map(|(k, v)| (k.as_str(), v))
    }

    /// Collects all known featured UP Arc item IDs across `ForkLottery_*` pools.
    pub fn featured_arc_ids(&self) -> HashSet<String> {
        self.core
            .pools
            .values()
            .filter(|p| p.pool_group == PoolGroup::ArcResearch)
            .flat_map(|p| p.pickup_item_ids.iter().cloned())
            .collect()
    }

    /// Resolves canonical display name for `item_id` in `locale`, falling back to English or raw ID.
    pub fn display_name(&self, locale: &str, item_id: &str) -> String {
        let canonical_id = self
            .lookup_item_ci(item_id)
            .map(|(k, _)| k)
            .unwrap_or(item_id);
        let normalized = normalize_locale_code(locale);
        if let Some(doc) = self.locales.get(&normalized)
            && let Some(item) = doc.items.get(canonical_id)
        {
            return item.name.clone();
        }
        if let Some(en) = self.locales.get("en")
            && let Some(item) = en.items.get(canonical_id)
        {
            return item.name.clone();
        }
        canonical_id.to_string()
    }

    /// Returns a full `item_id -> localized display name` map for UI rendering in any official locale.
    pub fn localized_items_map(&self, locale: &str) -> BTreeMap<String, String> {
        let normalized = normalize_locale_code(locale);
        let doc = self
            .locales
            .get(&normalized)
            .or_else(|| self.locales.get("en"));
        let mut out = BTreeMap::new();
        for item_id in self.core.items.keys() {
            let name = doc
                .and_then(|d| d.items.get(item_id))
                .map(|i| i.name.clone())
                .unwrap_or_else(|| self.display_name("en", item_id));
            out.insert(item_id.clone(), name);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pack_loads_all_nine_official_locales_and_normalizes_aliases() {
        let pack = DictPack::load_bundled().expect("bundled pack should load");
        assert!(pack.manifest.item_count >= 100);
        assert_eq!(pack.locales.len(), 9);
        for &loc in SUPPORTED_LOCALES {
            let doc = pack.locale(loc).expect("locale should exist");
            assert!(!doc.items.is_empty(), "empty items in {loc}");
        }
        assert_eq!(pack.locale("zh-CN").unwrap().locale, "zh-Hans");
        assert_eq!(pack.locale("zh-TW").unwrap().locale, "zh-Hant");
        assert_eq!(pack.locale("en-US").unwrap().locale, "en");
    }

    #[test]
    fn case_insensitive_lookup_and_multilingual_display_names_work() {
        let pack = DictPack::load_bundled().unwrap();

        let (canonical, meta) = pack
            .lookup_item_ci("dicenormal")
            .expect("DiceNormal should match case-insensitively");
        assert_eq!(canonical, "DiceNormal");
        assert_eq!(meta.category, ItemCategory::Item);

        let (fork_id, fork_meta) = pack
            .lookup_item_ci("FORK_VINE")
            .expect("fork_vine should match case-insensitively");
        assert_eq!(fork_id, "fork_vine");
        assert_eq!(fork_meta.category, ItemCategory::Arc);

        assert_eq!(pack.display_name("zh-Hans", "1003"), "早雾");
        assert_eq!(pack.display_name("zh-Hant", "1003"), "早霧");
        assert_eq!(pack.display_name("en", "1003"), "Sakiri");

        assert_eq!(pack.display_name("zh-Hans", "fork_nonos"), "成功的第一步");
        assert_eq!(pack.display_name("ja", "fork_nonos"), "成功への第一歩");
        assert_eq!(
            pack.display_name("en", "fork_nonos"),
            "First Step to Success"
        );

        let ja_map = pack.localized_items_map("ja");
        assert!(ja_map.contains_key("1003"));
        assert!(ja_map.len() >= 180);
    }
}

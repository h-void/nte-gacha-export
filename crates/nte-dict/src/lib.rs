use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path};

use nte_core::{BannerOccurrenceInfo, GachaRule, ItemCategory, PoolGroup, Rarity, rule_for_pool};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictOrigin {
    Bundled,
    LocalHotUpdate,
}

#[derive(Debug, Error)]
pub enum DictError {
    #[error("failed to parse dictionary JSON ({0}): {1}")]
    Parse(&'static str, #[source] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported locale: {0}")]
    UnsupportedLocale(String),
    #[error("invalid dictionary relative path: {0}")]
    InvalidPath(String),
    #[error("missing required dictionary file: {0}")]
    MissingFile(String),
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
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
    #[serde(default)]
    pub gacha_rules: BTreeMap<String, GachaRule>,
    #[serde(default)]
    pub lottery_character_map: BTreeMap<String, String>,
    #[serde(default)]
    pub banner_key_aliases: BTreeMap<String, String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured_item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner_key: Option<String>,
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
    pub origin: DictOrigin,
    pub manifest: DictManifest,
    pub core: CoreDocument,
    pub occurrences: BannerOccurrencesDocument,
    pub locales: BTreeMap<String, LocaleDocument>,
    item_id_index: HashMap<String, String>,
}

fn validate_rel_path(rel: &str) -> Result<(), DictError> {
    let p = Path::new(rel);
    if rel.is_empty() || p.is_absolute() {
        return Err(DictError::InvalidPath(rel.to_string()));
    }
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(DictError::InvalidPath(rel.to_string())),
        }
    }
    Ok(())
}

/// Compares dotted numeric pack versions (e.g. `2026.11.22.1 > 2026.11.22`,
/// `2026.11.22.10 > 2026.11.22.2`).
pub fn compare_pack_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| p.trim().parse::<u32>().unwrap_or(0))
            .collect()
    };
    let pa = parse(a);
    let pb = parse(b);
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va != vb {
            return va.cmp(&vb);
        }
    }
    a.cmp(b)
}

impl DictPack {
    fn build(
        origin: DictOrigin,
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
            origin,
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

        Ok(Self::build(
            DictOrigin::Bundled,
            manifest,
            core,
            occurrences,
            locales,
        ))
    }

    /// Loads a hot-updated dictionary pack from disk and verifies every SHA-256 checksum.
    pub fn load_from_dir(dir: &Path) -> Result<Self, DictError> {
        let manifest_bytes = fs::read(dir.join("manifest.json"))?;
        let manifest: DictManifest =
            serde_json::from_slice(&manifest_bytes).map_err(|e| DictError::Parse("manifest", e))?;

        for (rel, expected) in &manifest.checksums_sha256 {
            validate_rel_path(rel)?;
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
            let rel = format!("locales/{code}.json");
            validate_rel_path(&rel)?;
            let raw = fs::read(dir.join(&rel))?;
            let doc: LocaleDocument =
                serde_json::from_slice(&raw).map_err(|e| DictError::Parse("locale", e))?;
            locales.insert(code.clone(), doc);
        }

        Ok(Self::build(
            DictOrigin::LocalHotUpdate,
            manifest,
            core,
            occurrences,
            locales,
        ))
    }

    /// Loads the best available dictionary pack: prefers a verified local hot-update in
    /// `local_dir` whenever its `pack_version` is at least as new as the bundled baseline,
    /// falling back safely to the bundled pack if missing, corrupt, or older.
    pub fn load_best(local_dir: &Path) -> Result<Self, DictError> {
        let bundled = Self::load_bundled()?;
        if local_dir.join("manifest.json").exists()
            && let Ok(local) = Self::load_from_dir(local_dir)
            && compare_pack_versions(&local.manifest.pack_version, &bundled.manifest.pack_version)
                .is_ge()
        {
            return Ok(local);
        }
        Ok(bundled)
    }

    /// Verifies every SHA-256 checksum in `manifest_bytes`, stages files into a sibling
    /// directory, validates full deserialization, and atomically installs into `target_dir`.
    pub fn install_verified_pack(
        target_dir: &Path,
        manifest_bytes: &[u8],
        files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, DictError> {
        let manifest: DictManifest =
            serde_json::from_slice(manifest_bytes).map_err(|e| DictError::Parse("manifest", e))?;

        for (rel, expected) in &manifest.checksums_sha256 {
            validate_rel_path(rel)?;
            let data = files
                .get(rel)
                .ok_or_else(|| DictError::MissingFile(rel.clone()))?;
            let actual = hex::encode(Sha256::digest(data));
            if &actual != expected {
                return Err(DictError::ChecksumMismatch {
                    file: rel.clone(),
                    expected: expected.clone(),
                    actual,
                });
            }
        }

        let parent = target_dir.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let staging = parent.join(format!(
            ".{}.staging",
            target_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("dict-pack")
        ));
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        fs::create_dir_all(&staging)?;

        // Write verified manifest and payload files into staging.
        fs::write(staging.join("manifest.json"), manifest_bytes)?;
        for (rel, data) in files {
            validate_rel_path(rel)?;
            let dest = staging.join(rel);
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p)?;
            }
            fs::write(dest, data)?;
        }

        // Validate the staged directory completely before touching target_dir.
        let verified = match Self::load_from_dir(&staging) {
            Ok(pack) => pack,
            Err(err) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(err);
            }
        };

        let backup = parent.join(format!(
            ".{}.prev",
            target_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("dict-pack")
        ));
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        if target_dir.exists() {
            fs::rename(target_dir, &backup)?;
        }
        if let Err(err) = fs::rename(&staging, target_dir) {
            if backup.exists() {
                let _ = fs::rename(&backup, target_dir);
            }
            return Err(DictError::Io(err));
        }
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }

        Ok(verified)
    }

    /// Reads an offline dictionary pack from `source_dir`, verifies all SHA-256 checksums,
    /// and installs it atomically into `target_dir`.
    pub fn install_from_local_dir(source_dir: &Path, target_dir: &Path) -> Result<Self, DictError> {
        let manifest_bytes = fs::read(source_dir.join("manifest.json"))?;
        let manifest: DictManifest =
            serde_json::from_slice(&manifest_bytes).map_err(|e| DictError::Parse("manifest", e))?;
        let mut files = BTreeMap::new();
        for rel in manifest.checksums_sha256.keys() {
            validate_rel_path(rel)?;
            files.insert(rel.clone(), fs::read(source_dir.join(rel))?);
        }
        Self::install_verified_pack(target_dir, &manifest_bytes, &files)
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

    /// Resolves the relative official icon asset path (e.g. `UI_Icon/AvatarImage/256/player_003_256.png`)
    /// for a given item ID if present in `core.json`.
    pub fn item_icon_path(&self, raw_id: &str) -> Option<&str> {
        let (_, meta) = self.lookup_item_ci(raw_id)?;
        meta.icon.as_deref()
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

    /// Returns a `banner_key -> localized banner title` map for UI rendering in any official locale.
    pub fn localized_banners_map(&self, locale: &str) -> BTreeMap<String, String> {
        let normalized = normalize_locale_code(locale);
        let en = self.locales.get("en");
        let doc = self.locales.get(&normalized).or(en);
        let mut out = BTreeMap::new();
        if let Some(en_doc) = en {
            for (k, v) in &en_doc.banners {
                let localized = doc
                    .and_then(|d| d.banners.get(k))
                    .cloned()
                    .unwrap_or_else(|| v.clone());
                out.insert(k.clone(), localized);
            }
        }
        if let Some(loc_doc) = doc {
            for (k, v) in &loc_doc.banners {
                out.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        out
    }

    /// Resolves effective `GachaRule` per pool group, preferring hot-updatable rules from
    /// `core.json` and falling back to built-in `nte_core::rule_for_pool` defaults.
    pub fn rules_by_pool(&self) -> BTreeMap<PoolGroup, GachaRule> {
        let mut out: BTreeMap<PoolGroup, GachaRule> = PoolGroup::ALL
            .into_iter()
            .map(|pg| (pg, rule_for_pool(pg)))
            .collect();
        for rule in self.core.gacha_rules.values() {
            out.insert(rule.pool_group, rule.clone());
        }
        out
    }

    fn resolve_lottery_banner_key(&self, occ: &BannerOccurrence) -> Option<String> {
        let has_banner = |key: &str| {
            self.locales
                .get("en")
                .is_some_and(|d| d.banners.contains_key(key))
                || self
                    .locales
                    .get("zh-Hans")
                    .is_some_and(|d| d.banners.contains_key(key))
        };
        if let Some(explicit) = occ.banner_key.as_deref().filter(|s| !s.is_empty()) {
            return Some(explicit.to_string());
        }

        let source_id = occ.source_id.as_str();
        if let Some(alias) = self.core.banner_key_aliases.get(source_id)
            && has_banner(alias)
        {
            return Some(alias.clone());
        }

        if let Some(suffix) = source_id.strip_prefix("Lottery_") {
            let direct = format!("Lottery_Kachimingcheng_{}", suffix.to_ascii_lowercase());
            if has_banner(&direct) {
                return Some(direct);
            }
            // CamelCase initials fallback (e.g. Lottery_AnHunQu -> Lottery_Kachimingcheng_ahq)
            let initials: String = suffix
                .chars()
                .filter(|c| c.is_ascii_uppercase())
                .map(|c| c.to_ascii_lowercase())
                .collect();
            if initials.len() >= 2 {
                let abbr = format!("Lottery_Kachimingcheng_{initials}");
                if has_banner(&abbr) {
                    return Some(abbr);
                }
            }
        }

        if has_banner(source_id) {
            return Some(source_id.to_string());
        }
        None
    }

    fn resolve_featured_character_id(&self, occ: &BannerOccurrence) -> Option<String> {
        if let Some(explicit) = occ.featured_item_id.as_deref().filter(|s| !s.is_empty()) {
            return Some(explicit.to_string());
        }
        let suffix = occ
            .source_id
            .strip_prefix("Lottery_")
            .or_else(|| occ.source_id.strip_prefix("ForkLottery_"))?;
        let lower = suffix.to_ascii_lowercase();
        if let Some(id) = self.core.lottery_character_map.get(&lower) {
            return Some(id.clone());
        }
        // Fallback: match against English character names in the loaded dict-pack
        if let Some(en) = self.locales.get("en") {
            for (item_id, meta) in &self.core.items {
                if meta.category != ItemCategory::Character {
                    continue;
                }
                if let Some(loc_item) = en.items.get(item_id) {
                    let normalized: String = loc_item
                        .name
                        .chars()
                        .filter(char::is_ascii_alphanumeric)
                        .map(|c| c.to_ascii_lowercase())
                        .collect();
                    if normalized == lower {
                        return Some(item_id.clone());
                    }
                }
            }
        }
        None
    }

    /// Resolves chronological banner occurrences (including computed debut/rerun `run_number`
    /// and paired Arc Research `ForkLottery_*` windows) for segmented statistics.
    pub fn occurrence_infos(&self) -> Vec<BannerOccurrenceInfo> {
        let mut sorted: Vec<&BannerOccurrence> = self.occurrences.occurrences.iter().collect();
        sorted.sort_by(|a, b| {
            a.active_from
                .cmp(&b.active_from)
                .then_with(|| a.occurrence_id.cmp(&b.occurrence_id))
        });

        // Build case-insensitive suffix -> canonical ForkLottery_* pool key lookup.
        let mut fork_by_suffix: HashMap<String, String> = HashMap::new();
        for key in self.core.pools.keys() {
            if let Some(suffix) = key.strip_prefix("ForkLottery_") {
                fork_by_suffix.insert(suffix.to_ascii_lowercase(), key.clone());
            }
        }
        if let Some(en) = self.locales.get("en") {
            for key in en.banners.keys() {
                if let Some(suffix) = key.strip_prefix("ForkLottery_") {
                    fork_by_suffix
                        .entry(suffix.to_ascii_lowercase())
                        .or_insert_with(|| key.clone());
                }
            }
        }

        let mut counts: HashMap<(PoolGroup, String), u32> = HashMap::new();
        let mut out = Vec::new();

        for occ in sorted {
            let key = (occ.pool_group, occ.source_id.to_ascii_lowercase());
            let run_number = {
                let c = counts.entry(key).or_insert(0);
                *c += 1;
                *c
            };
            let featured_item_id = self.resolve_featured_character_id(occ);
            let banner_key = self.resolve_lottery_banner_key(occ);

            out.push(BannerOccurrenceInfo {
                occurrence_id: occ.occurrence_id.clone(),
                source_id: occ.source_id.clone(),
                pool_group: occ.pool_group,
                active_from: occ.active_from.clone(),
                active_until: occ.active_until.clone(),
                version: occ.version.clone(),
                run_number,
                banner_key,
                featured_item_id: featured_item_id.clone(),
            });

            // Pair LimitedCharacter banners with their matching ForkLottery_* Arc Research banners.
            if occ.pool_group == PoolGroup::LimitedCharacter
                && let Some(suffix) = occ.source_id.strip_prefix("Lottery_")
                && let Some(fork_id) = fork_by_suffix.get(&suffix.to_ascii_lowercase())
            {
                let arc_occ_id = if let Some((_, date_part)) = occ.occurrence_id.split_once('@') {
                    format!("{fork_id}@{date_part}")
                } else {
                    format!("{fork_id}@{}", occ.version)
                };
                let arc_featured = self
                    .core
                    .pools
                    .get(fork_id)
                    .and_then(|p| p.pickup_item_ids.first().cloned())
                    .or(featured_item_id);
                out.push(BannerOccurrenceInfo {
                    occurrence_id: arc_occ_id,
                    source_id: fork_id.clone(),
                    pool_group: PoolGroup::ArcResearch,
                    active_from: occ.active_from.clone(),
                    active_until: occ.active_until.clone(),
                    version: occ.version.clone(),
                    run_number,
                    banner_key: Some(fork_id.clone()),
                    featured_item_id: arc_featured,
                });
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn bundled_pack_loads_all_nine_official_locales_and_normalizes_aliases() {
        let pack = DictPack::load_bundled().expect("bundled pack should load");
        assert_eq!(pack.origin, DictOrigin::Bundled);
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
        assert_eq!(
            pack.item_icon_path("1003"),
            Some("UI_Icon/AvatarImage/256/player_003_256.png")
        );
    }

    #[test]
    fn hot_update_install_verifies_sha256_and_load_best_prefers_newer_pack() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("dict-pack");

        // Build a synthetic newer hot-update pack from the bundled baseline with a future pack_version.
        let mut manifest: DictManifest = serde_json::from_str(BUNDLED_MANIFEST).unwrap();
        manifest.pack_version = "2099.01.01".to_string();

        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        files.insert("core.json".to_string(), BUNDLED_CORE.as_bytes().to_vec());
        files.insert(
            "banner-occurrences.json".to_string(),
            BUNDLED_OCCURRENCES.as_bytes().to_vec(),
        );
        for &(code, raw) in BUNDLED_LOCALES {
            files.insert(format!("locales/{code}.json"), raw.as_bytes().to_vec());
        }
        manifest.checksums_sha256 = files
            .iter()
            .map(|(k, v)| (k.clone(), hex::encode(Sha256::digest(v))))
            .collect();
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap();

        // Tampered file must be rejected before touching target_dir.
        let mut tampered = files.clone();
        tampered.insert("core.json".to_string(), b"{}".to_vec());
        assert!(matches!(
            DictPack::install_verified_pack(&target, &manifest_bytes, &tampered),
            Err(DictError::ChecksumMismatch { .. })
        ));
        assert!(!target.exists());

        // Valid pack installs cleanly and load_best picks it up over bundled.
        let installed = DictPack::install_verified_pack(&target, &manifest_bytes, &files).unwrap();
        assert_eq!(installed.origin, DictOrigin::LocalHotUpdate);
        assert_eq!(installed.manifest.pack_version, "2099.01.01");

        let best = DictPack::load_best(&target).unwrap();
        assert_eq!(best.origin, DictOrigin::LocalHotUpdate);
        assert_eq!(best.manifest.pack_version, "2099.01.01");
    }

    #[test]
    fn occurrence_infos_computes_reruns_pairs_arc_banners_and_localizes_titles() {
        let pack = DictPack::load_bundled().unwrap();
        let infos = pack.occurrence_infos();

        let nanali_runs: Vec<_> = infos
            .iter()
            .filter(|o| {
                o.pool_group == PoolGroup::LimitedCharacter && o.source_id == "Lottery_Nanali"
            })
            .collect();
        assert_eq!(nanali_runs.len(), 2);
        assert_eq!(nanali_runs[0].version, "1.0");
        assert_eq!(nanali_runs[0].run_number, 1);
        assert_eq!(nanali_runs[0].featured_item_id.as_deref(), Some("1010"));
        assert_eq!(
            nanali_runs[0].banner_key.as_deref(),
            Some("Lottery_Kachimingcheng_nanali")
        );
        assert_eq!(nanali_runs[1].version, "1.3");
        assert_eq!(nanali_runs[1].run_number, 2);

        // Case-insensitive pairing: Lottery_ZhenHong <-> ForkLottery_Zhenhong
        let zhenhong_arcs: Vec<_> = infos
            .iter()
            .filter(|o| {
                o.pool_group == PoolGroup::ArcResearch && o.source_id == "ForkLottery_Zhenhong"
            })
            .collect();
        assert_eq!(zhenhong_arcs.len(), 2);
        assert_eq!(zhenhong_arcs[0].run_number, 1);
        assert_eq!(zhenhong_arcs[1].run_number, 2);

        let zh_banners = pack.localized_banners_map("zh-Hans");
        assert_eq!(
            zh_banners
                .get("Lottery_Kachimingcheng_nanali")
                .map(String::as_str),
            Some("王牌一代目")
        );
        assert_eq!(
            zh_banners.get("ForkLottery_Zhenhong").map(String::as_str),
            Some("决意特刊")
        );

        // Verify ForkLottery pickup_item_ids are populated automatically from NTE_Assets UpList
        let featured_arcs = pack.featured_arc_ids();
        assert!(featured_arcs.contains("fork_TigerTally"));
        assert!(featured_arcs.contains("fork_exe"));
        assert!(featured_arcs.len() >= 12);

        // Verify v1.6 banner occurrences, featured character IDs, CN-first banner aliases, and paired Arc pools
        let nixia = infos
            .iter()
            .find(|o| o.occurrence_id == "Lottery_Nixia@2026-12")
            .expect("v1.6 Nixia banner should exist");
        assert_eq!(nixia.version, "1.6");
        assert_eq!(nixia.run_number, 1);
        assert_eq!(nixia.featured_item_id.as_deref(), Some("1078"));
        assert_eq!(
            nixia.banner_key.as_deref(),
            Some("Lottery_Kachimingcheng_Nitsa")
        );
        assert_eq!(
            zh_banners
                .get("Lottery_Kachimingcheng_Nitsa")
                .map(String::as_str),
            Some("流形理论")
        );

        let huili = infos
            .iter()
            .find(|o| o.occurrence_id == "Lottery_Huili@2027-01")
            .expect("v1.6 Huili banner should exist");
        assert_eq!(huili.version, "1.6");
        assert_eq!(huili.run_number, 1);
        assert_eq!(huili.featured_item_id.as_deref(), Some("1044"));
        assert_eq!(
            huili.banner_key.as_deref(),
            Some("Lottery_Kachimingcheng_Eri")
        );
        assert_eq!(
            zh_banners
                .get("Lottery_Kachimingcheng_Eri")
                .map(String::as_str),
            Some("人偶的悖论")
        );

        let yiluoyi_rerun = infos
            .iter()
            .find(|o| o.occurrence_id == "Lottery_Yiluoyi@2026-12")
            .expect("v1.6 Yiluoyi rerun should exist");
        assert_eq!(yiluoyi_rerun.run_number, 2);

        let canhong_rerun = infos
            .iter()
            .find(|o| o.occurrence_id == "Lottery_Canhong@2027-01")
            .expect("v1.6 Canhong rerun should exist");
        assert_eq!(canhong_rerun.run_number, 2);

        assert!(
            infos
                .iter()
                .any(|o| o.occurrence_id == "ForkLottery_Nixia@2026-12")
        );
        assert!(
            infos
                .iter()
                .any(|o| o.occurrence_id == "ForkLottery_Huili@2027-01")
        );

        // Verify all scheduled limited character banners resolve featured_item_id and banner_key purely from core.json
        for occ in infos
            .iter()
            .filter(|o| o.pool_group == PoolGroup::LimitedCharacter)
        {
            assert!(
                occ.featured_item_id.is_some(),
                "missing featured_item_id for {}",
                occ.occurrence_id
            );
            assert!(
                occ.banner_key.is_some(),
                "missing banner_key for {}",
                occ.occurrence_id
            );
        }
    }

    #[test]
    fn data_driven_future_character_and_hot_updated_rules_require_no_code_changes() {
        assert!(compare_pack_versions("2026.11.23.1", "2026.11.23").is_gt());
        assert!(compare_pack_versions("2026.11.23.10", "2026.11.23.2").is_gt());

        let mut pack = DictPack::load_bundled().unwrap();
        pack.core
            .lottery_character_map
            .insert("futurehero".to_string(), "1999".to_string());
        pack.core.banner_key_aliases.insert(
            "Lottery_FutureHero".to_string(),
            "Lottery_Kachimingcheng_fh".to_string(),
        );
        if let Some(en) = pack.locales.get_mut("en") {
            en.banners.insert(
                "Lottery_Kachimingcheng_fh".to_string(),
                "Future Horizon".to_string(),
            );
        }
        pack.occurrences.occurrences.push(BannerOccurrence {
            occurrence_id: "Lottery_FutureHero@2027-01".to_string(),
            source_id: "Lottery_FutureHero".to_string(),
            pool_group: PoolGroup::LimitedCharacter,
            active_from: Some("2027-01-01 06:00:00".to_string()),
            active_until: Some("2027-01-22 06:00:00".to_string()),
            version: "2.0".to_string(),
            featured_item_id: None,
            banner_key: None,
        });

        let infos = pack.occurrence_infos();
        let future = infos
            .iter()
            .find(|o| o.occurrence_id == "Lottery_FutureHero@2027-01")
            .expect("future banner should be emitted");
        assert_eq!(future.featured_item_id.as_deref(), Some("1999"));
        assert_eq!(
            future.banner_key.as_deref(),
            Some("Lottery_Kachimingcheng_fh")
        );

        // Hot-updated gacha_rules in core.json override built-in defaults
        if let Some(rule) = pack.core.gacha_rules.get_mut("monopoly_limited") {
            rule.hard_pity_s = 80;
        }
        let rules = pack.rules_by_pool();
        assert_eq!(
            rules
                .get(&PoolGroup::LimitedCharacter)
                .map(|r| r.hard_pity_s),
            Some(80)
        );
    }
}

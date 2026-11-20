use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use nte_core::{ItemCategory, PoolGroup, Rarity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const SUPPORTED_LOCALES: &[&str] = &[
    "de", "en", "es", "fr", "ja", "ko", "ru", "zh-CN", "zh-Hans", "zh-Hant",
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
        "zh-CN",
        include_str!("../../../dict-pack/locales/zh-CN.json"),
    ),
    (
        "zh-Hans",
        include_str!("../../../dict-pack/locales/zh-Hans.json"),
    ),
    (
        "zh-Hant",
        include_str!("../../../dict-pack/locales/zh-Hant.json"),
    ),
];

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchCandidate {
    pub item_id: String,
    pub display_name: String,
    pub category: ItemCategory,
    pub rarity: Rarity,
    pub score: f32,
    pub exact: bool,
}

#[derive(Debug, Clone)]
pub struct DictPack {
    pub manifest: DictManifest,
    pub core: CoreDocument,
    pub occurrences: BannerOccurrencesDocument,
    pub locales: BTreeMap<String, LocaleDocument>,
}

impl DictPack {
    /// Loads the embedded baseline 10-locale dictionary pack compiled into the binary.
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

        Ok(Self {
            manifest,
            core,
            occurrences,
            locales,
        })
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

        Ok(Self {
            manifest,
            core,
            occurrences,
            locales,
        })
    }

    pub fn locale(&self, locale: &str) -> Result<&LocaleDocument, DictError> {
        self.locales
            .get(locale)
            .ok_or_else(|| DictError::UnsupportedLocale(locale.to_string()))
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
        if let Some(doc) = self.locales.get(locale)
            && let Some(item) = doc.items.get(item_id)
        {
            return item.name.clone();
        }
        if let Some(en) = self.locales.get("en")
            && let Some(item) = en.items.get(item_id)
        {
            return item.name.clone();
        }
        item_id.to_string()
    }

    /// Fuzzy-matches an OCR text string to canonical NTE items in `locale`, optionally
    /// narrowed by pool group and HSV-detected rarity.
    pub fn match_ocr_item(
        &self,
        locale: &str,
        raw_text: &str,
        pool_filter: Option<PoolGroup>,
        rarity_filter: Option<Rarity>,
        limit: usize,
    ) -> Result<Vec<MatchCandidate>, DictError> {
        let loc_doc = self.locale(locale)?;
        let query = normalize_ocr_text(raw_text);
        if query.is_empty() {
            return Ok(Vec::new());
        }

        let required_tag = pool_filter.map(|pg| match pg {
            PoolGroup::LimitedCharacter | PoolGroup::StandardCharacter => "monopoly",
            PoolGroup::ArcResearch => "arc_research",
            PoolGroup::MysteryBox => "mystery_box",
        });

        let mut candidates = Vec::new();
        for (item_id, names) in &loc_doc.items {
            let Some(meta) = self.core.items.get(item_id) else {
                continue;
            };
            if let Some(tag) = required_tag
                && !meta.pool_tags.iter().any(|t| t == tag)
            {
                continue;
            }
            if let Some(rar) = rarity_filter
                && rar != Rarity::Unknown
                && meta.rarity != rar
            {
                continue;
            }

            let norm_bare = normalize_ocr_text(&names.name);
            let norm_prefixed = normalize_ocr_text(&names.prefixed_name);

            let s_bare = similarity(&query, &norm_bare);
            let s_prefixed = similarity(&query, &norm_prefixed);
            let score = s_bare.max(s_prefixed);
            let exact = query == norm_bare || query == norm_prefixed;

            if score >= 0.45 {
                candidates.push(MatchCandidate {
                    item_id: item_id.clone(),
                    display_name: names.name.clone(),
                    category: meta.category,
                    rarity: meta.rarity,
                    score,
                    exact,
                });
            }
        }

        candidates.sort_by(|a, b| {
            b.exact
                .cmp(&a.exact)
                .then_with(|| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.item_id.cmp(&b.item_id))
        });
        candidates.truncate(limit);
        Ok(candidates)
    }

    /// Checks whether a Column-1 text string matches a known non-pull bonus label in `locale`.
    pub fn classify_bonus_label(&self, locale: &str, raw_text: &str) -> Option<&'static str> {
        let loc_doc = self.locales.get(locale)?;
        let query = normalize_ocr_text(raw_text);
        if query.is_empty() {
            return None;
        }
        for key in ["points_gift", "slumberland"] {
            if let Some(label) = loc_doc.labels.get(key)
                && similarity(&query, &normalize_ocr_text(label)) >= 0.78
            {
                return Some(key);
            }
        }
        None
    }
}

/// Normalizes OCR strings by collapsing whitespace, unifying dot/punctuation variants
/// commonly confused by OCR (`-`, `■`, `▪`, `”`, `・`, `•`), and lowercasing.
pub fn normalize_ocr_text(input: &str) -> String {
    input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' | '■' | '▪' | '”' | '“' | '•' | '・' | '·' | '.' => '·',
            '’' | '‘' => '\'',
            other => other,
        })
        .collect::<String>()
        .to_lowercase()
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let m = a_chars.len();
    let n = b_chars.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

pub fn similarity(a: &str, b: &str) -> f32 {
    let max_len = a.chars().count().max(b.chars().count());
    if max_len == 0 {
        return 1.0;
    }
    let dist = levenshtein(a, b);
    1.0 - (dist as f32 / max_len as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pack_loads_all_ten_locales_with_valid_checksums() {
        let pack = DictPack::load_bundled().expect("bundled pack should load");
        assert!(pack.manifest.item_count >= 100);
        for &loc in SUPPORTED_LOCALES {
            let doc = pack.locale(loc).expect("locale should exist");
            assert!(
                doc.labels.contains_key("limited_board"),
                "missing limited_board in {loc}"
            );
            assert!(
                doc.labels.contains_key("points_gift"),
                "missing points_gift in {loc}"
            );
            assert!(
                doc.labels.contains_key("slumberland"),
                "missing slumberland in {loc}"
            );
            assert!(!doc.items.is_empty(), "empty items in {loc}");
        }
    }

    #[test]
    fn fuzzy_matcher_corrects_dot_and_character_ocr_noise() {
        let pack = DictPack::load_bundled().unwrap();
        // OCR misread '·' as '■' in Chinese prefixed name
        let hits = pack
            .match_ocr_item(
                "zh-Hans",
                "角色■早雾",
                Some(PoolGroup::LimitedCharacter),
                Some(Rarity::S),
                3,
            )
            .unwrap();
        assert!(!hits.is_empty());
        assert_eq!(hits[0].item_id, "1003");
        assert!(hits[0].exact);

        // English noisy OCR ("Character-Sakiir")
        let en_hits = pack
            .match_ocr_item(
                "en",
                "Character-Sakiir",
                Some(PoolGroup::LimitedCharacter),
                Some(Rarity::S),
                3,
            )
            .unwrap();
        assert!(!en_hits.is_empty());
        assert_eq!(en_hits[0].item_id, "1003");
        assert!(en_hits[0].score > 0.8);
    }

    #[test]
    fn bonus_label_detection_works_across_locales() {
        let pack = DictPack::load_bundled().unwrap();
        assert_eq!(
            pack.classify_bonus_label("zh-Hans", "集点赠礼"),
            Some("points_gift")
        );
        assert_eq!(
            pack.classify_bonus_label("zh-Hant", "集點贈禮"),
            Some("points_gift")
        );
        assert_eq!(
            pack.classify_bonus_label("en", "Points Gift"),
            Some("points_gift")
        );
        assert_eq!(
            pack.classify_bonus_label("ja", "スリープゾーン"),
            Some("slumberland")
        );
        assert_eq!(
            pack.classify_bonus_label("ko", "안식의 땅"),
            Some("slumberland")
        );
        assert_eq!(
            pack.classify_bonus_label("ru", "Подарок за очки"),
            Some("points_gift")
        );
    }
}

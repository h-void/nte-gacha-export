use std::collections::{BTreeMap, HashSet};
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchCandidate {
    pub item_id: String,
    pub display_name: String,
    pub category: ItemCategory,
    pub rarity: Rarity,
    pub score: f32,
    pub exact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrScriptFamily {
    Cjk,
    Korean,
    Latin,
    Cyrillic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrContextDetection {
    pub locale: String,
    pub confidence: f32,
    pub pool_group: Option<PoolGroup>,
    pub script_family: OcrScriptFamily,
}

pub fn script_family_for_locale(locale: &str) -> OcrScriptFamily {
    match normalize_locale_code(locale).as_str() {
        "zh-Hans" | "zh-Hant" | "ja" => OcrScriptFamily::Cjk,
        "ko" => OcrScriptFamily::Korean,
        "ru" => OcrScriptFamily::Cyrillic,
        _ => OcrScriptFamily::Latin,
    }
}

#[derive(Debug, Clone)]
pub struct DictPack {
    pub manifest: DictManifest,
    pub core: CoreDocument,
    pub occurrences: BannerOccurrencesDocument,
    pub locales: BTreeMap<String, LocaleDocument>,
}

impl DictPack {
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
        let normalized = normalize_locale_code(locale);
        self.locales
            .get(&normalized)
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
        let normalized = normalize_locale_code(locale);
        if let Some(doc) = self.locales.get(&normalized)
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

    /// Automatically detects the game UI locale, pool group, and required OCR script family
    /// from OCR text snippets extracted from a screenshot or video keyframe.
    pub fn detect_ocr_context(&self, texts: &[&str]) -> OcrContextDetection {
        let joined: String = texts.join(" ");

        // Fast script-level signals
        let has_kana = joined
            .chars()
            .any(|c| ('\u{3040}'..='\u{30FF}').contains(&c));
        let has_hangul = joined.chars().any(|c| {
            ('\u{AC00}'..='\u{D7AF}').contains(&c)
                || ('\u{1100}'..='\u{11FF}').contains(&c)
                || ('\u{3130}'..='\u{318F}').contains(&c)
        });
        let has_cyrillic = joined
            .chars()
            .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
        let has_cjk = joined
            .chars()
            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));

        let normalized_inputs: Vec<String> = texts
            .iter()
            .map(|t| normalize_ocr_text(t))
            .filter(|s| !s.is_empty())
            .collect();

        let mut scores: Vec<(String, f32)> = Vec::new();
        for (loc_code, loc_doc) in &self.locales {
            let mut score = 0.0_f32;

            // Script priors
            if has_kana && loc_code == "ja" {
                score += 6.0;
            }
            if has_hangul && loc_code == "ko" {
                score += 6.0;
            }
            if has_cyrillic && loc_code == "ru" {
                score += 6.0;
            }
            if has_cjk
                && !has_kana
                && !has_hangul
                && (loc_code == "zh-Hans" || loc_code == "zh-Hant")
            {
                score += 1.5;
            }

            // Score against UI header / pool / bonus labels
            for label_val in loc_doc.labels.values() {
                let norm_label = normalize_ocr_text(label_val);
                if norm_label.is_empty() {
                    continue;
                }
                for inp in &normalized_inputs {
                    if inp == &norm_label || inp.contains(&norm_label) {
                        score += 3.0;
                    } else {
                        let sim = similarity(inp, &norm_label);
                        if sim >= 0.80 {
                            score += sim * 2.0;
                        }
                    }
                }
            }

            // Score against localized item names (bare + prefixed)
            for item_names in loc_doc.items.values() {
                let nb = normalize_ocr_text(&item_names.name);
                let np = normalize_ocr_text(&item_names.prefixed_name);
                for inp in &normalized_inputs {
                    if inp == &nb || inp == &np {
                        score += 2.0;
                    } else if similarity(inp, &nb).max(similarity(inp, &np)) >= 0.86 {
                        score += 1.2;
                    }
                }
            }

            scores.push((loc_code.clone(), score));
        }

        scores.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });

        let (best_locale, best_score) = scores
            .first()
            .cloned()
            .unwrap_or_else(|| ("en".to_string(), 0.0));
        let second_score = scores.get(1).map(|x| x.1).unwrap_or(0.0);

        let confidence = if best_score <= 0.0 {
            0.0
        } else {
            let margin = ((best_score - second_score) / best_score.max(1.0)).clamp(0.0, 1.0);
            (0.5 + 0.5 * margin).min(1.0)
        };

        let pool_group = self.detect_pool_from_ocr_texts(&best_locale, texts);
        let script_family = script_family_for_locale(&best_locale);

        OcrContextDetection {
            locale: best_locale,
            confidence,
            pool_group,
            script_family,
        }
    }

    /// Automatically detects which pool (`limited_character`, `standard_character`,
    /// `arc_research`, `mystery_box`) a page belongs to from its OCR text snippets.
    pub fn detect_pool_from_ocr_texts(&self, locale: &str, texts: &[&str]) -> Option<PoolGroup> {
        let loc_doc = self.locale(locale).ok()?;
        let checks: &[(&str, PoolGroup)] = &[
            ("limited_board", PoolGroup::LimitedCharacter),
            ("standard_board", PoolGroup::StandardCharacter),
            ("arc_research", PoolGroup::ArcResearch),
            ("arc_research_program", PoolGroup::ArcResearch),
            ("mystery_box_record", PoolGroup::MysteryBox),
        ];

        let mut best: Option<(PoolGroup, f32)> = None;
        for raw in texts {
            let norm = normalize_ocr_text(raw);
            if norm.is_empty() {
                continue;
            }
            for &(label_key, pg) in checks {
                let Some(label) = loc_doc.labels.get(label_key) else {
                    continue;
                };
                let norm_label = normalize_ocr_text(label);
                let sim = if norm == norm_label || norm.contains(&norm_label) {
                    1.0
                } else {
                    similarity(&norm, &norm_label)
                };
                if sim >= 0.78 && best.is_none_or(|(_, prev)| sim > prev) {
                    best = Some((pg, sim));
                }
            }
        }
        best.map(|(pg, _)| pg)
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
        let loc_doc = self.locale(locale).ok()?;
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
    fn bundled_pack_loads_all_nine_official_locales_and_normalizes_aliases() {
        let pack = DictPack::load_bundled().expect("bundled pack should load");
        assert!(pack.manifest.item_count >= 100);
        assert_eq!(pack.locales.len(), 9);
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
        // Alias normalization
        assert_eq!(pack.locale("zh-CN").unwrap().locale, "zh-Hans");
        assert_eq!(pack.locale("zh-TW").unwrap().locale, "zh-Hant");
        assert_eq!(pack.locale("en-US").unwrap().locale, "en");
    }

    #[test]
    fn auto_detects_all_nine_official_game_locales_and_pools() {
        let pack = DictPack::load_bundled().unwrap();
        let cases: &[(&[&str], &str, Option<PoolGroup>, OcrScriptFamily)] = &[
            (
                &["限定棋盘", "投掷点数", "道具名称", "获得时间", "集点赠礼"],
                "zh-Hans",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Cjk,
            ),
            (
                &["限定棋盤", "投擲點數", "道具名稱", "獲得時間", "集點贈禮"],
                "zh-Hant",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Cjk,
            ),
            (
                &[
                    "Limited Board",
                    "Roll Result",
                    "Item Name",
                    "Acquisition Time",
                ],
                "en",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Latin,
            ),
            (
                &["限定ボード", "サイコロポイント", "アイテム名", "獲得時間"],
                "ja",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Cjk,
            ),
            (
                &["한정 보드", "주사위 숫자", "아이템 이름", "획득 시간"],
                "ko",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Korean,
            ),
            (
                &[
                    "Limitiertes Spielbrett",
                    "Würfelergebnis",
                    "Gegenstand-Name",
                    "Erwerbszeit",
                ],
                "de",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Latin,
            ),
            (
                &[
                    "Tablero estándar",
                    "Resultado de tirada",
                    "Nombre de objeto",
                    "Hora de adquisición",
                ],
                "es",
                Some(PoolGroup::StandardCharacter),
                OcrScriptFamily::Latin,
            ),
            (
                &[
                    "Recherche d’arc",
                    "Nom de l’objet",
                    "Heure de l’acquisition",
                ],
                "fr",
                Some(PoolGroup::ArcResearch),
                OcrScriptFamily::Latin,
            ),
            (
                &[
                    "Эксклюзивная доска",
                    "Результат броска",
                    "Название предмета",
                    "Время получения",
                ],
                "ru",
                Some(PoolGroup::LimitedCharacter),
                OcrScriptFamily::Cyrillic,
            ),
        ];

        for &(snippets, expected_locale, expected_pool, expected_script) in cases {
            let detected = pack.detect_ocr_context(snippets);
            assert_eq!(detected.locale, expected_locale, "snippets={snippets:?}");
            assert_eq!(detected.pool_group, expected_pool, "snippets={snippets:?}");
            assert_eq!(detected.script_family, expected_script);
            assert!(detected.confidence > 0.5);
        }
    }

    #[test]
    fn fuzzy_matcher_corrects_dot_and_character_ocr_noise() {
        let pack = DictPack::load_bundled().unwrap();
        let hits = pack
            .match_ocr_item(
                "zh-CN",
                "角色■早雾",
                Some(PoolGroup::LimitedCharacter),
                Some(Rarity::S),
                3,
            )
            .unwrap();
        assert!(!hits.is_empty());
        assert_eq!(hits[0].item_id, "1003");
        assert!(hits[0].exact);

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

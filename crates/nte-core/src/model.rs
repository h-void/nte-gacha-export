use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_NAME: &str = "nte-gacha-record";
pub const SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolGroup {
    LimitedCharacter,
    StandardCharacter,
    ArcResearch,
    MysteryBox,
}

impl PoolGroup {
    pub const ALL: [PoolGroup; 4] = [
        PoolGroup::LimitedCharacter,
        PoolGroup::StandardCharacter,
        PoolGroup::ArcResearch,
        PoolGroup::MysteryBox,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::LimitedCharacter => "limited_character",
            Self::StandardCharacter => "standard_character",
            Self::ArcResearch => "arc_research",
            Self::MysteryBox => "mystery_box",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Character,
    Arc,
    Outfit,
    Glider,
    Vehicle,
    VehicleModule,
    Item,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rarity {
    S,
    A,
    B,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollType {
    Dice,
    PointsGift,
    Slumberland,
    ChaseReward,
    ArcPull,
    MysterySingle,
}

impl RollType {
    pub fn counts_as_pull(self) -> bool {
        matches!(self, Self::Dice | Self::ArcPull | Self::MysterySingle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceMethod {
    OcrVideo,
    OcrScreenshot,
    ImportNativeJson,
    ImportCommunityJson,
    ImportCsv,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordSource {
    pub method: SourceMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
    #[serde(default)]
    pub reviewed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GachaRecord {
    pub record_id: String,
    pub pool_group: PoolGroup,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrence_id: Option<String>,
    /// Normalized "YYYY-MM-DD HH:MM:SS"
    pub obtained_at: String,
    /// 0-based order within records sharing the exact same `obtained_at` (newest first in-game).
    pub event_ordinal: u32,
    pub item_id: String,
    pub raw_name: String,
    pub category: ItemCategory,
    pub rarity: Rarity,
    #[serde(default = "default_quantity")]
    pub quantity: u32,
    pub roll_type: RollType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll_points: Option<u8>,
    pub counts_as_pull: bool,
    pub source: RecordSource,
}

fn default_quantity() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileMeta {
    pub profile_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default = "default_tz")]
    pub timezone_offset: String,
}

fn default_tz() -> String {
    "+08:00".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMetadata {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GachaDocument {
    pub schema: String,
    pub schema_version: String,
    pub exported_at: String,
    pub app: AppMetadata,
    pub profile: ProfileMeta,
    pub pools: BTreeMap<PoolGroup, Vec<GachaRecord>>,
}

impl GachaDocument {
    pub fn empty(profile: ProfileMeta, exported_at: impl Into<String>) -> Self {
        let mut pools = BTreeMap::new();
        for pg in PoolGroup::ALL {
            pools.insert(pg, Vec::new());
        }
        Self {
            schema: SCHEMA_NAME.to_string(),
            schema_version: SCHEMA_VERSION.to_string(),
            exported_at: exported_at.into(),
            app: AppMetadata {
                name: "nte-gacha-export".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            profile,
            pools,
        }
    }
}

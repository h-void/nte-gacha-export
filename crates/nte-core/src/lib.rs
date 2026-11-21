pub mod merge;
pub mod model;
pub mod rules;
pub mod stats;

pub use merge::{MergeReport, backfill_document_metadata, compute_record_id, merge_pool_records};
pub use model::{
    AppMetadata, GachaDocument, GachaRecord, ItemCategory, PoolGroup, ProfileMeta, Rarity,
    RecordSource, RollType, SCHEMA_NAME, SCHEMA_VERSION, SourceMethod,
};
pub use rules::{GachaRule, rule_for_pool};
pub use stats::{FiveStarHit, PoolStats, ProfileOverview, compute_overview, compute_pool_stats};

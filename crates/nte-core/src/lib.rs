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
pub use stats::{
    BannerOccurrenceInfo, BannerSegmentBannerRef, BannerSegmentStats, FiveStarHit, PityBucket,
    PoolStats, ProfileOverview, build_pity_distribution, compute_overview,
    compute_overview_with_occurrences, compute_overview_with_rules_and_occurrences,
    compute_pool_stats, compute_pool_stats_with_occurrences,
    compute_pool_stats_with_rule_and_occurrences,
};

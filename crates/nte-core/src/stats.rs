use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{GachaDocument, GachaRecord, ItemCategory, PoolGroup, Rarity};
use crate::rules::{GachaRule, rule_for_pool};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FiveStarHit {
    pub record_id: String,
    pub item_id: String,
    pub raw_name: String,
    pub category: ItemCategory,
    pub obtained_at: String,
    pub banner_id: Option<String>,
    pub pity_used: u32,
    /// For Arc Research: `Some(true)` = won featured UP, `Some(false)` = off-rate, `None` = N/A.
    pub is_rate_up: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoolStats {
    pub pool_group: PoolGroup,
    pub rule: GachaRule,
    pub total_records: u32,
    pub total_pulls: u32,
    pub excluded_bonus_count: u32,
    pub current_pity_s: u32,
    pub s_count: u32,
    pub a_count: u32,
    pub b_count: u32,
    pub average_pulls_per_s: Option<f64>,
    pub total_roll_points: u64,
    pub five_star_hits: Vec<FiveStarHit>,
    /// Arc Research specific: featured S hits vs off-rate S hits.
    pub featured_s_count: u32,
    pub off_rate_s_count: u32,
    pub featured_win_rate: Option<f64>,
    pub next_s_guaranteed_up: Option<bool>,
    pub earliest_time: Option<String>,
    pub latest_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileOverview {
    pub total_pulls: u32,
    pub total_s_count: u32,
    pub pools: BTreeMap<PoolGroup, PoolStats>,
}

/// Computes NTE-accurate statistics for a pool.
///
/// `records` may be supplied newest-first (display order) or oldest-first;
/// internally sorted chronologically oldest-first for exact pity tracking.
pub fn compute_pool_stats(
    pool_group: PoolGroup,
    records: &[GachaRecord],
    featured_item_ids: &HashSet<String>,
) -> PoolStats {
    let rule = rule_for_pool(pool_group);

    // Order chronologically: oldest timestamp first; within the same second, higher event_ordinal is older.
    let mut ordered: Vec<&GachaRecord> = records.iter().collect();
    ordered.sort_by(|a, b| {
        a.obtained_at
            .cmp(&b.obtained_at)
            .then_with(|| b.event_ordinal.cmp(&a.event_ordinal))
    });

    let mut total_pulls = 0u32;
    let mut excluded_bonus_count = 0u32;
    let mut pity_s = 0u32;
    let mut s_count = 0u32;
    let mut a_count = 0u32;
    let mut b_count = 0u32;
    let mut total_roll_points = 0u64;
    let mut five_star_hits = Vec::new();
    let mut featured_s_count = 0u32;
    let mut off_rate_s_count = 0u32;
    let mut non_guaranteed_wins = 0u32;
    let mut non_guaranteed_losses = 0u32;
    let mut guaranteed_next = false;

    for rec in &ordered {
        if let Some(pts) = rec.roll_points {
            total_roll_points += u64::from(pts);
        }

        if !rec.counts_as_pull {
            excluded_bonus_count += 1;
            continue;
        }

        total_pulls += 1;
        pity_s += 1;

        match rec.rarity {
            Rarity::S => {
                // On Monopoly character boards, only S characters reset character pity;
                // other S items (e.g. cosmetics) still count in S breakdown if present.
                let resets_pity = match pool_group {
                    PoolGroup::LimitedCharacter | PoolGroup::StandardCharacter => {
                        matches!(
                            rec.category,
                            ItemCategory::Character | ItemCategory::Unknown
                        )
                    }
                    PoolGroup::ArcResearch | PoolGroup::MysteryBox => true,
                };

                s_count += 1;
                if resets_pity {
                    let is_rate_up = match pool_group {
                        PoolGroup::LimitedCharacter => Some(true),
                        PoolGroup::ArcResearch if !featured_item_ids.is_empty() => {
                            let is_up = featured_item_ids.contains(&rec.item_id);
                            if is_up {
                                featured_s_count += 1;
                                if !guaranteed_next {
                                    non_guaranteed_wins += 1;
                                }
                                guaranteed_next = false;
                            } else {
                                off_rate_s_count += 1;
                                non_guaranteed_losses += 1;
                                guaranteed_next = true;
                            }
                            Some(is_up)
                        }
                        _ => None,
                    };

                    five_star_hits.push(FiveStarHit {
                        record_id: rec.record_id.clone(),
                        item_id: rec.item_id.clone(),
                        raw_name: rec.raw_name.clone(),
                        category: rec.category,
                        obtained_at: rec.obtained_at.clone(),
                        banner_id: rec.banner_id.clone(),
                        pity_used: pity_s,
                        is_rate_up,
                    });
                    pity_s = 0;
                }
            }
            Rarity::A => a_count += 1,
            Rarity::B | Rarity::Unknown => b_count += 1,
        }
    }

    let average_pulls_per_s = if five_star_hits.is_empty() {
        None
    } else {
        let sum: u32 = five_star_hits.iter().map(|h| h.pity_used).sum();
        Some(f64::from(sum) / five_star_hits.len() as f64)
    };

    let featured_win_rate = if non_guaranteed_wins + non_guaranteed_losses > 0 {
        Some(
            f64::from(non_guaranteed_wins) / f64::from(non_guaranteed_wins + non_guaranteed_losses)
                * 100.0,
        )
    } else {
        None
    };

    let next_s_guaranteed_up = if rule.has_guarantee_s {
        Some(guaranteed_next)
    } else {
        None
    };

    let earliest_time = ordered.first().map(|r| r.obtained_at.clone());
    let latest_time = ordered.last().map(|r| r.obtained_at.clone());

    // Return five_star_hits newest-first for UI display convenience.
    five_star_hits.reverse();

    PoolStats {
        pool_group,
        rule,
        total_records: records.len() as u32,
        total_pulls,
        excluded_bonus_count,
        current_pity_s: pity_s,
        s_count,
        a_count,
        b_count,
        average_pulls_per_s,
        total_roll_points,
        five_star_hits,
        featured_s_count,
        off_rate_s_count,
        featured_win_rate,
        next_s_guaranteed_up,
        earliest_time,
        latest_time,
    }
}

pub fn compute_overview(
    doc: &GachaDocument,
    featured_arc_ids: &HashSet<String>,
) -> ProfileOverview {
    let mut pools = BTreeMap::new();
    let mut total_pulls = 0u32;
    let mut total_s_count = 0u32;
    let empty_set = HashSet::new();

    for pg in PoolGroup::ALL {
        let recs = doc.pools.get(&pg).map(Vec::as_slice).unwrap_or(&[]);
        let featured = if pg == PoolGroup::ArcResearch {
            featured_arc_ids
        } else {
            &empty_set
        };
        let stats = compute_pool_stats(pg, recs, featured);
        total_pulls += stats.total_pulls;
        total_s_count += stats.s_count;
        pools.insert(pg, stats);
    }

    ProfileOverview {
        total_pulls,
        total_s_count,
        pools,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::merge_pool_records;
    use crate::model::{RecordSource, RollType, SourceMethod};

    #[allow(clippy::too_many_arguments)]
    fn sample_rec(
        pool: PoolGroup,
        ts: &str,
        ord: u32,
        item_id: &str,
        cat: ItemCategory,
        rarity: Rarity,
        roll_type: RollType,
        pts: Option<u8>,
    ) -> GachaRecord {
        GachaRecord {
            record_id: String::new(),
            pool_group: pool,
            banner_id: None,
            occurrence_id: None,
            obtained_at: ts.to_string(),
            event_ordinal: ord,
            item_id: item_id.to_string(),
            raw_name: item_id.to_string(),
            category: cat,
            rarity,
            quantity: 1,
            roll_type,
            roll_points: pts,
            counts_as_pull: roll_type.counts_as_pull(),
            source: RecordSource {
                method: SourceMethod::Manual,
                locale: Some("zh-Hans".to_string()),
                confidence: Some(1.0),
                reviewed: true,
            },
        }
    }

    #[test]
    fn monopoly_excludes_points_gift_and_slumberland_from_pity() {
        let records = vec![
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                0,
                "1010",
                ItemCategory::Character,
                Rarity::S,
                RollType::Dice,
                Some(4),
            ),
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                1,
                "DiceNormal",
                ItemCategory::Item,
                Rarity::B,
                RollType::PointsGift,
                None,
            ),
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                2,
                "DiceNormal",
                ItemCategory::Item,
                Rarity::B,
                RollType::Slumberland,
                None,
            ),
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                3,
                "1033",
                ItemCategory::Character,
                Rarity::A,
                RollType::Dice,
                Some(3),
            ),
        ];
        let stats = compute_pool_stats(PoolGroup::LimitedCharacter, &records, &HashSet::new());
        assert_eq!(stats.total_records, 4);
        assert_eq!(stats.total_pulls, 2);
        assert_eq!(stats.excluded_bonus_count, 2);
        assert_eq!(stats.current_pity_s, 0);
        assert_eq!(stats.total_roll_points, 7);
        assert_eq!(stats.five_star_hits.len(), 1);
        assert_eq!(stats.five_star_hits[0].pity_used, 2);
        assert_eq!(stats.five_star_hits[0].is_rate_up, Some(true));
    }

    #[test]
    fn arc_research_tracks_25_75_and_guarantee() {
        let featured: HashSet<String> = ["fork_TigerTally".to_string()].into_iter().collect();
        let records = vec![
            sample_rec(
                PoolGroup::ArcResearch,
                "2026-05-02 12:00:00",
                0,
                "fork_TigerTally",
                ItemCategory::Arc,
                Rarity::S,
                RollType::ArcPull,
                None,
            ),
            sample_rec(
                PoolGroup::ArcResearch,
                "2026-05-01 12:00:00",
                0,
                "fork_standard_s",
                ItemCategory::Arc,
                Rarity::S,
                RollType::ArcPull,
                None,
            ),
        ];
        let stats = compute_pool_stats(PoolGroup::ArcResearch, &records, &featured);
        assert_eq!(stats.featured_s_count, 1);
        assert_eq!(stats.off_rate_s_count, 1);
        // First hit lost 25/75 -> second hit was guaranteed, so non-guaranteed win rate is 0%.
        assert_eq!(stats.featured_win_rate, Some(0.0));
        assert_eq!(stats.next_s_guaranteed_up, Some(false));
    }

    #[test]
    fn incremental_merge_preserves_old_records_and_deduplicates_overlap() {
        let old = vec![
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                0,
                "1033",
                ItemCategory::Character,
                Rarity::A,
                RollType::Dice,
                Some(2),
            ),
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2025-10-01 08:00:00",
                0,
                "1010",
                ItemCategory::Character,
                Rarity::S,
                RollType::Dice,
                Some(6),
            ),
        ];
        let incoming = vec![
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-06-01 10:00:00",
                0,
                "1004",
                ItemCategory::Character,
                Rarity::S,
                RollType::Dice,
                Some(5),
            ),
            sample_rec(
                PoolGroup::LimitedCharacter,
                "2026-05-01 10:00:00",
                0,
                "1033",
                ItemCategory::Character,
                Rarity::A,
                RollType::Dice,
                Some(2),
            ),
        ];
        let (merged, report) = merge_pool_records(&old, &incoming);
        assert_eq!(report.added_count, 1);
        assert_eq!(report.duplicate_count, 1);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].obtained_at, "2026-06-01 10:00:00");
        assert_eq!(merged[2].obtained_at, "2025-10-01 08:00:00");
    }
}

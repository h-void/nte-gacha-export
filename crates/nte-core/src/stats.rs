use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{GachaDocument, GachaRecord, ItemCategory, PoolGroup, Rarity};
use crate::rules::{GachaRule, rule_for_pool};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannerOccurrenceInfo {
    pub occurrence_id: String,
    pub source_id: String,
    pub pool_group: PoolGroup,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_until: Option<String>,
    pub version: String,
    /// 1 = debut, 2+ = rerun #N
    pub run_number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured_item_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PityBucket {
    pub label: String,
    pub min: u32,
    pub max: u32,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannerSegmentBannerRef {
    pub occurrence_id: String,
    pub source_id: String,
    pub run_number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured_item_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BannerSegmentStats {
    pub segment_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_until: Option<String>,
    pub is_monthly_fallback: bool,
    pub banners: Vec<BannerSegmentBannerRef>,
    pub total_records: u32,
    pub total_pulls: u32,
    pub excluded_bonus_count: u32,
    pub s_count: u32,
    pub a_count: u32,
    pub b_count: u32,
    pub total_roll_points: u64,
    pub average_pulls_per_s: Option<f64>,
    pub featured_s_count: u32,
    pub off_rate_s_count: u32,
    pub five_star_hits: Vec<FiveStarHit>,
    pub earliest_time: Option<String>,
    pub latest_time: Option<String>,
}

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
    pub pity_distribution: Vec<PityBucket>,
    pub banner_segments: Vec<BannerSegmentStats>,
    pub monthly_segments: Vec<BannerSegmentStats>,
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

pub fn build_pity_distribution(hard_pity: u32, hits: &[FiveStarHit]) -> Vec<PityBucket> {
    let cap = hard_pity.max(1);
    let step = if cap <= 20 {
        5
    } else if cap <= 60 {
        10
    } else {
        15
    };
    let mut buckets = Vec::new();
    let mut start = 1u32;
    while start <= cap {
        let end = (start + step - 1).min(cap);
        buckets.push(PityBucket {
            label: format!("{start}-{end}"),
            min: start,
            max: end,
            count: 0,
        });
        start += step;
    }
    for hit in hits {
        let clamped = hit.pity_used.clamp(1, cap);
        let idx = ((clamped - 1) / step) as usize;
        if let Some(bucket) = buckets.get_mut(idx) {
            bucket.count += 1;
        }
    }
    buckets
}

fn month_key(ts: &str) -> String {
    if ts.len() >= 7 {
        ts[..7].to_string()
    } else if ts.is_empty() {
        "unknown".to_string()
    } else {
        ts.to_string()
    }
}

fn is_generic_banner_id(banner_id: &str) -> bool {
    matches!(
        banner_id,
        "CardPool_Character"
            | "CardPool_NewRole"
            | "Lottery_LimitedCharacter"
            | "Lottery_Permanent"
            | "Gashapon_MysteryBox"
    )
}

fn time_in_window(ts: &str, from: Option<&str>, until: Option<&str>) -> bool {
    let Some(start) = from else {
        return false;
    };
    if ts < start {
        return false;
    }
    if let Some(end) = until {
        ts < end
    } else {
        true
    }
}

struct SegmentKey {
    segment_id: String,
    version: Option<String>,
    active_from: Option<String>,
    active_until: Option<String>,
    is_monthly_fallback: bool,
    banners: Vec<BannerSegmentBannerRef>,
}

fn to_banner_ref(occ: &BannerOccurrenceInfo) -> BannerSegmentBannerRef {
    BannerSegmentBannerRef {
        occurrence_id: occ.occurrence_id.clone(),
        source_id: occ.source_id.clone(),
        run_number: occ.run_number,
        banner_key: occ.banner_key.clone(),
        featured_item_id: occ.featured_item_id.clone(),
    }
}

fn resolve_banner_segment_key(
    pool_group: PoolGroup,
    rec: &GachaRecord,
    pool_occurrences: &[&BannerOccurrenceInfo],
) -> SegmentKey {
    let ts = rec.obtained_at.as_str();

    // 1. Exact occurrence_id match if recorded on the row.
    if let Some(occ_id) = rec.occurrence_id.as_deref()
        && let Some(matched) = pool_occurrences
            .iter()
            .copied()
            .find(|o| o.occurrence_id.eq_ignore_ascii_case(occ_id))
    {
        return SegmentKey {
            segment_id: matched.occurrence_id.clone(),
            version: Some(matched.version.clone()),
            active_from: matched.active_from.clone(),
            active_until: matched.active_until.clone(),
            is_monthly_fallback: false,
            banners: vec![to_banner_ref(matched)],
        };
    }

    // 2. Specific banner_id matching an occurrence's source_id (e.g. ForkLottery_AnHunQu, Lottery_Nanali).
    if let Some(bid) = rec.banner_id.as_deref().filter(|b| !b.is_empty())
        && !is_generic_banner_id(bid)
    {
        let matching_source: Vec<&BannerOccurrenceInfo> = pool_occurrences
            .iter()
            .copied()
            .filter(|o| o.source_id.eq_ignore_ascii_case(bid))
            .collect();

        if !matching_source.is_empty() {
            let best = matching_source
                .iter()
                .copied()
                .find(|o| time_in_window(ts, o.active_from.as_deref(), o.active_until.as_deref()))
                .or_else(|| {
                    matching_source
                        .iter()
                        .copied()
                        .filter(|o| o.active_from.as_deref().is_some_and(|start| ts >= start))
                        .max_by(|a, b| a.active_from.cmp(&b.active_from))
                })
                .unwrap_or(matching_source[0]);

            return SegmentKey {
                segment_id: best.occurrence_id.clone(),
                version: Some(best.version.clone()),
                active_from: best.active_from.clone(),
                active_until: best.active_until.clone(),
                is_monthly_fallback: false,
                banners: vec![to_banner_ref(best)],
            };
        }

        // Unscheduled specific banner (e.g., MangHe_005 or a future ForkLottery_* not yet in dict-pack).
        return SegmentKey {
            segment_id: format!("banner:{bid}"),
            version: None,
            active_from: None,
            active_until: None,
            is_monthly_fallback: false,
            banners: vec![BannerSegmentBannerRef {
                occurrence_id: bid.to_string(),
                source_id: bid.to_string(),
                run_number: 1,
                banner_key: Some(bid.to_string()),
                featured_item_id: None,
            }],
        };
    }

    // 3. Time-window matching for limited pools whose records carry generic pool IDs (e.g. CardPool_Character).
    if matches!(
        pool_group,
        PoolGroup::LimitedCharacter | PoolGroup::ArcResearch
    ) {
        let active: Vec<&BannerOccurrenceInfo> = pool_occurrences
            .iter()
            .copied()
            .filter(|o| time_in_window(ts, o.active_from.as_deref(), o.active_until.as_deref()))
            .collect();

        if !active.is_empty() {
            // When consecutive banners have a brief overlap, prefer the latest-started active phase
            // and keep all simultaneous dual-banner occurrences sharing that exact start window together.
            let latest_start = active
                .iter()
                .filter_map(|o| o.active_from.as_deref())
                .max()
                .unwrap_or("");
            let phase_banners: Vec<&BannerOccurrenceInfo> = active
                .into_iter()
                .filter(|o| o.active_from.as_deref() == Some(latest_start))
                .collect();

            if let Some(first) = phase_banners.first() {
                let ids: Vec<&str> = phase_banners
                    .iter()
                    .map(|o| o.occurrence_id.as_str())
                    .collect();
                let segment_id = if ids.len() == 1 {
                    ids[0].to_string()
                } else {
                    format!("phase:{}:{}", first.version, latest_start)
                };
                return SegmentKey {
                    segment_id,
                    version: Some(first.version.clone()),
                    active_from: first.active_from.clone(),
                    active_until: phase_banners
                        .iter()
                        .filter_map(|o| o.active_until.clone())
                        .max(),
                    is_monthly_fallback: false,
                    banners: phase_banners.into_iter().map(to_banner_ref).collect(),
                };
            }
        }
    }

    // 4. Graceful monthly fallback for Standard Board, Mystery Box, or out-of-schedule pulls.
    let m = month_key(ts);
    SegmentKey {
        segment_id: format!("month:{m}"),
        version: None,
        active_from: None,
        active_until: None,
        is_monthly_fallback: true,
        banners: Vec::new(),
    }
}

struct SegmentAccum {
    segment_id: String,
    version: Option<String>,
    active_from: Option<String>,
    active_until: Option<String>,
    is_monthly_fallback: bool,
    banners: Vec<BannerSegmentBannerRef>,
    total_records: u32,
    total_pulls: u32,
    excluded_bonus_count: u32,
    s_count: u32,
    a_count: u32,
    b_count: u32,
    total_roll_points: u64,
    featured_s_count: u32,
    off_rate_s_count: u32,
    five_star_hits: Vec<FiveStarHit>,
    earliest_time: Option<String>,
    latest_time: Option<String>,
}

impl SegmentAccum {
    fn from_key(key: SegmentKey) -> Self {
        Self {
            segment_id: key.segment_id,
            version: key.version,
            active_from: key.active_from,
            active_until: key.active_until,
            is_monthly_fallback: key.is_monthly_fallback,
            banners: key.banners,
            total_records: 0,
            total_pulls: 0,
            excluded_bonus_count: 0,
            s_count: 0,
            a_count: 0,
            b_count: 0,
            total_roll_points: 0,
            featured_s_count: 0,
            off_rate_s_count: 0,
            five_star_hits: Vec::new(),
            earliest_time: None,
            latest_time: None,
        }
    }

    fn record_row(&mut self, rec: &GachaRecord, hit: Option<&FiveStarHit>) {
        self.total_records += 1;
        if let Some(pts) = rec.roll_points {
            self.total_roll_points += u64::from(pts);
        }
        if self.earliest_time.is_none() {
            self.earliest_time = Some(rec.obtained_at.clone());
        }
        self.latest_time = Some(rec.obtained_at.clone());

        if !rec.counts_as_pull {
            self.excluded_bonus_count += 1;
            return;
        }
        self.total_pulls += 1;
        match rec.rarity {
            Rarity::S => self.s_count += 1,
            Rarity::A => self.a_count += 1,
            Rarity::B | Rarity::Unknown => self.b_count += 1,
        }
        if let Some(h) = hit {
            if h.is_rate_up == Some(true) {
                self.featured_s_count += 1;
            } else if h.is_rate_up == Some(false) {
                self.off_rate_s_count += 1;
            }
            self.five_star_hits.push(h.clone());
        }
    }

    fn finish(mut self) -> BannerSegmentStats {
        let average_pulls_per_s = if self.five_star_hits.is_empty() {
            None
        } else {
            let sum: u32 = self.five_star_hits.iter().map(|h| h.pity_used).sum();
            Some(f64::from(sum) / self.five_star_hits.len() as f64)
        };
        self.five_star_hits.reverse();
        BannerSegmentStats {
            segment_id: self.segment_id,
            version: self.version,
            active_from: self.active_from,
            active_until: self.active_until,
            is_monthly_fallback: self.is_monthly_fallback,
            banners: self.banners,
            total_records: self.total_records,
            total_pulls: self.total_pulls,
            excluded_bonus_count: self.excluded_bonus_count,
            s_count: self.s_count,
            a_count: self.a_count,
            b_count: self.b_count,
            total_roll_points: self.total_roll_points,
            average_pulls_per_s,
            featured_s_count: self.featured_s_count,
            off_rate_s_count: self.off_rate_s_count,
            five_star_hits: self.five_star_hits,
            earliest_time: self.earliest_time,
            latest_time: self.latest_time,
        }
    }
}

/// Computes NTE-accurate statistics for a pool without banner occurrence metadata.
pub fn compute_pool_stats(
    pool_group: PoolGroup,
    records: &[GachaRecord],
    featured_item_ids: &HashSet<String>,
) -> PoolStats {
    compute_pool_stats_with_occurrences(pool_group, records, featured_item_ids, &[])
}

/// Computes NTE-accurate statistics for a pool including banner/rerun phase and monthly segmentation.
///
/// `records` may be supplied newest-first (display order) or oldest-first;
/// internally sorted chronologically oldest-first for exact cross-phase pity tracking.
pub fn compute_pool_stats_with_occurrences(
    pool_group: PoolGroup,
    records: &[GachaRecord],
    featured_item_ids: &HashSet<String>,
    occurrences: &[BannerOccurrenceInfo],
) -> PoolStats {
    compute_pool_stats_with_rule_and_occurrences(
        pool_group,
        records,
        featured_item_ids,
        rule_for_pool(pool_group),
        occurrences,
    )
}

/// Computes NTE-accurate statistics for a pool using an explicit `GachaRule` (e.g. from hot-updated
/// `dict-pack/core.json`) along with banner/rerun phase and monthly segmentation.
pub fn compute_pool_stats_with_rule_and_occurrences(
    pool_group: PoolGroup,
    records: &[GachaRecord],
    featured_item_ids: &HashSet<String>,
    rule: GachaRule,
    occurrences: &[BannerOccurrenceInfo],
) -> PoolStats {
    let pool_occurrences: Vec<&BannerOccurrenceInfo> = occurrences
        .iter()
        .filter(|o| o.pool_group == pool_group)
        .collect();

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

    let mut banner_accums: BTreeMap<String, SegmentAccum> = BTreeMap::new();
    let mut month_accums: BTreeMap<String, SegmentAccum> = BTreeMap::new();

    for rec in &ordered {
        if let Some(pts) = rec.roll_points {
            total_roll_points += u64::from(pts);
        }

        let mut row_hit: Option<FiveStarHit> = None;

        if !rec.counts_as_pull {
            excluded_bonus_count += 1;
        } else {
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

                        let hit = FiveStarHit {
                            record_id: rec.record_id.clone(),
                            item_id: rec.item_id.clone(),
                            raw_name: rec.raw_name.clone(),
                            category: rec.category,
                            obtained_at: rec.obtained_at.clone(),
                            banner_id: rec.banner_id.clone(),
                            pity_used: pity_s,
                            is_rate_up,
                        };
                        five_star_hits.push(hit.clone());
                        row_hit = Some(hit);
                        pity_s = 0;
                    }
                }
                Rarity::A => a_count += 1,
                Rarity::B | Rarity::Unknown => b_count += 1,
            }
        }

        // Accumulate into banner/rerun phase segment (preserving cross-phase pity_used on row_hit).
        let banner_key = resolve_banner_segment_key(pool_group, rec, &pool_occurrences);
        banner_accums
            .entry(banner_key.segment_id.clone())
            .or_insert_with(|| SegmentAccum::from_key(banner_key))
            .record_row(rec, row_hit.as_ref());

        // Accumulate into monthly segment.
        let m = month_key(&rec.obtained_at);
        let m_id = format!("month:{m}");
        month_accums
            .entry(m_id.clone())
            .or_insert_with(|| {
                SegmentAccum::from_key(SegmentKey {
                    segment_id: m_id,
                    version: None,
                    active_from: None,
                    active_until: None,
                    is_monthly_fallback: true,
                    banners: Vec::new(),
                })
            })
            .record_row(rec, row_hit.as_ref());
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

    let pity_distribution = build_pity_distribution(rule.hard_pity_s, &five_star_hits);

    // Return five_star_hits newest-first for UI display convenience.
    five_star_hits.reverse();

    let mut banner_segments: Vec<BannerSegmentStats> = banner_accums
        .into_values()
        .map(SegmentAccum::finish)
        .collect();
    banner_segments.sort_by(|a, b| {
        b.latest_time
            .cmp(&a.latest_time)
            .then_with(|| b.active_from.cmp(&a.active_from))
            .then_with(|| a.segment_id.cmp(&b.segment_id))
    });

    let mut monthly_segments: Vec<BannerSegmentStats> = month_accums
        .into_values()
        .map(SegmentAccum::finish)
        .collect();
    monthly_segments.sort_by(|a, b| b.segment_id.cmp(&a.segment_id));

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
        pity_distribution,
        banner_segments,
        monthly_segments,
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
    compute_overview_with_occurrences(doc, featured_arc_ids, &[])
}

pub fn compute_overview_with_occurrences(
    doc: &GachaDocument,
    featured_arc_ids: &HashSet<String>,
    occurrences: &[BannerOccurrenceInfo],
) -> ProfileOverview {
    let empty_rules = BTreeMap::new();
    compute_overview_with_rules_and_occurrences(doc, featured_arc_ids, &empty_rules, occurrences)
}

pub fn compute_overview_with_rules_and_occurrences(
    doc: &GachaDocument,
    featured_arc_ids: &HashSet<String>,
    rules_by_pool: &BTreeMap<PoolGroup, GachaRule>,
    occurrences: &[BannerOccurrenceInfo],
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
        let rule = rules_by_pool
            .get(&pg)
            .cloned()
            .unwrap_or_else(|| rule_for_pool(pg));
        let stats =
            compute_pool_stats_with_rule_and_occurrences(pg, recs, featured, rule, occurrences);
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
        assert_eq!(stats.pity_distribution[0].count, 1);
        assert_eq!(stats.monthly_segments.len(), 1);
        assert_eq!(stats.monthly_segments[0].segment_id, "month:2026-05");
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
    fn banner_segments_preserve_carried_pity_and_handle_dual_banners_and_reruns() {
        let occurrences = vec![
            BannerOccurrenceInfo {
                occurrence_id: "Lottery_Nanali@2026-04".to_string(),
                source_id: "Lottery_Nanali".to_string(),
                pool_group: PoolGroup::LimitedCharacter,
                active_from: Some("2026-04-23 06:00:00".to_string()),
                active_until: Some("2026-05-20 06:00:00".to_string()),
                version: "1.0".to_string(),
                run_number: 1,
                banner_key: Some("Lottery_Kachimingcheng_nanali".to_string()),
                featured_item_id: Some("1010".to_string()),
            },
            BannerOccurrenceInfo {
                occurrence_id: "Lottery_Canhong@2026-08".to_string(),
                source_id: "Lottery_Canhong".to_string(),
                pool_group: PoolGroup::LimitedCharacter,
                active_from: Some("2026-08-13 06:00:00".to_string()),
                active_until: Some("2026-09-09 06:00:00".to_string()),
                version: "1.3".to_string(),
                run_number: 1,
                banner_key: Some("Lottery_Kachimingcheng_canhong".to_string()),
                featured_item_id: Some("1036".to_string()),
            },
            BannerOccurrenceInfo {
                occurrence_id: "Lottery_Nanali@2026-08".to_string(),
                source_id: "Lottery_Nanali".to_string(),
                pool_group: PoolGroup::LimitedCharacter,
                active_from: Some("2026-08-13 06:00:00".to_string()),
                active_until: Some("2026-09-09 06:00:00".to_string()),
                version: "1.3".to_string(),
                run_number: 2,
                banner_key: Some("Lottery_Kachimingcheng_nanali".to_string()),
                featured_item_id: Some("1010".to_string()),
            },
        ];

        // 2 pulls built in v1.0 Nanali, then 1 S-Class hit on pull 1 of v1.3 dual phase -> pity_used must be 3!
        let mut r1 = sample_rec(
            PoolGroup::LimitedCharacter,
            "2026-05-01 10:00:00",
            1,
            "1033",
            ItemCategory::Character,
            Rarity::A,
            RollType::Dice,
            Some(3),
        );
        r1.banner_id = Some("CardPool_Character".to_string());
        let mut r2 = sample_rec(
            PoolGroup::LimitedCharacter,
            "2026-05-01 10:00:00",
            0,
            "1033",
            ItemCategory::Character,
            Rarity::B,
            RollType::Dice,
            Some(2),
        );
        r2.banner_id = Some("CardPool_Character".to_string());
        let mut r3 = sample_rec(
            PoolGroup::LimitedCharacter,
            "2026-08-20 10:00:00",
            0,
            "1036",
            ItemCategory::Character,
            Rarity::S,
            RollType::Dice,
            Some(6),
        );
        r3.banner_id = Some("CardPool_Character".to_string());

        let stats = compute_pool_stats_with_occurrences(
            PoolGroup::LimitedCharacter,
            &[r3, r2, r1],
            &HashSet::new(),
            &occurrences,
        );

        assert_eq!(stats.banner_segments.len(), 2);
        // Newest first: v1.3 dual phase
        let seg_v13 = &stats.banner_segments[0];
        assert_eq!(seg_v13.version.as_deref(), Some("1.3"));
        assert_eq!(seg_v13.banners.len(), 2);
        assert_eq!(seg_v13.banners[0].run_number, 1);
        assert_eq!(seg_v13.banners[1].run_number, 2);
        assert_eq!(seg_v13.total_pulls, 1);
        assert_eq!(seg_v13.five_star_hits.len(), 1);
        // Carried pity across phases: 2 from v1.0 + 1 in v1.3 = 3!
        assert_eq!(seg_v13.five_star_hits[0].pity_used, 3);

        // Older: v1.0 Nanali debut
        let seg_v10 = &stats.banner_segments[1];
        assert_eq!(seg_v10.segment_id, "Lottery_Nanali@2026-04");
        assert_eq!(seg_v10.total_pulls, 2);
        assert_eq!(seg_v10.s_count, 0);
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

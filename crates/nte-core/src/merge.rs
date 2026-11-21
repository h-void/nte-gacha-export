use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::GachaRecord;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeReport {
    pub existing_count: usize,
    pub incoming_count: usize,
    pub added_count: usize,
    pub duplicate_count: usize,
    pub total_after_merge: usize,
}

/// Computes a deterministic 32-hex-char semantic record ID.
///
/// Includes same-timestamp occurrence index so identical items inside a single
/// 10-pull receive distinct stable IDs without relying on unstable page numbers.
pub fn compute_record_id(record: &GachaRecord, semantic_occurrence: u32) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"nte_rec_v1|");
    hasher.update(record.pool_group.as_str().as_bytes());
    hasher.update(b"|");
    hasher.update(record.obtained_at.as_bytes());
    hasher.update(b"|");
    hasher.update(record.item_id.as_bytes());
    hasher.update(b"|");
    hasher.update(record.quantity.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(format!("{:?}", record.roll_type).as_bytes());
    hasher.update(b"|");
    hasher.update(
        record
            .roll_points
            .map(|p| p.to_string())
            .unwrap_or_default()
            .as_bytes(),
    );
    hasher.update(b"|");
    hasher.update(semantic_occurrence.to_string().as_bytes());
    let digest = hasher.finalize();
    hex::encode(&digest[..16])
}

fn semantic_signature(record: &GachaRecord) -> String {
    format!(
        "{}|{}|{}|{}|{:?}|{}",
        record.pool_group.as_str(),
        record.obtained_at,
        record.item_id,
        record.quantity,
        record.roll_type,
        record
            .roll_points
            .map(|p| p.to_string())
            .unwrap_or_default()
    )
}

/// Assigns deterministic `record_id`s across a slice sorted newest-first or oldest-first.
pub fn assign_record_ids(records: &mut [GachaRecord]) {
    let mut counts: HashMap<String, u32> = HashMap::new();
    for rec in records.iter_mut() {
        let sig = semantic_signature(rec);
        let occ = counts.entry(sig).or_insert(0);
        rec.record_id = compute_record_id(rec, *occ);
        *occ += 1;
    }
}

/// Incrementally merges incoming records for a single pool into existing history.
///
/// Guarantees:
/// - Existing records older than the incoming window (e.g., >180 days aged out in-game)
///   are strictly preserved.
/// - Same-second event groups merge by semantic multiset while keeping newer items first
///   and preserving `event_ordinal` ordering.
pub fn merge_pool_records(
    existing: &[GachaRecord],
    incoming: &[GachaRecord],
) -> (Vec<GachaRecord>, MergeReport) {
    let mut groups: BTreeMap<String, Vec<GachaRecord>> = BTreeMap::new();

    for rec in existing {
        groups
            .entry(rec.obtained_at.clone())
            .or_default()
            .push(rec.clone());
    }

    let mut added_count = 0usize;
    let mut duplicate_count = 0usize;

    // Group incoming by timestamp first to count per-signature multiplicity accurately.
    let mut incoming_groups: BTreeMap<String, Vec<GachaRecord>> = BTreeMap::new();
    for rec in incoming {
        incoming_groups
            .entry(rec.obtained_at.clone())
            .or_default()
            .push(rec.clone());
    }

    for (ts, inc_rows) in incoming_groups {
        let target = groups.entry(ts).or_default();
        if target.is_empty() {
            added_count += inc_rows.len();
            target.extend(inc_rows);
            continue;
        }

        // Count existing multiplicities per semantic signature in this second.
        let mut existing_sig_counts: HashMap<String, usize> = HashMap::new();
        for row in target.iter() {
            *existing_sig_counts
                .entry(semantic_signature(row))
                .or_insert(0) += 1;
        }

        let mut seen_incoming_counts: HashMap<String, usize> = HashMap::new();
        for row in inc_rows {
            let sig = semantic_signature(&row);
            let seen = seen_incoming_counts.entry(sig.clone()).or_insert(0);
            *seen += 1;
            let already = existing_sig_counts.get(&sig).copied().unwrap_or(0);
            if *seen <= already {
                duplicate_count += 1;
            } else {
                target.push(row);
                added_count += 1;
            }
        }
    }

    // Flatten newest-timestamp-first, preserving `event_ordinal` inside each second.
    let mut merged: Vec<GachaRecord> = Vec::with_capacity(existing.len() + added_count);
    for (_, mut rows) in groups.into_iter().rev() {
        rows.sort_by_key(|r| r.event_ordinal);
        for (idx, row) in rows.iter_mut().enumerate() {
            row.event_ordinal = idx as u32;
        }
        merged.extend(rows);
    }

    assign_record_ids(&mut merged);

    let report = MergeReport {
        existing_count: existing.len(),
        incoming_count: incoming.len(),
        added_count,
        duplicate_count,
        total_after_merge: merged.len(),
    };
    (merged, report)
}

/// Backfills canonical `item_id`, `category`, `rarity`, and fallback `raw_name` for stored
/// records that were originally imported before a new character/item existed in `dict-pack`.
///
/// Preserves `record_id`, `obtained_at`, `event_ordinal`, `roll_type`, and `counts_as_pull`.
/// Returns the number of records modified.
pub fn backfill_document_metadata<F>(doc: &mut crate::model::GachaDocument, resolver: F) -> usize
where
    F: Fn(
        &str,
    ) -> Option<(
        String,
        crate::model::ItemCategory,
        crate::model::Rarity,
        String,
    )>,
{
    use crate::model::{ItemCategory, Rarity};

    let mut updated = 0usize;
    for records in doc.pools.values_mut() {
        for rec in records.iter_mut() {
            let Some((canonical_id, cat, rar, display_fallback)) = resolver(&rec.item_id) else {
                continue;
            };
            let mut changed = false;
            if rec.item_id != canonical_id {
                rec.item_id = canonical_id;
                changed = true;
            }
            if rec.category == ItemCategory::Unknown && cat != ItemCategory::Unknown {
                rec.category = cat;
                changed = true;
            }
            if rec.rarity == Rarity::Unknown && rar != Rarity::Unknown {
                rec.rarity = rar;
                changed = true;
            }
            if (rec.raw_name.is_empty() || rec.raw_name.eq_ignore_ascii_case(&rec.item_id))
                && !display_fallback.is_empty()
                && rec.raw_name != display_fallback
            {
                rec.raw_name = display_fallback;
                changed = true;
            }
            if changed {
                updated += 1;
            }
        }
    }
    updated
}

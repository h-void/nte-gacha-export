use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::path::Path;

use nte_core::{
    GachaRecord, ItemCategory, PoolGroup, Rarity, RecordSource, RollType, SourceMethod,
};
use nte_dict::DictPack;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::container::{CaptureFormat, ContainerError, parse_capture_bytes};
use crate::wire::{
    compute_compatible_uid, is_valid_reward_id, read_ue_fstring, scaled_ticks_to_datetime,
    shift_lsb_bits,
};

#[derive(Debug, Error)]
pub enum PcapError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("capture container error: {0}")]
    Container(#[from] ContainerError),
}

/// Privacy-safe decode summary returned to the UI (never contains raw packets, IPs, or tokens).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PcapDecodeResult {
    pub capture_format: CaptureFormat,
    pub total_packets: usize,
    pub udp_datagrams: usize,
    pub tcp_segments: usize,
    pub reassembled_ipv4_fragments: usize,
    pub warnings: Vec<String>,
    pub uid_hint: Option<String>,
    pub region_hint: Option<String>,
    pub pools: BTreeMap<PoolGroup, Vec<GachaRecord>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingRequest {
    pool: PoolGroup,
    page: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawDecodedRow {
    pool_hint: Option<PoolGroup>,
    timestamp_ticks: u64,
    obtained_at: String,
    reward_id: String,
    quantity: u32,
    roll_type: RollType,
    roll_points: Option<u8>,
    dict_verified: bool,
}

#[derive(Debug, Clone)]
struct DecodedPage {
    page_number: Option<u32>,
    rows: Vec<RawDecodedRow>,
}

const STRUCT_MONOPOLY: &[u8] = b"FMonopolyLotteryRecordData";
const STRUCT_FORK: &[u8] = b"FForkLotteryRecordData";
const STRUCT_GASHAPON: &[u8] = b"FGashaponLotteryRecordData";

/// Reads and decodes an offline `.pcap` or `.pcapng` capture file from disk.
pub fn decode_capture_file(path: &Path, dict: &DictPack) -> Result<PcapDecodeResult, PcapError> {
    let bytes = std::fs::read(path)?;
    decode_capture_bytes(&bytes, dict)
}

/// Decodes an offline `.pcap` or `.pcapng` capture buffer into normalized NTE `GachaRecord`s.
pub fn decode_capture_bytes(bytes: &[u8], dict: &DictPack) -> Result<PcapDecodeResult, PcapError> {
    let capture = parse_capture_bytes(bytes)?;
    let mut warnings: Vec<String> = Vec::new();

    // Pending client->server history page requests keyed by (client, server).
    let mut pending_requests: HashMap<(SocketAddr, SocketAddr), VecDeque<PendingRequest>> =
        HashMap::new();
    // Remember last active pool per (client, server) flow when responses arrive pipelined.
    let mut last_flow_pool: HashMap<(SocketAddr, SocketAddr), PoolGroup> = HashMap::new();
    let mut pages_by_pool: BTreeMap<PoolGroup, Vec<DecodedPage>> = BTreeMap::new();

    for dgram in &capture.udp_datagrams {
        // 1. Check whether this datagram is an outbound client history request.
        if let Some(req) = classify_history_request(&dgram.payload) {
            let flow = (dgram.src, dgram.dst);
            pending_requests.entry(flow).or_default().push_back(req);
            last_flow_pool.insert(flow, req.pool);
            continue;
        }

        // 2. Otherwise inspect as a potential server response (reverse flow = client, server).
        let rev_flow = (dgram.dst, dgram.src);
        let hinted_req = pending_requests
            .get(&rev_flow)
            .and_then(|q| q.front().copied());
        let fallback_pool = hinted_req
            .map(|r| r.pool)
            .or_else(|| last_flow_pool.get(&rev_flow).copied());

        let decoded_rows = decode_udp_response_payload(&dgram.payload, fallback_pool, dict);
        if decoded_rows.is_empty() {
            continue;
        }

        // Consume one matching queued request if present.
        let consumed = pending_requests
            .get_mut(&rev_flow)
            .and_then(|q| q.pop_front());
        let resolved_pool = decoded_rows
            .first()
            .and_then(|r| r.pool_hint)
            .or_else(|| consumed.map(|r| r.pool))
            .or(fallback_pool)
            .unwrap_or_else(|| infer_pool_from_rows(&decoded_rows, dict));

        pages_by_pool
            .entry(resolved_pool)
            .or_default()
            .push(DecodedPage {
                page_number: consumed.map(|r| r.page),
                rows: decoded_rows,
            });
    }

    let mut pools: BTreeMap<PoolGroup, Vec<GachaRecord>> = BTreeMap::new();
    for (pool_group, raw_pages) in pages_by_pool {
        let anchored_rows = anchor_and_dedupe_pages(pool_group, raw_pages, &mut warnings);
        let finalized = finalize_pool_records(pool_group, anchored_rows, dict);
        if !finalized.is_empty() {
            pools.insert(pool_group, finalized);
        }
    }

    if pools.is_empty() {
        warnings.push("NO_GACHA_HISTORY_PACKETS_FOUND".to_string());
    }

    Ok(PcapDecodeResult {
        capture_format: capture.format,
        total_packets: capture.total_packets,
        udp_datagrams: capture.udp_datagrams.len(),
        tcp_segments: capture.tcp_segments.len(),
        reassembled_ipv4_fragments: capture.reassembled_ipv4_fragments,
        warnings,
        uid_hint: None,
        region_hint: None,
        pools,
    })
}

/// Classifies outbound NTE gacha history page requests per documented protocol constants:
/// - Monopoly: 45+ byte prefix, constant `0x107c` (4220), selector `4` (Standard) / `8` (Limited), cursor `page * 4`
/// - Mystery Box: 54+ byte prefix, constant `0x080c` (2060) at +26, kind `0x083e` (2110) at +35, cursor at +31 (step 2)
/// - Arc Research: 34+ byte prefix, constant `0x080c` (2060), cursor step 2
fn classify_history_request(payload: &[u8]) -> Option<PendingRequest> {
    if payload.len() < 34 {
        return None;
    }

    // Mystery Box: explicit documented offsets (+26 = 0x080c, +31 = cursor, +35 = 0x083e).
    if payload.len() >= 54 {
        let c_kind = read_le_u16(payload, 26);
        let sub_kind = read_le_u16(payload, 35);
        if c_kind == Some(0x080C) && sub_kind == Some(0x083E) {
            let cursor = read_le_u32(payload, 31).unwrap_or(2);
            let page = (cursor / 2).max(1);
            return Some(PendingRequest {
                pool: PoolGroup::MysteryBox,
                page,
            });
        }
    }

    // Monopoly request: constant 0x107c (4220) within prefix, followed by selector 4 or 8 and cursor = page * 4.
    if payload.len() >= 45
        && let Some(pos) = find_le_u16(&payload[..45], 0x107C)
    {
        let tail = &payload[pos + 2..payload.len().min(pos + 20)];
        // Scan small aligned window after opcode for selector (4 or 8) and page cursor.
        for s_off in 0..tail.len().saturating_sub(7) {
            let sel = read_le_u32(tail, s_off).unwrap_or(0);
            let cur = read_le_u32(tail, s_off + 4).unwrap_or(0);
            if matches!(sel, 4 | 8) && cur > 0 && cur.is_multiple_of(4) && cur <= 4000 {
                let pool = if sel == 8 {
                    PoolGroup::LimitedCharacter
                } else {
                    PoolGroup::StandardCharacter
                };
                return Some(PendingRequest {
                    pool,
                    page: cur / 4,
                });
            }
        }
    }

    // Arc Research request: constant 0x080c (2060) within 34-byte prefix, cursor step 2.
    if let Some(pos) = find_le_u16(&payload[..34], 0x080C) {
        let tail = &payload[pos + 2..payload.len().min(pos + 16)];
        for c_off in 0..tail.len().saturating_sub(3) {
            let cur = read_le_u32(tail, c_off).unwrap_or(0);
            if cur >= 2 && cur.is_multiple_of(2) && cur <= 2000 {
                return Some(PendingRequest {
                    pool: PoolGroup::ArcResearch,
                    page: cur / 2,
                });
            }
        }
    }

    None
}

/// Decodes all valid gacha history records from a single inbound UDP payload by testing
/// all 8 LSB bit alignments (`0..=7`) and choosing the alignment with the highest verified yield.
fn decode_udp_response_payload(
    payload: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Vec<RawDecodedRow> {
    if payload.len() < 16 {
        return Vec::new();
    }

    let mut best_rows: Vec<RawDecodedRow> = Vec::new();
    let mut best_score = 0usize;

    for bit_offset in 0u8..8 {
        let aligned = shift_lsb_bits(payload, bit_offset);

        // First try structured UE5 block markers (highest confidence).
        let mut candidate = decode_structured_blocks(&aligned, pool_hint, dict);
        // Fallback to bit-aligned FDateTime + FString record stream scan.
        if candidate.is_empty() {
            candidate = decode_aligned_record_stream(&aligned, pool_hint, dict);
        }

        if candidate.is_empty() {
            continue;
        }
        let verified_count = candidate.iter().filter(|r| r.dict_verified).count();
        let score = verified_count * 10 + candidate.len();
        if score > best_score {
            best_score = score;
            best_rows = candidate;
        }
    }

    best_rows
}

/// Decodes explicit UE5 structured blocks (`FMonopolyLotteryRecordData`, `FForkLotteryRecordData`,
/// `FGashaponLotteryRecordData`) within a byte-aligned buffer.
fn decode_structured_blocks(
    buf: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Vec<RawDecodedRow> {
    let marker_pool = if find_subslice(buf, STRUCT_GASHAPON).is_some() {
        Some((PoolGroup::MysteryBox, STRUCT_GASHAPON))
    } else if find_subslice(buf, STRUCT_FORK).is_some() {
        Some((PoolGroup::ArcResearch, STRUCT_FORK))
    } else if find_subslice(buf, STRUCT_MONOPOLY).is_some() {
        Some((
            pool_hint.unwrap_or(PoolGroup::LimitedCharacter),
            STRUCT_MONOPOLY,
        ))
    } else {
        None
    };

    let Some((detected_pool, marker)) = marker_pool else {
        return Vec::new();
    };
    let Some(start) = find_subslice(buf, marker) else {
        return Vec::new();
    };

    let body = &buf[start + marker.len()..];
    scan_records_in_slice(body, Some(detected_pool), dict, false)
}

/// Scans a byte-aligned payload for `(FString reward_id, FDateTime ticks)` record tuples
/// validated against `DictPack`.
fn decode_aligned_record_stream(
    buf: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Vec<RawDecodedRow> {
    scan_records_in_slice(buf, pool_hint, dict, true)
}

/// Core clean-room record scanner over a byte-aligned UE5 payload slice.
///
/// Looks for valid whole-second `.NET` `FDateTime` 64-bit timestamps in `2024..=2036 UTC`
/// (false-positive probability < 1 in 500 billion) and resolves the paired UE5 `FString`
/// reward ID plus optional Monopoly roll/bonus metadata in the surrounding record window.
fn scan_records_in_slice(
    buf: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
    require_dict_match: bool,
) -> Vec<RawDecodedRow> {
    if buf.len() < 16 {
        return Vec::new();
    }

    let mut rows = Vec::new();
    let mut cursor = 0usize;
    let mut min_unclaimed = 0usize;

    while cursor + 8 <= buf.len() {
        let raw_ticks = u64::from_le_bytes([
            buf[cursor],
            buf[cursor + 1],
            buf[cursor + 2],
            buf[cursor + 3],
            buf[cursor + 4],
            buf[cursor + 5],
            buf[cursor + 6],
            buf[cursor + 7],
        ]);

        let Some((std_ticks, obtained_at)) = scaled_ticks_to_datetime(raw_ticks, 0) else {
            cursor += 1;
            continue;
        };

        // Search unclaimed bytes before the timestamp and immediately after for a valid UE5 FString reward ID.
        let win_start = cursor.saturating_sub(96).max(min_unclaimed);
        let win_end = (cursor + 8 + 96).min(buf.len());

        let found_item = find_best_fstring_in_window(
            buf,
            win_start,
            cursor,
            cursor + 8,
            win_end,
            dict,
            require_dict_match,
        );

        let Some((raw_id, str_start, str_end, dict_verified)) = found_item else {
            cursor += 1;
            continue;
        };

        let canonical_id = dict
            .lookup_item_ci(&raw_id)
            .map(|(k, _)| k.to_string())
            .unwrap_or(raw_id);

        // Extract optional quantity and Monopoly roll/source metadata from adjacent i32 slots.
        let (roll_type, roll_points, quantity) =
            extract_row_metadata(buf, pool_hint, cursor, str_start, str_end);

        rows.push(RawDecodedRow {
            pool_hint,
            timestamp_ticks: std_ticks,
            obtained_at,
            reward_id: canonical_id,
            quantity,
            roll_type,
            roll_points,
            dict_verified,
        });

        // Advance past this record's timestamp and string so consecutive rows never steal each other's fields.
        let record_end = (cursor + 8).max(str_end);
        min_unclaimed = record_end;
        cursor = record_end;
    }

    rows
}

fn find_best_fstring_in_window(
    buf: &[u8],
    before_start: usize,
    before_end: usize,
    after_start: usize,
    after_end: usize,
    dict: &DictPack,
    require_dict_match: bool,
) -> Option<(String, usize, usize, bool)> {
    let mut best: Option<(String, usize, usize, bool, usize)> = None;

    let mut inspect_range = |start: usize, end: usize, is_before: bool| {
        if end < start + 6 {
            return;
        }
        for pos in start..=end - 6 {
            if let Some((s, next_pos)) = read_ue_fstring(buf, pos) {
                if next_pos > end || !is_valid_reward_id(&s) {
                    continue;
                }
                // Skip UE5 struct type names themselves.
                if s.starts_with('F') && s.ends_with("RecordData") {
                    continue;
                }
                let verified = dict.lookup_item_ci(&s).is_some();
                if require_dict_match && !verified {
                    continue;
                }
                let dist = if is_before {
                    before_end.saturating_sub(next_pos)
                } else {
                    pos.saturating_sub(after_start)
                };
                let replace = match &best {
                    None => true,
                    Some((_, _, _, prev_v, prev_d)) => {
                        (verified && !*prev_v) || (verified == *prev_v && dist < *prev_d)
                    }
                };
                if replace {
                    best = Some((s, pos, next_pos, verified, dist));
                }
            }
        }
    };

    inspect_range(before_start, before_end, true);
    inspect_range(after_start, after_end, false);

    best.map(|(s, a, b, v, _)| (s, a, b, v))
}

fn extract_row_metadata(
    buf: &[u8],
    pool_hint: Option<PoolGroup>,
    ts_offset: usize,
    str_start: usize,
    str_end: usize,
) -> (RollType, Option<u8>, u32) {
    // Quantity typically appears as a small u32 right after the reward FString (`str_end..str_end+4`).
    let quantity = if str_end + 4 <= buf.len() && str_end != ts_offset {
        let q = read_le_u32(buf, str_end).unwrap_or(1);
        if (1..=999).contains(&q) { q } else { 1 }
    } else {
        1
    };

    match pool_hint {
        Some(PoolGroup::ArcResearch) => (RollType::ArcPull, None, 1),
        Some(PoolGroup::MysteryBox) => (RollType::MysterySingle, None, quantity),
        _ => {
            // For Monopoly boards, check the 8 bytes immediately preceding either the string or timestamp
            // for `(roll_result: i32, source_flag: i32)` where:
            // - `source_flag == -1` => ChaseReward
            // - `roll_result == 0` => PointsGift
            // - `roll_result in 1..=6` => Dice(roll_result)
            let record_head = str_start.min(ts_offset);
            if record_head >= 8 {
                let f0 = read_le_i32(buf, record_head - 8).unwrap_or(-99);
                let f1 = read_le_i32(buf, record_head - 4).unwrap_or(-99);
                if f1 == -1 {
                    return (RollType::ChaseReward, None, quantity);
                }
                if (1..=6).contains(&f0) && f1 == 1 {
                    return (RollType::Dice, Some(f0 as u8), quantity);
                }
                if f0 == 0 && f1 == 0 {
                    return (RollType::PointsGift, None, quantity);
                }
            }
            if record_head >= 4 {
                let roll = read_le_i32(buf, record_head - 4).unwrap_or(-99);
                if roll == -1 {
                    return (RollType::ChaseReward, None, quantity);
                }
                if roll == 0 {
                    return (RollType::PointsGift, None, quantity);
                }
                if (1..=6).contains(&roll) {
                    return (RollType::Dice, Some(roll as u8), quantity);
                }
            }
            (RollType::Dice, None, quantity)
        }
    }
}

fn infer_pool_from_rows(rows: &[RawDecodedRow], dict: &DictPack) -> PoolGroup {
    let mut arc_votes = 0usize;
    let mut box_votes = 0usize;
    let mut mono_votes = 0usize;

    for r in rows {
        if let Some((_, meta)) = dict.lookup_item_ci(&r.reward_id) {
            for tag in &meta.pool_tags {
                match tag.as_str() {
                    "arc_research" => arc_votes += 1,
                    "mystery_box" => box_votes += 1,
                    "monopoly" => mono_votes += 1,
                    _ => {}
                }
            }
        }
    }

    if arc_votes > mono_votes && arc_votes >= box_votes {
        PoolGroup::ArcResearch
    } else if box_votes > mono_votes && box_votes > arc_votes {
        PoolGroup::MysteryBox
    } else {
        PoolGroup::LimitedCharacter
    }
}

/// Anchors decoded pages to the continuous sequence starting at page 1 (or falls back to the
/// longest continuous block with `DID_NOT_START_AT_PAGE_1`) and deduplicates retransmissions.
fn anchor_and_dedupe_pages(
    pool_group: PoolGroup,
    raw_pages: Vec<DecodedPage>,
    warnings: &mut Vec<String>,
) -> Vec<RawDecodedRow> {
    let has_page_numbers = raw_pages.iter().any(|p| p.page_number.is_some());
    if !has_page_numbers {
        // Deduplicate identical consecutive/retransmitted payloads by row signature.
        let mut seen_pages: HashSet<Vec<(u64, String, u32)>> = HashSet::new();
        let mut out = Vec::new();
        for page in raw_pages {
            let sig: Vec<(u64, String, u32)> = page
                .rows
                .iter()
                .map(|r| (r.timestamp_ticks, r.reward_id.clone(), r.quantity))
                .collect();
            if seen_pages.insert(sig) {
                out.extend(page.rows);
            }
        }
        return out;
    }

    let mut page_map: BTreeMap<u32, Vec<RawDecodedRow>> = BTreeMap::new();
    for page in raw_pages {
        if let Some(pnum) = page.page_number {
            page_map.entry(pnum).or_insert(page.rows);
        }
    }

    let keys: Vec<u32> = page_map.keys().copied().collect();
    if keys.is_empty() {
        return Vec::new();
    }

    // Find continuous runs of page numbers.
    let mut runs: Vec<Vec<u32>> = Vec::new();
    for p in keys {
        if let Some(last_run) = runs.last_mut()
            && last_run.last().copied() == Some(p - 1)
        {
            last_run.push(p);
            continue;
        }
        runs.push(vec![p]);
    }

    let chosen_run = if runs.first().and_then(|r| r.first()) == Some(&1) {
        if runs.len() > 1 {
            warnings.push(format!("PAGE_GAP_DETECTED:{}", pool_group.as_str()));
        }
        runs[0].clone()
    } else {
        warnings.push(format!("DID_NOT_START_AT_PAGE_1:{}", pool_group.as_str()));
        runs.into_iter().max_by_key(Vec::len).unwrap_or_default()
    };

    let mut out = Vec::new();
    for p in chosen_run {
        if let Some(rows) = page_map.remove(&p) {
            out.extend(rows);
        }
    }
    out
}

fn finalize_pool_records(
    pool_group: PoolGroup,
    rows: Vec<RawDecodedRow>,
    dict: &DictPack,
) -> Vec<GachaRecord> {
    let (system_key, stable_pool_id) = match pool_group {
        PoolGroup::LimitedCharacter => ("monopoly", "Lottery_LimitedCharacter"),
        PoolGroup::StandardCharacter => ("monopoly", "Lottery_Permanent"),
        PoolGroup::ArcResearch => ("gashapon", "Arc_MiracleBox"),
        PoolGroup::MysteryBox => ("gashapon", "Gashapon_MysteryBox"),
    };

    let mut ordinals_by_ts: HashMap<u64, u32> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());

    for row in rows {
        let ord = ordinals_by_ts.entry(row.timestamp_ticks).or_insert(0);
        let event_ordinal = *ord;
        *ord += 1;

        let looked_up = dict.lookup_item_ci(&row.reward_id);
        let item_id = looked_up
            .map(|(k, _)| k.to_string())
            .unwrap_or_else(|| row.reward_id.clone());
        let category = looked_up
            .map(|(_, m)| m.category)
            .unwrap_or(ItemCategory::Unknown);
        let rarity = looked_up.map(|(_, m)| m.rarity).unwrap_or(Rarity::Unknown);
        let raw_name = dict.display_name("en", &item_id);

        let roll_type = match pool_group {
            PoolGroup::ArcResearch => RollType::ArcPull,
            PoolGroup::MysteryBox => RollType::MysterySingle,
            _ => row.roll_type,
        };

        let record_id = compute_compatible_uid(
            system_key,
            stable_pool_id,
            row.timestamp_ticks,
            event_ordinal,
        );

        out.push(GachaRecord {
            record_id,
            pool_group,
            banner_id: Some(stable_pool_id.to_string()),
            occurrence_id: None,
            obtained_at: row.obtained_at,
            event_ordinal,
            item_id,
            raw_name,
            category,
            rarity,
            quantity: row.quantity,
            roll_type,
            roll_points: if roll_type == RollType::Dice {
                row.roll_points
            } else {
                None
            },
            counts_as_pull: roll_type.counts_as_pull(),
            source: RecordSource {
                method: SourceMethod::OfflinePcap,
                locale: None,
            },
        });
    }

    out
}

fn read_le_u16(buf: &[u8], off: usize) -> Option<u16> {
    let b: [u8; 2] = buf.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(b))
}

fn read_le_u32(buf: &[u8], off: usize) -> Option<u32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_le_i32(buf: &[u8], off: usize) -> Option<i32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(b))
}

fn find_le_u16(buf: &[u8], needle: u16) -> Option<usize> {
    let pat = needle.to_le_bytes();
    buf.windows(2).position(|w| w == pat)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::test_builders::{build_eth_ipv4_udp_frame, build_pcapng};
    use crate::wire::{DOTNET_TICKS_PER_SEC, DOTNET_TO_UNIX_EPOCH_SECS};

    fn unix_to_ticks(unix_secs: u64) -> u64 {
        (unix_secs + DOTNET_TO_UNIX_EPOCH_SECS) * DOTNET_TICKS_PER_SEC
    }

    fn push_fstring(out: &mut Vec<u8>, s: &str) {
        let len = (s.len() + 1) as i32;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    fn shift_left_lsb(bytes: &[u8], bit_offset: u8) -> Vec<u8> {
        if bit_offset == 0 {
            return bytes.to_vec();
        }
        let mut out = Vec::with_capacity(bytes.len() + 1);
        let mut carry = 0u8;
        for &b in bytes {
            out.push((b << bit_offset) | carry);
            carry = b >> (8 - bit_offset);
        }
        out.push(carry);
        out
    }

    fn build_monopoly_req(selector: u32, page: u32) -> Vec<u8> {
        let mut req = vec![0u8; 45];
        req[20..22].copy_from_slice(&0x107Cu16.to_le_bytes());
        req[22..26].copy_from_slice(&selector.to_le_bytes());
        req[26..30].copy_from_slice(&(page * 4).to_le_bytes());
        req
    }

    fn build_mystery_box_req(page: u32) -> Vec<u8> {
        let mut req = vec![0u8; 54];
        req[26..28].copy_from_slice(&0x080Cu16.to_le_bytes());
        req[31..35].copy_from_slice(&(page * 2).to_le_bytes());
        req[35..37].copy_from_slice(&0x083Eu16.to_le_bytes());
        req
    }

    #[test]
    fn decodes_bit_shifted_monopoly_and_structured_mystery_box_from_pcapng() {
        let dict = DictPack::load_bundled().unwrap();
        let client = [192, 168, 1, 10];
        let server = [47, 100, 10, 20];

        // 1. Limited Character Board request page 1 + bit-offset-5 response with Dice, PointsGift, ChaseReward
        let req1 = build_monopoly_req(8, 1);
        let mut mono_body = Vec::new();
        mono_body.extend_from_slice(STRUCT_MONOPOLY);

        let ts1 = unix_to_ticks(1_781_098_337); // 2026-06-10 13:32:17
        // Row A: Dice 5 -> Adler (1033)
        mono_body.extend_from_slice(&5i32.to_le_bytes());
        mono_body.extend_from_slice(&1i32.to_le_bytes());
        push_fstring(&mut mono_body, "1033");
        mono_body.extend_from_slice(&1u32.to_le_bytes());
        mono_body.extend_from_slice(&ts1.to_le_bytes());

        // Row B: PointsGift -> DiceNormal (case-insensitive check via "dicenormal")
        mono_body.extend_from_slice(&0i32.to_le_bytes());
        mono_body.extend_from_slice(&0i32.to_le_bytes());
        push_fstring(&mut mono_body, "dicenormal");
        mono_body.extend_from_slice(&1u32.to_le_bytes());
        mono_body.extend_from_slice(&ts1.to_le_bytes());

        // Row C: ChaseReward -> Sakiri (1003)
        mono_body.extend_from_slice(&3i32.to_le_bytes());
        mono_body.extend_from_slice(&(-1i32).to_le_bytes());
        push_fstring(&mut mono_body, "1003");
        mono_body.extend_from_slice(&1u32.to_le_bytes());
        mono_body.extend_from_slice(&ts1.to_le_bytes());

        // Shift response payload left by 5 bits (observed real UE5 bit misalignment!)
        let mono_shifted = shift_left_lsb(&mono_body, 5);

        // 2. Mystery Box request page 1 + structured FGashaponLotteryRecordData response
        let req_box = build_mystery_box_req(1);
        let mut box_body = Vec::new();
        box_body.extend_from_slice(STRUCT_GASHAPON);
        let ts_box = unix_to_ticks(1_783_537_773);
        push_fstring(&mut box_body, "vehicle039");
        box_body.extend_from_slice(&1u32.to_le_bytes());
        box_body.extend_from_slice(&ts_box.to_le_bytes());

        let frames = vec![
            build_eth_ipv4_udp_frame(client, 55000, server, 7777, &req1),
            build_eth_ipv4_udp_frame(server, 7777, client, 55000, &mono_shifted),
            build_eth_ipv4_udp_frame(client, 55000, server, 7777, &req_box),
            build_eth_ipv4_udp_frame(server, 7777, client, 55000, &box_body),
        ];
        let pcapng = build_pcapng(&frames);

        let result = decode_capture_bytes(&pcapng, &dict).unwrap();
        assert_eq!(result.capture_format, CaptureFormat::PcapNg);
        assert!(result.warnings.is_empty(), "warnings={:?}", result.warnings);

        let lim = &result.pools[&PoolGroup::LimitedCharacter];
        assert_eq!(lim.len(), 3);
        assert_eq!(lim[0].item_id, "1033");
        assert_eq!(lim[0].roll_type, RollType::Dice);
        assert_eq!(lim[0].roll_points, Some(5));
        assert!(lim[0].counts_as_pull);
        assert_eq!(lim[0].event_ordinal, 0);

        assert_eq!(lim[1].item_id, "DiceNormal");
        assert_eq!(lim[1].roll_type, RollType::PointsGift);
        assert!(!lim[1].counts_as_pull);
        assert_eq!(lim[1].event_ordinal, 1);

        assert_eq!(lim[2].item_id, "1003");
        assert_eq!(lim[2].rarity, Rarity::S);
        assert_eq!(lim[2].roll_type, RollType::ChaseReward);
        assert!(!lim[2].counts_as_pull);
        assert_eq!(lim[2].event_ordinal, 2);

        let mbox = &result.pools[&PoolGroup::MysteryBox];
        assert_eq!(mbox.len(), 1);
        assert_eq!(mbox[0].item_id, "vehicle039");
        assert_eq!(mbox[0].roll_type, RollType::MysterySingle);
        assert_eq!(mbox[0].source.method, SourceMethod::OfflinePcap);
    }

    #[test]
    fn emits_warning_when_page_one_is_missing_and_dedupes_retransmissions() {
        let dict = DictPack::load_bundled().unwrap();
        let client = [10, 0, 0, 5];
        let server = [47, 100, 10, 20];

        let req_p2 = build_monopoly_req(4, 2);
        let mut resp = Vec::new();
        resp.extend_from_slice(&4i32.to_le_bytes());
        resp.extend_from_slice(&1i32.to_le_bytes());
        push_fstring(&mut resp, "1033");
        resp.extend_from_slice(&1u32.to_le_bytes());
        resp.extend_from_slice(&unix_to_ticks(1_781_098_337).to_le_bytes());

        // Send page 2 twice (retransmission) without page 1.
        let frames = vec![
            build_eth_ipv4_udp_frame(client, 55001, server, 7777, &req_p2),
            build_eth_ipv4_udp_frame(server, 7777, client, 55001, &resp),
            build_eth_ipv4_udp_frame(client, 55001, server, 7777, &req_p2),
            build_eth_ipv4_udp_frame(server, 7777, client, 55001, &resp),
        ];
        let pcapng = build_pcapng(&frames);

        let result = decode_capture_bytes(&pcapng, &dict).unwrap();
        assert_eq!(result.pools[&PoolGroup::StandardCharacter].len(), 1);
        assert!(
            result
                .warnings
                .iter()
                .any(|w| w.starts_with("DID_NOT_START_AT_PAGE_1"))
        );
    }
}

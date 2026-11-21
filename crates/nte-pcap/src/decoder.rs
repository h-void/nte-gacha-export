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
    compute_compatible_uid, is_valid_reward_id, read_ue_fstring, read_ue_fstring_allow_empty,
    scaled_ticks_to_datetime, shift_lsb_bits, split_reward_and_quantity,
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
    pool_group: PoolGroup,
    banner_id: Option<String>,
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
    let mut pages_by_pool: BTreeMap<PoolGroup, Vec<DecodedPage>> = BTreeMap::new();

    // Deduplicate multi-layer stack copies (e.g., Windows pktmon capturing the same packet
    // across NIC, NDIS, WFP, and TCPIP layers) without dropping genuinely distinct pages
    // that happen to carry identical rows after a new client page request.
    let mut last_payload_by_dir: HashMap<(SocketAddr, SocketAddr), Vec<u8>> = HashMap::new();

    for dgram in &capture.udp_datagrams {
        let dir = (dgram.src, dgram.dst);
        if last_payload_by_dir.get(&dir) == Some(&dgram.payload) {
            continue;
        }
        last_payload_by_dir.insert(dir, dgram.payload.clone());

        // 1. Check whether this datagram is an outbound client history request.
        if let Some(req) = classify_history_request(&dgram.payload) {
            let flow = (dgram.src, dgram.dst);
            // A new client page request opens a fresh response turn on the reverse direction.
            last_payload_by_dir.remove(&(dgram.dst, dgram.src));
            pending_requests.entry(flow).or_default().push_back(req);
            continue;
        }

        // 2. Otherwise inspect as a potential server response (reverse flow = client, server).
        let rev_flow = (dgram.dst, dgram.src);
        let hinted_pool = pending_requests
            .get(&rev_flow)
            .and_then(|q| q.front().map(|r| r.pool));

        let decoded_rows = decode_udp_response_payload(&dgram.payload, hinted_pool, dict);
        if decoded_rows.is_empty() {
            continue;
        }

        let resolved_pool = decoded_rows[0].pool_group;

        // A coalesced server response can contain multiple 5-row pages (e.g. 10 records = 2 pages).
        // Split into 5-row page chunks when pairing with queued page requests.
        let chunk_size = 5usize;
        for chunk in decoded_rows.chunks(chunk_size) {
            let page_num = pending_requests.get_mut(&rev_flow).and_then(|q| {
                if q.front().is_some_and(|r| r.pool == resolved_pool) {
                    q.pop_front().map(|r| r.page)
                } else {
                    None
                }
            });
            pages_by_pool
                .entry(resolved_pool)
                .or_default()
                .push(DecodedPage {
                    page_number: page_num,
                    rows: chunk.to_vec(),
                });
        }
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

/// Classifies outbound NTE gacha history page requests per verified UE5 wire offsets:
/// - **Mystery Box** (`>= 54` bytes): `0x080C` at `+26`, cursor (`page * 2`) at `+31`, kind `0x083E` at `+35`.
/// - **Monopoly** (`>= 45` bytes): cursor (`page * 4`) at `+31`, `0x107C` at `+35`, selector (`4`=Standard / `8`=Limited) at `+40`.
/// - **Arc Research** (`>= 34` bytes): `0x080C` at `+24`, cursor (`page * 2`) at `+29`.
fn classify_history_request(payload: &[u8]) -> Option<PendingRequest> {
    if payload.len() < 34 {
        return None;
    }

    // 1. Mystery Box (checked before Arc because both carry 0x080C).
    if payload.len() >= 54 {
        let opcode = read_le_u16(payload, 26);
        let kind = read_le_u16(payload, 35);
        if opcode == Some(0x080C) && kind == Some(0x083E) {
            let cursor = read_le_u32(payload, 31).unwrap_or(2);
            if cursor >= 2 && cursor.is_multiple_of(2) && cursor <= 2000 {
                return Some(PendingRequest {
                    pool: PoolGroup::MysteryBox,
                    page: cursor / 2,
                });
            }
        }
    }

    // 2. Monopoly (Permanent / Limited Character boards).
    if payload.len() >= 45 {
        let cursor = read_le_u32(payload, 31).unwrap_or(0);
        let opcode = read_le_u32(payload, 35).unwrap_or(0);
        let selector = read_le_u32(payload, 40).unwrap_or(0);
        if opcode == 0x107C
            && matches!(selector, 4 | 8)
            && cursor >= 4
            && cursor.is_multiple_of(4)
            && cursor <= 4000
        {
            let pool = if selector == 8 {
                PoolGroup::LimitedCharacter
            } else {
                PoolGroup::StandardCharacter
            };
            return Some(PendingRequest {
                pool,
                page: cursor / 4,
            });
        }
    }

    // 3. Arc Research (Miracle Box / ForkLottery).
    let arc_opcode = read_le_u32(payload, 24).unwrap_or(0);
    let arc_cursor = read_le_u32(payload, 29).unwrap_or(0);
    if arc_opcode == 0x080C && arc_cursor >= 2 && arc_cursor.is_multiple_of(2) && arc_cursor <= 2000
    {
        return Some(PendingRequest {
            pool: PoolGroup::ArcResearch,
            page: arc_cursor / 2,
        });
    }

    None
}

/// Decodes all valid NTE gacha history records from an inbound UDP datagram by testing
/// all 8 LSB bit alignments (`0..=7`) and selecting the alignment with the highest
/// structured + dictionary-verified yield.
fn decode_udp_response_payload(
    payload: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Vec<RawDecodedRow> {
    if payload.len() < 20 {
        return Vec::new();
    }

    let mut best_rows: Vec<RawDecodedRow> = Vec::new();
    let mut best_score = 0usize;

    for bit_offset in 0u8..8 {
        let aligned = shift_lsb_bits(payload, bit_offset);

        // Parse exact UE5 FMonopolyLotteryRecordData & FForkLotteryRecordData records first.
        let mut candidate = scan_ue5_monopoly_and_arc_records(&aligned, pool_hint, dict);

        // If no Monopoly/Arc records found, check for Mystery Box FGashaponLotteryRecordData block.
        if candidate.is_empty() {
            candidate = decode_gashapon_mystery_box_block(&aligned, dict);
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

/// Scans a byte-aligned UE5 payload for verified `FMonopolyLotteryRecordData` and
/// `FForkLotteryRecordData` records.
///
/// Verified UE5 wire layouts:
/// - **Monopoly (`FMonopolyLotteryRecordData`)**:
///   `roll: i32 (-1..=6)` + `reward_with_qty: FString` + `secondary: FString (may be empty)`
///   + `items: TArray<FString>` + `pool_id: FString ("CardPool_*" | "Lottery_*")` + `ticks: u64`
/// - **Arc (`FForkLotteryRecordData`)**:
///   `reward_id: FString` + `pool_id: FString ("ForkLottery_*")` + `ticks: u64`
fn scan_ue5_monopoly_and_arc_records(
    buf: &[u8],
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Vec<RawDecodedRow> {
    let mut rows = Vec::new();
    let mut off = 0usize;

    while off < buf.len() {
        if let Some((row, next_off)) = parse_monopoly_record_at(buf, off, pool_hint, dict) {
            rows.push(row);
            off = next_off;
            continue;
        }
        if let Some((row, next_off)) = parse_arc_record_at(buf, off, dict) {
            rows.push(row);
            off = next_off;
            continue;
        }
        off += 1;
    }

    rows
}

fn parse_monopoly_record_at(
    buf: &[u8],
    off: usize,
    pool_hint: Option<PoolGroup>,
    dict: &DictPack,
) -> Option<(RawDecodedRow, usize)> {
    let roll = read_le_i32(buf, off)?;
    if !(-1..=6).contains(&roll) {
        return None;
    }
    let mut pos = off + 4;

    let (reward_with_qty, next_pos) = read_ue_fstring(buf, pos)?;
    if reward_with_qty.starts_with('F') && reward_with_qty.ends_with("RecordData") {
        return None;
    }
    pos = next_pos;

    let (_secondary, next_pos) = read_ue_fstring_allow_empty(buf, pos)?;
    pos = next_pos;

    let item_count = read_le_u32(buf, pos)? as usize;
    if item_count > 16 {
        return None;
    }
    pos += 4;
    for _ in 0..item_count {
        let (_entry, next_pos) = read_ue_fstring(buf, pos)?;
        pos = next_pos;
    }

    let (pool_id, next_pos) = read_ue_fstring(buf, pos)?;
    if !pool_id.starts_with("CardPool_") && !pool_id.starts_with("Lottery_") {
        return None;
    }
    pos = next_pos;

    let raw_ticks = read_le_u64(buf, pos)?;
    let (std_ticks, obtained_at) = scaled_ticks_to_datetime(raw_ticks, 0)?;
    pos += 8;

    let (raw_id, quantity) = split_reward_and_quantity(&reward_with_qty);
    if !is_valid_reward_id(raw_id) {
        return None;
    }
    let looked_up = dict.lookup_item_ci(raw_id);
    let canonical_id = looked_up
        .map(|(k, _)| k.to_string())
        .unwrap_or_else(|| raw_id.to_string());

    let pool_group = match pool_id.as_str() {
        "CardPool_NewRole" | "Lottery_Permanent" => PoolGroup::StandardCharacter,
        "CardPool_Character" | "Lottery_LimitedCharacter" => PoolGroup::LimitedCharacter,
        _ => pool_hint.unwrap_or(PoolGroup::LimitedCharacter),
    };

    let (roll_type, roll_points) = match roll {
        -1 => (RollType::ChaseReward, None),
        0 => (RollType::PointsGift, None),
        1..=6 => (RollType::Dice, Some(roll as u8)),
        _ => return None,
    };

    Some((
        RawDecodedRow {
            pool_group,
            banner_id: Some(pool_id),
            timestamp_ticks: std_ticks,
            obtained_at,
            reward_id: canonical_id,
            quantity,
            roll_type,
            roll_points,
            dict_verified: looked_up.is_some(),
        },
        pos,
    ))
}

fn parse_arc_record_at(buf: &[u8], off: usize, dict: &DictPack) -> Option<(RawDecodedRow, usize)> {
    let (raw_reward, pos) = read_ue_fstring(buf, off)?;
    if !is_valid_reward_id(&raw_reward)
        || (raw_reward.starts_with('F') && raw_reward.ends_with("RecordData"))
    {
        return None;
    }
    let (pool_id, pos) = read_ue_fstring(buf, pos)?;
    if !pool_id.starts_with("ForkLottery_") {
        return None;
    }
    let raw_ticks = read_le_u64(buf, pos)?;
    let (std_ticks, obtained_at) = scaled_ticks_to_datetime(raw_ticks, 0)?;

    let looked_up = dict.lookup_item_ci(&raw_reward);
    let canonical_id = looked_up.map(|(k, _)| k.to_string()).unwrap_or(raw_reward);

    Some((
        RawDecodedRow {
            pool_group: PoolGroup::ArcResearch,
            banner_id: Some(pool_id),
            timestamp_ticks: std_ticks,
            obtained_at,
            reward_id: canonical_id,
            quantity: 1,
            roll_type: RollType::ArcPull,
            roll_points: None,
            dict_verified: looked_up.is_some(),
        },
        pos + 8,
    ))
}

/// Decodes a structured `FGashaponLotteryRecordData` Mystery Box block.
fn decode_gashapon_mystery_box_block(buf: &[u8], dict: &DictPack) -> Vec<RawDecodedRow> {
    let Some(marker_pos) = find_subslice(buf, STRUCT_GASHAPON) else {
        return Vec::new();
    };
    let body = &buf[marker_pos + STRUCT_GASHAPON.len()..];
    if body.len() < 16 {
        return Vec::new();
    }

    let mut rows = Vec::new();
    let mut cursor = 0usize;
    let mut min_unclaimed = 0usize;

    while cursor + 8 <= body.len() {
        let Some(raw_ticks) = read_le_u64(body, cursor) else {
            break;
        };
        let Some((std_ticks, obtained_at)) = scaled_ticks_to_datetime(raw_ticks, 0) else {
            cursor += 1;
            continue;
        };

        let win_start = cursor.saturating_sub(96).max(min_unclaimed);
        let mut best_str: Option<(String, usize, usize, bool, usize)> = None;
        if cursor >= win_start + 6 {
            for pos in win_start..=cursor - 6 {
                if let Some((s, next_pos)) = read_ue_fstring(body, pos) {
                    if next_pos > cursor {
                        continue;
                    }
                    let (id_part, _) = split_reward_and_quantity(&s);
                    if !is_valid_reward_id(id_part) {
                        continue;
                    }
                    if s.starts_with('F') && s.ends_with("RecordData") {
                        continue;
                    }
                    let verified = dict.lookup_item_ci(id_part).is_some();
                    let dist = cursor.saturating_sub(next_pos);
                    let replace = match &best_str {
                        None => true,
                        Some((_, _, _, prev_v, prev_d)) => {
                            (verified && !*prev_v) || (verified == *prev_v && dist < *prev_d)
                        }
                    };
                    if replace {
                        best_str = Some((s, pos, next_pos, verified, dist));
                    }
                }
            }
        }

        let Some((raw_str, _str_start, str_end, dict_verified, _)) = best_str else {
            cursor += 1;
            continue;
        };

        let (raw_id, mut quantity) = split_reward_and_quantity(&raw_str);
        if quantity == 1
            && str_end + 4 <= cursor
            && let Some(q) = read_le_u32(body, str_end)
            && (1..=999).contains(&q)
        {
            quantity = q;
        }

        let canonical_id = dict
            .lookup_item_ci(raw_id)
            .map(|(k, _)| k.to_string())
            .unwrap_or_else(|| raw_id.to_string());

        rows.push(RawDecodedRow {
            pool_group: PoolGroup::MysteryBox,
            banner_id: Some("Gashapon_MysteryBox".to_string()),
            timestamp_ticks: std_ticks,
            obtained_at,
            reward_id: canonical_id,
            quantity,
            roll_type: RollType::MysterySingle,
            roll_points: None,
            dict_verified,
        });

        let record_end = cursor + 8;
        min_unclaimed = record_end;
        cursor = record_end;
    }

    // Silence unused-constant warning while documenting recognized struct markers.
    let _ = (STRUCT_MONOPOLY, STRUCT_FORK);

    rows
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
    let (system_key, stable_pool_id, uid_shift_bits) = match pool_group {
        PoolGroup::LimitedCharacter => ("monopoly", "Lottery_LimitedCharacter", 2u8),
        PoolGroup::StandardCharacter => ("monopoly", "Lottery_Permanent", 2u8),
        PoolGroup::ArcResearch => ("gashapon", "Arc_MiracleBox", 1u8),
        PoolGroup::MysteryBox => ("gashapon", "Gashapon_MysteryBox", 0u8),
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
            uid_shift_bits,
            event_ordinal,
        );

        out.push(GachaRecord {
            record_id,
            pool_group,
            banner_id: row.banner_id.or_else(|| Some(stable_pool_id.to_string())),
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

fn read_le_u64(buf: &[u8], off: usize) -> Option<u64> {
    let b: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(b))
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
    use crate::wire::{DOTNET_TICKS_PER_SEC, DOTNET_TO_UNIX_EPOCH_SECS, shift_left_lsb_bits};

    fn unix_to_ticks(unix_secs: u64) -> u64 {
        (unix_secs + DOTNET_TO_UNIX_EPOCH_SECS) * DOTNET_TICKS_PER_SEC
    }

    fn push_fstring(out: &mut Vec<u8>, s: &str) {
        if s.is_empty() {
            out.extend_from_slice(&0i32.to_le_bytes());
            return;
        }
        let len = (s.len() + 1) as i32;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    fn push_monopoly_record(
        out: &mut Vec<u8>,
        roll: i32,
        reward_with_qty: &str,
        items: &[&str],
        pool_id: &str,
        ticks: u64,
    ) {
        out.extend_from_slice(&roll.to_le_bytes());
        push_fstring(out, reward_with_qty);
        push_fstring(out, ""); // empty secondary FString
        out.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for &it in items {
            push_fstring(out, it);
        }
        push_fstring(out, pool_id);
        out.extend_from_slice(&ticks.to_le_bytes());
    }

    fn push_arc_record(out: &mut Vec<u8>, reward_id: &str, pool_id: &str, ticks: u64) {
        push_fstring(out, reward_id);
        push_fstring(out, pool_id);
        out.extend_from_slice(&ticks.to_le_bytes());
    }

    fn build_monopoly_req(selector: u32, page: u32) -> Vec<u8> {
        let mut req = vec![0u8; 45];
        req[31..35].copy_from_slice(&(page * 4).to_le_bytes());
        req[35..39].copy_from_slice(&0x107Cu32.to_le_bytes());
        req[40..44].copy_from_slice(&selector.to_le_bytes());
        req
    }

    fn build_arc_req(page: u32) -> Vec<u8> {
        let mut req = vec![0u8; 34];
        req[24..28].copy_from_slice(&0x080Cu32.to_le_bytes());
        req[29..33].copy_from_slice(&(page * 2).to_le_bytes());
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
    fn decodes_real_ue5_monopoly_batched_bitpacked_arc_and_mystery_box_from_pcapng() {
        let dict = DictPack::load_bundled().unwrap();
        let client = [192, 0, 2, 10];
        let server = [198, 51, 100, 20];

        // 1. Standard Board page 1 (5 rows, shifted left by 2 bits like real NTE UDP)
        let mono_ticks: u64 = 640_290_528_000_000_000;
        let mut std_page = vec![0u8; 80];
        std_page.extend_from_slice(&5u32.to_le_bytes());
        for _ in 0..5 {
            push_monopoly_record(
                &mut std_page,
                4,
                "Dice_ticket_02,50",
                &["Dice_ticket_02"],
                "CardPool_NewRole",
                mono_ticks,
            );
        }
        let std_wire = shift_left_lsb_bits(&std_page, 2);

        // 2. Limited Character Board coalesced 2-page (10-row) response shifted left by 7 bits
        //    (5-bit UE5 bitpacking + 2-bit Monopoly shift), with Dice, PointsGift (0),
        //    ChaseReward (-1), and multi-item TArray<FString>.
        let mut lim_pages = vec![0u8; 80];
        lim_pages.extend_from_slice(&5u32.to_le_bytes());
        push_monopoly_record(
            &mut lim_pages,
            6,
            "fork_Prokaryon",
            &["Dice_ticket_01", "fork_Prokaryon"],
            "CardPool_Character",
            mono_ticks,
        );
        push_monopoly_record(
            &mut lim_pages,
            0,
            "1019",
            &["1019"],
            "CardPool_Character",
            mono_ticks,
        );
        push_monopoly_record(
            &mut lim_pages,
            -1,
            "Dice_ticket_01,30",
            &["Dice_ticket_01"],
            "CardPool_Character",
            mono_ticks,
        );
        push_monopoly_record(
            &mut lim_pages,
            4,
            "1033",
            &["1033"],
            "CardPool_Character",
            mono_ticks,
        );
        push_monopoly_record(
            &mut lim_pages,
            2,
            "1003",
            &["1003"],
            "CardPool_Character",
            mono_ticks,
        );
        // Embedded internal FMonopolyLotteryRecordData header before page 2's 5 records
        push_fstring(&mut lim_pages, "FMonopolyLotteryRecordData");
        lim_pages.push(0);
        lim_pages.extend_from_slice(&385u32.to_le_bytes());
        lim_pages.extend_from_slice(&5u32.to_le_bytes());
        for _ in 0..5 {
            push_monopoly_record(
                &mut lim_pages,
                5,
                "fork_vine",
                &["fork_vine"],
                "CardPool_Character",
                mono_ticks,
            );
        }
        let lim_wire = shift_left_lsb_bits(&lim_pages, 7);

        // 3. Arc Research page 1 (5 rows, shifted left by 1 bit like real NTE Arc UDP)
        let arc_ticks: u64 = 640_291_392_000_000_000;
        let mut arc_page = vec![0u8; 76];
        for _ in 0..5 {
            push_arc_record(
                &mut arc_page,
                "fork_nonos",
                "ForkLottery_AnHunQu",
                arc_ticks,
            );
        }
        let arc_wire = shift_left_lsb_bits(&arc_page, 1);

        // 4. Mystery Box page 1 (structured FGashaponLotteryRecordData block)
        let mut box_page = vec![0u8; 40];
        push_fstring(&mut box_page, "FGashaponLotteryRecordData");
        box_page.push(0);
        box_page.extend_from_slice(&64u32.to_le_bytes());
        box_page.extend_from_slice(&1u32.to_le_bytes());
        push_fstring(&mut box_page, "vehicle039");
        box_page.extend_from_slice(&1u32.to_le_bytes());
        box_page.extend_from_slice(&unix_to_ticks(1_783_537_773).to_le_bytes());

        let frames = vec![
            // Standard page 1 (with a pktmon-style duplicate frame right after it!)
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_monopoly_req(4, 1)),
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_monopoly_req(4, 1)),
            build_eth_ipv4_udp_frame(server, 30031, client, 49152, &std_wire),
            build_eth_ipv4_udp_frame(server, 30031, client, 49152, &std_wire),
            // Limited pipelined pages 1 & 2 answered in one 10-row bit-packed response
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_monopoly_req(8, 1)),
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_monopoly_req(8, 2)),
            build_eth_ipv4_udp_frame(server, 30031, client, 49152, &lim_wire),
            // Arc page 1
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_arc_req(1)),
            build_eth_ipv4_udp_frame(server, 30031, client, 49152, &arc_wire),
            // Mystery Box page 1
            build_eth_ipv4_udp_frame(client, 49152, server, 30031, &build_mystery_box_req(1)),
            build_eth_ipv4_udp_frame(server, 30031, client, 49152, &box_page),
        ];

        let pcapng = build_pcapng(&frames);
        let result = decode_capture_bytes(&pcapng, &dict).unwrap();
        assert_eq!(result.capture_format, CaptureFormat::PcapNg);
        assert!(result.warnings.is_empty(), "warnings={:?}", result.warnings);

        // Verify Standard Board (including exact StarDB-compatible UID and quantity=50)
        let std = &result.pools[&PoolGroup::StandardCharacter];
        assert_eq!(std.len(), 5);
        assert_eq!(std[0].item_id, "Dice_ticket_02");
        assert_eq!(std[0].quantity, 50);
        assert_eq!(std[0].roll_points, Some(4));
        assert_eq!(std[0].record_id, "bdf0395ad3fb21f89b62ca92aaef7e36");

        // Verify Limited Character Board (10 rows from 7-bit-shifted coalesced response)
        let lim = &result.pools[&PoolGroup::LimitedCharacter];
        assert_eq!(lim.len(), 10);
        assert_eq!(lim[0].item_id, "fork_Prokaryon");
        assert_eq!(lim[0].roll_type, RollType::Dice);
        assert_eq!(lim[0].roll_points, Some(6));
        assert!(lim[0].counts_as_pull);

        assert_eq!(lim[1].item_id, "1019");
        assert_eq!(lim[1].roll_type, RollType::PointsGift);
        assert!(!lim[1].counts_as_pull);

        assert_eq!(lim[2].item_id, "Dice_ticket_01");
        assert_eq!(lim[2].quantity, 30);
        assert_eq!(lim[2].roll_type, RollType::ChaseReward);
        assert!(!lim[2].counts_as_pull);

        assert_eq!(lim[4].item_id, "1003");
        assert_eq!(lim[4].rarity, Rarity::S);
        assert_eq!(lim[5].item_id, "fork_vine");

        // Verify Arc Research (exact StarDB-compatible UID & preserved ForkLottery_AnHunQu banner)
        let arc = &result.pools[&PoolGroup::ArcResearch];
        assert_eq!(arc.len(), 5);
        assert_eq!(arc[0].item_id, "fork_nonos");
        assert_eq!(arc[0].banner_id.as_deref(), Some("ForkLottery_AnHunQu"));
        assert_eq!(arc[0].record_id, "221b6accc3de16a145293b8804761c7c");

        // Verify Mystery Box
        let mbox = &result.pools[&PoolGroup::MysteryBox];
        assert_eq!(mbox.len(), 1);
        assert_eq!(mbox[0].item_id, "vehicle039");
        assert_eq!(mbox[0].roll_type, RollType::MysterySingle);
        assert_eq!(mbox[0].source.method, SourceMethod::OfflinePcap);
    }

    #[test]
    fn emits_warning_when_page_one_is_missing_and_dedupes_retransmissions() {
        let dict = DictPack::load_bundled().unwrap();
        let client = [192, 0, 2, 10];
        let server = [198, 51, 100, 20];

        let req_p2 = build_monopoly_req(4, 2);
        let mut resp = vec![0u8; 40];
        push_monopoly_record(
            &mut resp,
            4,
            "1033",
            &["1033"],
            "CardPool_NewRole",
            unix_to_ticks(1_781_098_337),
        );
        let resp_wire = shift_left_lsb_bits(&resp, 2);

        // Page 2 sent twice with an intervening noise packet so page_map deduplication is exercised.
        let frames = vec![
            build_eth_ipv4_udp_frame(client, 55001, server, 30031, &req_p2),
            build_eth_ipv4_udp_frame(server, 30031, client, 55001, &resp_wire),
            build_eth_ipv4_udp_frame(client, 55001, server, 30031, &req_p2),
            build_eth_ipv4_udp_frame(server, 30031, client, 55001, &resp_wire),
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

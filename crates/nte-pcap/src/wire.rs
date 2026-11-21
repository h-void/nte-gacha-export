use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

/// Seconds between `.NET` epoch (`0001-01-01 00:00:00 UTC`) and Unix epoch (`1970-01-01 00:00:00 UTC`).
pub const DOTNET_TO_UNIX_EPOCH_SECS: u64 = 62_135_596_800;
pub const DOTNET_TICKS_PER_SEC: u64 = 10_000_000;

/// Valid NTE UTC timestamp window (`2024-01-01` ..= `2036-01-01`).
pub const MIN_VALID_UNIX_SECS: i64 = 1_704_067_200;
pub const MAX_VALID_UNIX_SECS: i64 = 2_082_758_400;

/// Right-shifts an LSB-first bitstream by `bit_offset` (`0..=7`) bits so bit-packed
/// UE5 payloads become byte-aligned.
pub fn shift_lsb_bits(bytes: &[u8], bit_offset: u8) -> Vec<u8> {
    let shift = bit_offset & 7;
    if shift == 0 || bytes.is_empty() {
        return bytes.to_vec();
    }
    let inv = 8 - shift;
    let mut out = Vec::with_capacity(bytes.len());
    for i in 0..bytes.len() {
        let lo = bytes[i] >> shift;
        let hi = if i + 1 < bytes.len() {
            bytes[i + 1] << inv
        } else {
            0
        };
        out.push(lo | hi);
    }
    out
}

/// Left-shifts an LSB-first bitstream by `bit_offset` (`0..=7`) bits (inverse of `shift_lsb_bits`).
pub fn shift_left_lsb_bits(bytes: &[u8], bit_offset: u8) -> Vec<u8> {
    let shift = bit_offset & 7;
    if shift == 0 || bytes.is_empty() {
        return bytes.to_vec();
    }
    let inv = 8 - shift;
    let mut out = Vec::with_capacity(bytes.len() + 1);
    let mut carry = 0u8;
    for &b in bytes {
        out.push((b << shift) | carry);
        carry = b >> inv;
    }
    out.push(carry);
    out
}

/// Decodes a carry-chained shifted ASCII reward key.
///
/// - Monopoly keys are shifted left by 2 bits (`* 4`, `shift_bits = 2`).
/// - Arc keys are shifted left by 1 bit (`* 2`, `shift_bits = 1`).
pub fn decode_carry_chained_ascii(bytes: &[u8], shift_bits: u8) -> Option<String> {
    if bytes.is_empty() || shift_bits > 7 {
        return None;
    }
    if shift_bits == 0 {
        let s = std::str::from_utf8(bytes)
            .ok()?
            .trim_end_matches('\0')
            .to_string();
        return is_valid_reward_id(&s).then_some(s);
    }

    let aligned = shift_lsb_bits(bytes, shift_bits);
    let trimmed = if aligned.last() == Some(&0) && bytes.len() >= 2 {
        &aligned[..aligned.len() - 1]
    } else {
        &aligned[..]
    };

    let s = std::str::from_utf8(trimmed).ok()?.to_string();
    is_valid_reward_id(&s).then_some(s)
}

/// Encodes an ASCII string into carry-chained shifted form (`shift_bits = 2` for `* 4`, `1` for `* 2`).
pub fn encode_carry_chained_ascii(ascii: &str, shift_bits: u8) -> Vec<u8> {
    if shift_bits == 0 {
        return ascii.as_bytes().to_vec();
    }
    let mut out = Vec::with_capacity(ascii.len() + 1);
    let mut carry: u16 = 0;
    for &b in ascii.as_bytes() {
        let val = (u16::from(b) << shift_bits) | carry;
        out.push((val & 0xFF) as u8);
        carry = val >> 8;
    }
    out.push(carry as u8);
    out
}

pub fn is_valid_reward_id(s: &str) -> bool {
    let len = s.len();
    if !(2..=64).contains(&len) {
        return false;
    }
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Parses `"item_id,qty"` (as sent in Monopoly `FMonopolyLotteryRecordData`) into `(item_id, qty)`.
pub fn split_reward_and_quantity(raw: &str) -> (&str, u32) {
    if let Some((id, qty_str)) = raw.split_once(',')
        && let Ok(qty) = qty_str.trim().parse::<u32>()
        && qty > 0
    {
        return (id.trim(), qty);
    }
    (raw.trim(), 1)
}

/// Converts standard `.NET` / UE5 `FDateTime` ticks (100ns units since `0001-01-01 UTC`)
/// to `"YYYY-MM-DD HH:MM:SS"` if within the valid NTE date window (`2024..=2036`).
pub fn dotnet_ticks_to_datetime(ticks: u64) -> Option<String> {
    let total_secs = ticks.checked_div(DOTNET_TICKS_PER_SEC)?;
    let unix_secs_u64 = total_secs.checked_sub(DOTNET_TO_UNIX_EPOCH_SECS)?;
    let unix_secs = i64::try_from(unix_secs_u64).ok()?;
    if !(MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS).contains(&unix_secs) {
        return None;
    }
    let dt: DateTime<Utc> = DateTime::from_timestamp(unix_secs, 0)?;
    Some(dt.format("%Y-%m-%d %H:%M:%S").to_string())
}

/// Converts a bit-shifted `.NET` timestamp (`shift_bits = 0, 1, 2`) to `(standard_ticks, formatted_datetime)`.
///
/// Requires exact whole-second alignment (`standard_ticks % 10_000_000 == 0`) to eliminate
/// false-positive matches when scanning arbitrary packet bytes.
pub fn scaled_ticks_to_datetime(raw_ticks: u64, shift_bits: u8) -> Option<(u64, String)> {
    let mask = (1u64 << shift_bits) - 1;
    if (raw_ticks & mask) != 0 {
        return None;
    }
    let standard_ticks = raw_ticks >> shift_bits;
    if !standard_ticks.is_multiple_of(DOTNET_TICKS_PER_SEC) {
        return None;
    }
    let formatted = dotnet_ticks_to_datetime(standard_ticks)?;
    Some((standard_ticks, formatted))
}

/// Reads a standard non-empty UE5 `FString` (`i32 len` including trailing `\0`, followed by `len` ASCII bytes).
pub fn read_ue_fstring(bytes: &[u8], offset: usize) -> Option<(String, usize)> {
    let len_bytes: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    let raw_len = i32::from_le_bytes(len_bytes);
    if !(2..=128).contains(&raw_len) {
        return None;
    }
    let len = raw_len as usize;
    let str_bytes = bytes.get(offset + 4..offset + 4 + len)?;
    if *str_bytes.last()? != 0 {
        return None;
    }
    let body = &str_bytes[..len - 1];
    if body.iter().any(|&b| !(0x20..=0x7E).contains(&b)) {
        return None;
    }
    let s = std::str::from_utf8(body).ok()?.to_string();
    Some((s, offset + 4 + len))
}

/// Reads a UE5 `FString` where `len == 0` represents an empty string (`""`).
pub fn read_ue_fstring_allow_empty(bytes: &[u8], offset: usize) -> Option<(String, usize)> {
    let len_bytes: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    let raw_len = i32::from_le_bytes(len_bytes);
    if raw_len == 0 {
        return Some((String::new(), offset + 4));
    }
    read_ue_fstring(bytes, offset)
}

/// Computes an `nte-history-export` v1 compatible deterministic 32-hex-char UID.
///
/// `timestamp_shift_bits`: `2` for Monopoly (`ticks << 2`), `1` for Arc (`ticks << 1`),
/// `0` for byte-aligned timestamps.
pub fn compute_compatible_uid(
    system: &str,
    pool_group_id: &str,
    standard_ticks: u64,
    timestamp_shift_bits: u8,
    ordinal: u32,
) -> String {
    let shifted_ticks = standard_ticks.wrapping_shl(u32::from(timestamp_shift_bits));
    let raw_hex = hex::encode(shifted_ticks.to_le_bytes());
    let mut hasher = Sha256::new();
    hasher.update(format!("nte|{system}|{pool_group_id}|{raw_hex}|{ordinal}").as_bytes());
    let digest = hasher.finalize();
    hex::encode(&digest[..16])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_documented_carry_chained_monopoly_and_arc_keys() {
        let fork_vine = hex::decode("98bdc9ad7dd9a5b99501").unwrap();
        assert_eq!(
            decode_carry_chained_ascii(&fork_vine, 2).as_deref(),
            Some("fork_vine")
        );

        let dice_normal = hex::decode("10a58d9539bdc9b585b101").unwrap();
        assert_eq!(
            decode_carry_chained_ascii(&dice_normal, 2).as_deref(),
            Some("DiceNormal")
        );

        let char_1033 = hex::decode("c4c0cccc00").unwrap();
        assert_eq!(
            decode_carry_chained_ascii(&char_1033, 2).as_deref(),
            Some("1033")
        );

        assert_eq!(encode_carry_chained_ascii("fork_vine", 2), fork_vine);
        let arc_enc = encode_carry_chained_ascii("fork_nonos", 1);
        assert_eq!(
            decode_carry_chained_ascii(&arc_enc, 1).as_deref(),
            Some("fork_nonos")
        );
    }

    #[test]
    fn converts_dotnet_timestamps_and_matches_stardb_compatible_uids() {
        // 2026-06-10 13:32:17 UTC
        let unix_secs: u64 = 1_781_098_337;
        let standard_ticks = (unix_secs + DOTNET_TO_UNIX_EPOCH_SECS) * DOTNET_TICKS_PER_SEC;
        assert_eq!(
            dotnet_ticks_to_datetime(standard_ticks).as_deref(),
            Some("2026-06-10 13:32:17")
        );
        assert_eq!(
            scaled_ticks_to_datetime(standard_ticks << 2, 2),
            Some((standard_ticks, "2026-06-10 13:32:17".to_string()))
        );
        assert_eq!(
            scaled_ticks_to_datetime(standard_ticks << 1, 1),
            Some((standard_ticks, "2026-06-10 13:32:17".to_string()))
        );
        assert_eq!(dotnet_ticks_to_datetime(634_000_000_000_000_000), None);

        // Verify exact interoperable UID hashes for Monopoly (shift 2) and Arc (shift 1).
        let mono_ticks: u64 = 640_290_528_000_000_000;
        assert_eq!(
            compute_compatible_uid("monopoly", "Lottery_Permanent", mono_ticks, 2, 0),
            "bdf0395ad3fb21f89b62ca92aaef7e36"
        );
        let arc_ticks: u64 = 640_291_392_000_000_000;
        assert_eq!(
            compute_compatible_uid("gashapon", "Arc_MiracleBox", arc_ticks, 1, 0),
            "221b6accc3de16a145293b8804761c7c"
        );
    }

    #[test]
    fn splits_monopoly_reward_quantity_strings() {
        assert_eq!(
            split_reward_and_quantity("Dice_ticket_02,50"),
            ("Dice_ticket_02", 50)
        );
        assert_eq!(split_reward_and_quantity("1033"), ("1033", 1));
    }
}

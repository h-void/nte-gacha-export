use std::collections::BTreeMap;
use std::path::Path;

use nte_core::{
    GachaDocument, GachaRecord, ItemCategory, PoolGroup, Rarity, RecordSource, RollType,
    SCHEMA_NAME, SourceMethod,
};
use nte_dict::DictPack;
use rust_xlsxwriter::{Color, Format, Workbook};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    #[error("Excel error: {0}")]
    Xlsx(#[from] rust_xlsxwriter::XlsxError),
    #[error("unrecognized JSON export schema")]
    UnsupportedFormat,
}

#[derive(Debug, Clone)]
pub struct ImportedBatch {
    pub detected_format: &'static str,
    pub uid_hint: Option<String>,
    pub region_hint: Option<String>,
    pub pools: BTreeMap<PoolGroup, Vec<GachaRecord>>,
}

/// Auto-detects and imports records from:
/// 1. Native `nte-gacha-record` v1.0 JSON
/// 2. Community `nte-history-export` v1 (`nte-exporter`)
/// 3. Community `nte-gacha-export` v2.1 (`NTE_Gacha_Exporter`)
pub fn import_json_str(raw: &str, dict: &DictPack) -> Result<ImportedBatch, ExportError> {
    let value: Value = serde_json::from_str(raw)?;

    if value.get("schema").and_then(Value::as_str) == Some(SCHEMA_NAME) {
        let doc: GachaDocument = serde_json::from_value(value)?;
        return Ok(ImportedBatch {
            detected_format: "nte-gacha-record-v1",
            uid_hint: doc.profile.uid,
            region_hint: doc.profile.region,
            pools: doc.pools,
        });
    }

    if value.get("format").and_then(Value::as_str) == Some("nte-history-export") {
        return parse_nte_history_export(&value, dict);
    }

    if value
        .get("info")
        .and_then(|i| i.get("schema"))
        .and_then(Value::as_str)
        == Some("nte-gacha-export")
    {
        return parse_nte_gacha_export_v2(&value, dict);
    }

    Err(ExportError::UnsupportedFormat)
}

fn map_pool_group(raw: &str) -> PoolGroup {
    match raw {
        "Lottery_LimitedCharacter" | "CardPool_Character" | "limited_character" => {
            PoolGroup::LimitedCharacter
        }
        "Lottery_Permanent" | "CardPool_NewRole" | "standard_character" => {
            PoolGroup::StandardCharacter
        }
        "Gashapon_MysteryBox" | "mystery_box" => PoolGroup::MysteryBox,
        s if s.starts_with("ForkLottery_") || s.starts_with("Arc_") || s == "arc_research" => {
            PoolGroup::ArcResearch
        }
        _ => PoolGroup::LimitedCharacter,
    }
}

fn map_rarity_str(raw: Option<&str>, rank_num: Option<u64>) -> Rarity {
    if let Some(s) = raw {
        match s.to_ascii_uppercase().as_str() {
            "S" | "S-CLASS" | "5" | "SSR" => return Rarity::S,
            "A" | "A-CLASS" | "4" | "SR" => return Rarity::A,
            "B" | "B-CLASS" | "3" | "R" => return Rarity::B,
            _ => {}
        }
    }
    match rank_num {
        Some(5) => Rarity::S,
        Some(4) => Rarity::A,
        Some(3) => Rarity::B,
        _ => Rarity::Unknown,
    }
}

fn map_category_str(raw: Option<&str>) -> ItemCategory {
    match raw.unwrap_or("").to_ascii_lowercase().as_str() {
        "character" => ItemCategory::Character,
        "arc" | "fork" => ItemCategory::Arc,
        "outfit" | "fashion" => ItemCategory::Outfit,
        "glider" => ItemCategory::Glider,
        "vehicle" => ItemCategory::Vehicle,
        "vehicle_module" => ItemCategory::VehicleModule,
        "item" => ItemCategory::Item,
        _ => ItemCategory::Unknown,
    }
}

fn parse_nte_history_export(value: &Value, dict: &DictPack) -> Result<ImportedBatch, ExportError> {
    let default_pool = value
        .get("banner")
        .and_then(|b| b.get("id"))
        .and_then(Value::as_str)
        .map(map_pool_group)
        .unwrap_or(PoolGroup::LimitedCharacter);

    let uid_hint = value
        .get("user_uid")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let region_hint = value
        .get("account_region")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let mut pools: BTreeMap<PoolGroup, Vec<GachaRecord>> = BTreeMap::new();
    let rows = value
        .get("records")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    for row in rows {
        let pool_group = row
            .get("pool_group_id")
            .and_then(Value::as_str)
            .map(map_pool_group)
            .unwrap_or(default_pool);

        let raw_item_id = row
            .get("reward_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let looked_up = dict.lookup_item_ci(raw_item_id);
        let item_id = looked_up
            .map(|(k, _)| k.to_string())
            .unwrap_or_else(|| raw_item_id.to_string());
        let raw_name = row
            .get("reward_name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| dict.display_name("en", &item_id));

        let core_meta = looked_up.map(|(_, m)| m);
        let category = core_meta
            .map(|m| m.category)
            .unwrap_or_else(|| map_category_str(row.get("reward_type").and_then(Value::as_str)));
        let rarity = core_meta.map(|m| m.rarity).unwrap_or_else(|| {
            map_rarity_str(row.get("reward_rank").and_then(Value::as_str), None)
        });

        let roll_type = match (pool_group, row.get("result_type").and_then(Value::as_str)) {
            (PoolGroup::ArcResearch, _) => RollType::ArcPull,
            (PoolGroup::MysteryBox, _) => RollType::MysterySingle,
            (_, Some("points_gift")) => RollType::PointsGift,
            (_, Some("chase_reward")) => RollType::ChaseReward,
            (_, Some("slumberland")) => RollType::Slumberland,
            _ => RollType::Dice,
        };
        let roll_points = row
            .get("roll_result")
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .filter(|&v| (1..=6).contains(&v));

        let record = GachaRecord {
            record_id: row
                .get("uid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            pool_group,
            banner_id: row
                .get("pool_group_id")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            occurrence_id: None,
            obtained_at: row
                .get("timestamp")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            event_ordinal: row
                .get("timestamp_group_ordinal")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
            item_id,
            raw_name,
            category,
            rarity,
            quantity: row.get("quantity").and_then(Value::as_u64).unwrap_or(1) as u32,
            roll_type,
            roll_points,
            counts_as_pull: roll_type.counts_as_pull(),
            source: RecordSource {
                method: SourceMethod::ImportCommunityJson,
                locale: Some("en".to_string()),
            },
        };
        pools.entry(pool_group).or_default().push(record);
    }

    Ok(ImportedBatch {
        detected_format: "nte-history-export-v1",
        uid_hint,
        region_hint,
        pools,
    })
}

fn parse_nte_gacha_export_v2(value: &Value, dict: &DictPack) -> Result<ImportedBatch, ExportError> {
    let locale = value
        .get("info")
        .and_then(|i| i.get("locale"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let rows = value
        .get("nte")
        .and_then(|n| n.get("list"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut pools: BTreeMap<PoolGroup, Vec<GachaRecord>> = BTreeMap::new();
    for (idx, row) in rows.into_iter().enumerate() {
        let pool_id = row.get("pool_id").and_then(Value::as_str).unwrap_or("");
        let pool_group = map_pool_group(pool_id);

        let raw_item_id = row
            .get("item_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let looked_up = dict.lookup_item_ci(raw_item_id);
        let item_id = looked_up
            .map(|(k, _)| k.to_string())
            .unwrap_or_else(|| raw_item_id.to_string());
        let raw_name = row
            .get("item_name")
            .and_then(Value::as_str)
            .unwrap_or(&item_id)
            .to_string();

        let core_meta = looked_up.map(|(_, m)| m);
        let category = core_meta
            .map(|m| m.category)
            .unwrap_or(ItemCategory::Unknown);
        let rarity = core_meta
            .map(|m| m.rarity)
            .unwrap_or_else(|| map_rarity_str(None, row.get("rarity").and_then(Value::as_u64)));

        let roll_points = row
            .get("roll_points")
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .filter(|&v| (1..=6).contains(&v));

        let roll_label = row.get("roll_label").and_then(Value::as_str).unwrap_or("");
        let roll_type = match pool_group {
            PoolGroup::ArcResearch => RollType::ArcPull,
            PoolGroup::MysteryBox => RollType::MysterySingle,
            _ => {
                if roll_points.is_some() {
                    RollType::Dice
                } else if roll_label.contains("赠")
                    || roll_label.contains("贈")
                    || roll_label.to_ascii_lowercase().contains("gift")
                {
                    RollType::PointsGift
                } else if roll_label.contains("沉眠")
                    || roll_label.to_ascii_lowercase().contains("slumber")
                {
                    RollType::Slumberland
                } else {
                    RollType::PointsGift
                }
            }
        };

        let record = GachaRecord {
            record_id: row
                .get("record_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            pool_group,
            banner_id: row
                .get("banner_id")
                .or_else(|| row.get("lottery_id"))
                .and_then(Value::as_str)
                .map(ToString::to_string),
            occurrence_id: None,
            obtained_at: row
                .get("time")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            event_ordinal: row
                .get("source_order")
                .and_then(Value::as_u64)
                .unwrap_or(idx as u64) as u32,
            item_id,
            raw_name,
            category,
            rarity,
            quantity: row.get("count").and_then(Value::as_u64).unwrap_or(1) as u32,
            roll_type,
            roll_points,
            counts_as_pull: roll_type.counts_as_pull(),
            source: RecordSource {
                method: SourceMethod::ImportCommunityJson,
                locale: locale.clone(),
            },
        };
        pools.entry(pool_group).or_default().push(record);
    }

    Ok(ImportedBatch {
        detected_format: "nte-gacha-export-v2",
        uid_hint: None,
        region_hint: None,
        pools,
    })
}

pub fn export_native_json(doc: &GachaDocument, path: &Path) -> Result<(), ExportError> {
    let bytes = serde_json::to_vec_pretty(doc)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

pub fn export_csv(
    doc: &GachaDocument,
    dict: &DictPack,
    locale: &str,
    path: &Path,
) -> Result<(), ExportError> {
    let mut wtr = csv::Writer::from_path(path)?;
    wtr.write_record([
        "pool_group",
        "obtained_at",
        "item_id",
        "item_name",
        "category",
        "rarity",
        "quantity",
        "roll_type",
        "roll_points",
        "counts_as_pull",
        "banner_id",
    ])?;

    for pg in PoolGroup::ALL {
        if let Some(records) = doc.pools.get(&pg) {
            for r in records {
                let localized = dict.display_name(locale, &r.item_id);
                wtr.write_record([
                    pg.as_str(),
                    &r.obtained_at,
                    &r.item_id,
                    &localized,
                    &format!("{:?}", r.category),
                    &format!("{:?}", r.rarity),
                    &r.quantity.to_string(),
                    &format!("{:?}", r.roll_type),
                    &r.roll_points.map(|p| p.to_string()).unwrap_or_default(),
                    &r.counts_as_pull.to_string(),
                    r.banner_id.as_deref().unwrap_or(""),
                ])?;
            }
        }
    }
    wtr.flush()?;
    Ok(())
}

/// Exports a multi-sheet styled Excel workbook (`.xlsx`) with localized item names and rarity coloring.
pub fn export_xlsx(
    doc: &GachaDocument,
    dict: &DictPack,
    locale: &str,
    path: &Path,
) -> Result<(), ExportError> {
    let mut workbook = Workbook::new();
    let header_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x1E293B))
        .set_font_color(Color::White);
    let s_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0xD97706));
    let a_fmt = Format::new().set_font_color(Color::RGB(0x7C3AED));
    let normal_fmt = Format::new();

    for pg in PoolGroup::ALL {
        let records = doc.pools.get(&pg).map(Vec::as_slice).unwrap_or(&[]);
        let sheet = workbook.add_worksheet();
        sheet.set_name(pg.as_str())?;

        let headers = [
            "Time",
            "Item Name",
            "Item ID",
            "Category",
            "Rarity",
            "Quantity",
            "Roll Type",
            "Roll Points",
            "Counts As Pull",
        ];
        for (col, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, col as u16, *h, &header_fmt)?;
        }

        for (idx, rec) in records.iter().enumerate() {
            let row = (idx + 1) as u32;
            let fmt = match rec.rarity {
                Rarity::S => &s_fmt,
                Rarity::A => &a_fmt,
                _ => &normal_fmt,
            };
            let localized = dict.display_name(locale, &rec.item_id);
            sheet.write_string_with_format(row, 0, &rec.obtained_at, fmt)?;
            sheet.write_string_with_format(row, 1, &localized, fmt)?;
            sheet.write_string_with_format(row, 2, &rec.item_id, fmt)?;
            sheet.write_string_with_format(row, 3, format!("{:?}", rec.category), fmt)?;
            sheet.write_string_with_format(row, 4, format!("{:?}", rec.rarity), fmt)?;
            sheet.write_number_with_format(row, 5, f64::from(rec.quantity), fmt)?;
            sheet.write_string_with_format(row, 6, format!("{:?}", rec.roll_type), fmt)?;
            if let Some(pts) = rec.roll_points {
                sheet.write_number_with_format(row, 7, f64::from(pts), fmt)?;
            }
            sheet.write_boolean_with_format(row, 8, rec.counts_as_pull, fmt)?;
        }
        sheet.autofit();
    }

    workbook.save(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nte_core::ProfileMeta;
    use tempfile::TempDir;

    #[test]
    fn imports_community_formats_and_exports_xlsx_and_csv() {
        let dict = DictPack::load_bundled().unwrap();

        let hist_v1 = r#"{
          "format": "nte-history-export",
          "format_version": 1,
          "user_uid": "218216016349",
          "account_region": "EU",
          "banner": { "id": "Lottery_LimitedCharacter" },
          "records": [
            {
              "uid": "7aae34232160e950ecc7b5da38812caa",
              "pool_group_id": "Lottery_LimitedCharacter",
              "timestamp": "2026-06-10 13:32:17",
              "timestamp_group_ordinal": 0,
              "roll_result": 5,
              "result_type": "dice",
              "reward_type": "character",
              "reward_id": "1033",
              "reward_name": "Adler",
              "reward_rank": "A",
              "quantity": 1
            }
          ]
        }"#;
        let b1 = import_json_str(hist_v1, &dict).unwrap();
        assert_eq!(b1.detected_format, "nte-history-export-v1");
        assert_eq!(b1.uid_hint.as_deref(), Some("218216016349"));
        assert_eq!(b1.pools[&PoolGroup::LimitedCharacter].len(), 1);

        let v2 = r#"{
          "info": { "schema": "nte-gacha-export", "schema_version": "2.1", "locale": "zh-Hant" },
          "nte": {
            "list": [
              {
                "record_id": "02539eac",
                "source_order": 0,
                "record_type": "monopoly",
                "time": "2026-04-30 17:02:15",
                "pool_id": "CardPool_Character",
                "lottery_id": "Lottery_Nanali",
                "item_id": "1003",
                "item_name": "早霧",
                "rarity": 5,
                "count": 1,
                "roll_points": 2,
                "roll_label": "2"
              }
            ]
          }
        }"#;
        let b2 = import_json_str(v2, &dict).unwrap();
        assert_eq!(b2.detected_format, "nte-gacha-export-v2");
        assert_eq!(b2.pools[&PoolGroup::LimitedCharacter].len(), 1);

        let mut doc = GachaDocument::empty(
            ProfileMeta {
                profile_id: "test".to_string(),
                uid: Some("218216016349".to_string()),
                label: "Test".to_string(),
                region: Some("EU".to_string()),
                timezone_offset: "+08:00".to_string(),
            },
            "2026-11-20T00:00:00Z",
        );
        doc.pools = b2.pools;

        let dir = TempDir::new().unwrap();
        let xlsx_path = dir.path().join("out.xlsx");
        let csv_path = dir.path().join("out.csv");
        export_xlsx(&doc, &dict, "zh-Hans", &xlsx_path).unwrap();
        export_csv(&doc, &dict, "en", &csv_path).unwrap();
        assert!(xlsx_path.metadata().unwrap().len() > 1000);
        assert!(
            std::fs::read_to_string(&csv_path)
                .unwrap()
                .contains("Sakiri")
        );
    }
}

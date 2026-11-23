mod icons;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use icons::NteIconCache;
use nte_core::{
    GachaRecord, MergeReport, PoolGroup, ProfileMeta, ProfileOverview,
    compute_overview_with_rules_and_occurrences,
};
use nte_dict::{DictManifest, DictOrigin, DictPack, compare_pack_versions};
use nte_export::{export_csv, export_native_json, export_xlsx, import_json_str};
use nte_pcap::{PcapDecodeResult, decode_capture_bytes, decode_capture_file};
use nte_store::{BackupEntry, LocalStore, ProfileSummary};
use serde::Serialize;
use tauri::{Manager, State};

const DEFAULT_DICT_PACK_URL: &str =
    "https://raw.githubusercontent.com/h-void/nte-gacha-export/main/dict-pack";
const DEFAULT_DICT_PACK_MIRROR_URL: &str =
    "https://cdn.jsdelivr.net/gh/h-void/nte-gacha-export@main/dict-pack";

pub struct AppState {
    pub store: Mutex<LocalStore>,
    pub dict: Mutex<DictPack>,
    pub dict_dir: PathBuf,
    pub icon_cache: NteIconCache,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub dict_origin: DictOrigin,
    pub dict_manifest: DictManifest,
    pub supported_locales: Vec<String>,
    pub default_dict_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportSummary {
    pub detected_format: String,
    pub pools_merged: BTreeMap<PoolGroup, MergeReport>,
    pub total_added: usize,
    pub total_duplicates: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PcapImportSummary {
    pub capture_format: String,
    pub total_packets: usize,
    pub udp_datagrams: usize,
    pub pools_merged: BTreeMap<PoolGroup, MergeReport>,
    pub total_added: usize,
    pub total_duplicates: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DictUpdateSummary {
    pub pack_version: String,
    pub game_version: String,
    pub item_count: usize,
    pub locales_count: usize,
    pub origin: DictOrigin,
    pub backfilled_records: usize,
    pub already_up_to_date: bool,
}

fn backfill_store_with_dict(store: &LocalStore, dict: &DictPack) -> Result<usize, String> {
    store
        .backfill_all_profiles(|raw_id| {
            let (canonical_id, meta) = dict.lookup_item_ci(raw_id)?;
            let fallback_name = dict.display_name("en", canonical_id);
            Some((
                canonical_id.to_string(),
                meta.category,
                meta.rarity,
                fallback_name,
            ))
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        dict_origin: dict.origin,
        dict_manifest: dict.manifest.clone(),
        supported_locales: dict.manifest.locales.clone(),
        default_dict_url: DEFAULT_DICT_PACK_URL.to_string(),
    })
}

#[tauri::command]
fn get_localized_items(
    locale: String,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    Ok(dict.localized_items_map(&locale))
}

#[tauri::command]
fn get_localized_banners(
    locale: String,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    Ok(dict.localized_banners_map(&locale))
}

#[tauri::command]
async fn update_dict_pack_online(
    base_url: Option<String>,
    force: Option<bool>,
    state: State<'_, AppState>,
) -> Result<DictUpdateSummary, String> {
    let custom_base = base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string());

    let candidate_bases: Vec<String> = match custom_base {
        Some(custom) if custom != DEFAULT_DICT_PACK_URL => {
            if !custom.starts_with("https://") && !custom.starts_with("http://") {
                return Err("Dictionary URL must start with https:// or http://".to_string());
            }
            vec![custom]
        }
        _ => vec![
            DEFAULT_DICT_PACK_URL.to_string(),
            DEFAULT_DICT_PACK_MIRROR_URL.to_string(),
        ],
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(format!("nte-gacha-export/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;

    let mut fetched_manifest: Option<(String, Vec<u8>, DictManifest)> = None;
    let mut last_err = String::new();
    for base in &candidate_bases {
        let manifest_url = format!("{base}/manifest.json");
        match client.get(&manifest_url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(bytes) => {
                    let bytes_vec = bytes.to_vec();
                    match serde_json::from_slice::<DictManifest>(&bytes_vec) {
                        Ok(parsed) => {
                            fetched_manifest = Some((base.clone(), bytes_vec, parsed));
                            break;
                        }
                        Err(e) => last_err = format!("invalid remote manifest.json: {e}"),
                    }
                }
                Err(e) => last_err = e.to_string(),
            },
            Ok(resp) => {
                last_err = format!("manifest.json request failed with HTTP {}", resp.status());
            }
            Err(e) => {
                last_err = format!("failed to fetch manifest.json: {e}");
            }
        }
    }

    let Some((active_base, manifest_bytes, remote_manifest)) = fetched_manifest else {
        return Err(last_err);
    };

    let (
        current_version,
        current_origin,
        current_game,
        current_items,
        current_locales,
        current_checksums,
    ) = {
        let dict = state.dict.lock().map_err(|e| e.to_string())?;
        (
            dict.manifest.pack_version.clone(),
            dict.origin,
            dict.manifest.game_version.clone(),
            dict.manifest.item_count,
            dict.manifest.locales.len(),
            dict.manifest.checksums_sha256.clone(),
        )
    };

    let version_cmp = compare_pack_versions(&remote_manifest.pack_version, &current_version);
    let checksums_changed = remote_manifest.checksums_sha256 != current_checksums;
    let is_up_to_date = !force.unwrap_or(false)
        && (version_cmp.is_lt()
            || (version_cmp.is_eq()
                && !checksums_changed
                && remote_manifest.item_count <= current_items));

    if is_up_to_date {
        return Ok(DictUpdateSummary {
            pack_version: current_version,
            game_version: current_game,
            item_count: current_items,
            locales_count: current_locales,
            origin: current_origin,
            backfilled_records: 0,
            already_up_to_date: true,
        });
    }

    let mut files = BTreeMap::new();
    for rel in remote_manifest.checksums_sha256.keys() {
        let file_url = format!("{active_base}/{rel}");
        let resp = client
            .get(&file_url)
            .send()
            .await
            .map_err(|e| format!("failed to download {rel}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "download of {rel} failed with HTTP {}",
                resp.status()
            ));
        }
        let body = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
        files.insert(rel.clone(), body);
    }

    let installed = DictPack::install_verified_pack(&state.dict_dir, &manifest_bytes, &files)
        .map_err(|e| e.to_string())?;

    let backfilled = {
        let store = state.store.lock().map_err(|e| e.to_string())?;
        backfill_store_with_dict(&store, &installed)?
    };

    let summary = DictUpdateSummary {
        pack_version: installed.manifest.pack_version.clone(),
        game_version: installed.manifest.game_version.clone(),
        item_count: installed.manifest.item_count,
        locales_count: installed.manifest.locales.len(),
        origin: installed.origin,
        backfilled_records: backfilled,
        already_up_to_date: false,
    };

    {
        let mut dict_guard = state.dict.lock().map_err(|e| e.to_string())?;
        *dict_guard = installed;
    }

    Ok(summary)
}

#[tauri::command]
fn import_dict_pack_dir(
    source_dir: String,
    state: State<'_, AppState>,
) -> Result<DictUpdateSummary, String> {
    let installed = DictPack::install_from_local_dir(&PathBuf::from(source_dir), &state.dict_dir)
        .map_err(|e| e.to_string())?;

    let backfilled = {
        let store = state.store.lock().map_err(|e| e.to_string())?;
        backfill_store_with_dict(&store, &installed)?
    };

    let summary = DictUpdateSummary {
        pack_version: installed.manifest.pack_version.clone(),
        game_version: installed.manifest.game_version.clone(),
        item_count: installed.manifest.item_count,
        locales_count: installed.manifest.locales.len(),
        origin: installed.origin,
        backfilled_records: backfilled,
        already_up_to_date: false,
    };

    {
        let mut dict_guard = state.dict.lock().map_err(|e| e.to_string())?;
        *dict_guard = installed;
    }

    Ok(summary)
}

#[tauri::command]
fn list_profiles(state: State<'_, AppState>) -> Result<Vec<ProfileMeta>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.list_profiles().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profile_summaries(state: State<'_, AppState>) -> Result<Vec<ProfileSummary>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.list_profile_summaries().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_profile(meta: ProfileMeta, state: State<'_, AppState>) -> Result<ProfileMeta, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let doc = store.create_profile(meta).map_err(|e| e.to_string())?;
    Ok(doc.profile)
}

#[tauri::command]
fn update_profile(meta: ProfileMeta, state: State<'_, AppState>) -> Result<ProfileMeta, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.update_profile(meta).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ProfileSummary>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.delete_profile(&profile_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profile_overview(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<ProfileOverview, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let doc = store.load_profile(&profile_id).map_err(|e| e.to_string())?;
    let featured = dict.featured_arc_ids();
    let rules = dict.rules_by_pool();
    let occurrences = dict.occurrence_infos();
    Ok(compute_overview_with_rules_and_occurrences(
        &doc,
        &featured,
        &rules,
        &occurrences,
    ))
}

#[tauri::command]
fn get_pool_records(
    profile_id: String,
    pool_group: PoolGroup,
    state: State<'_, AppState>,
) -> Result<Vec<GachaRecord>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let doc = store.load_profile(&profile_id).map_err(|e| e.to_string())?;
    Ok(doc.pools.get(&pool_group).cloned().unwrap_or_default())
}

fn merge_decoded_pcap(
    profile_id: &str,
    decoded: PcapDecodeResult,
    store: &LocalStore,
) -> Result<PcapImportSummary, String> {
    let mut pools_merged = BTreeMap::new();
    let mut total_added = 0usize;
    let mut total_duplicates = 0usize;

    for (pg, records) in decoded.pools {
        if records.is_empty() {
            continue;
        }
        let (_, report) = store
            .merge_into_profile(profile_id, pg, &records)
            .map_err(|e| e.to_string())?;
        total_added += report.added_count;
        total_duplicates += report.duplicate_count;
        pools_merged.insert(pg, report);
    }

    Ok(PcapImportSummary {
        capture_format: decoded.capture_format.as_str().to_string(),
        total_packets: decoded.total_packets,
        udp_datagrams: decoded.udp_datagrams,
        pools_merged,
        total_added,
        total_duplicates,
        warnings: decoded.warnings,
    })
}

#[tauri::command]
fn import_pcap_file(
    profile_id: String,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<PcapImportSummary, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let decoded =
        decode_capture_file(&PathBuf::from(file_path), &dict).map_err(|e| e.to_string())?;
    drop(dict);

    let store = state.store.lock().map_err(|e| e.to_string())?;
    merge_decoded_pcap(&profile_id, decoded, &store)
}

#[tauri::command]
fn import_pcap_bytes(
    profile_id: String,
    bytes: Vec<u8>,
    state: State<'_, AppState>,
) -> Result<PcapImportSummary, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let decoded = decode_capture_bytes(&bytes, &dict).map_err(|e| e.to_string())?;
    drop(dict);

    let store = state.store.lock().map_err(|e| e.to_string())?;
    merge_decoded_pcap(&profile_id, decoded, &store)
}

#[tauri::command]
fn import_json_content(
    profile_id: String,
    raw_json: String,
    state: State<'_, AppState>,
) -> Result<ImportSummary, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let batch = import_json_str(&raw_json, &dict).map_err(|e| e.to_string())?;
    drop(dict);

    let store = state.store.lock().map_err(|e| e.to_string())?;
    let mut pools_merged = BTreeMap::new();
    let mut total_added = 0usize;
    let mut total_duplicates = 0usize;

    for (pg, records) in batch.pools {
        if records.is_empty() {
            continue;
        }
        let (_, report) = store
            .merge_into_profile(&profile_id, pg, &records)
            .map_err(|e| e.to_string())?;
        total_added += report.added_count;
        total_duplicates += report.duplicate_count;
        pools_merged.insert(pg, report);
    }

    Ok(ImportSummary {
        detected_format: batch.detected_format.to_string(),
        pools_merged,
        total_added,
        total_duplicates,
    })
}

#[tauri::command]
fn export_profile_file(
    profile_id: String,
    format: String,
    locale: String,
    out_path: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let doc = store.load_profile(&profile_id).map_err(|e| e.to_string())?;
    let path = PathBuf::from(out_path);

    match format.as_str() {
        "json" => export_native_json(&doc, &path).map_err(|e| e.to_string()),
        "csv" => export_csv(&doc, &dict, &locale, &path).map_err(|e| e.to_string()),
        "xlsx" => export_xlsx(&doc, &dict, &locale, &path).map_err(|e| e.to_string()),
        other => Err(format!("unsupported export format: {other}")),
    }
}

#[tauri::command]
fn list_backups(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<BackupEntry>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.list_backups(&profile_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_all_backups(state: State<'_, AppState>) -> Result<Vec<BackupEntry>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.list_all_backups().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_manual_backup(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<BackupEntry>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store
        .create_manual_backup(&profile_id)
        .map_err(|e| e.to_string())?;
    store.list_all_backups().map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_backup(filename: String, state: State<'_, AppState>) -> Result<ProfileMeta, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let doc = store
        .restore_backup_by_filename(&filename)
        .map_err(|e| e.to_string())?;
    Ok(doc.profile)
}

#[tauri::command]
fn delete_backup(filename: String, state: State<'_, AppState>) -> Result<Vec<BackupEntry>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.delete_backup(&filename).map_err(|e| e.to_string())?;
    store.list_all_backups().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_share_image(png_base64: String, out_path: String) -> Result<(), String> {
    let trimmed = png_base64
        .trim()
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(png_base64.trim());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|e| format!("invalid base64 PNG data: {e}"))?;
    const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < PNG_MAGIC.len() || &bytes[..8] != PNG_MAGIC {
        return Err("invalid PNG header".to_string());
    }
    let path = PathBuf::from(&out_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn get_item_icons(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, String> {
    let lookups: Vec<(String, String)> = {
        let dict = state.dict.lock().map_err(|e| e.to_string())?;
        item_ids
            .into_iter()
            .filter_map(|id| {
                let rel = dict.item_icon_path(&id)?.to_string();
                Some((id, rel))
            })
            .collect()
    };
    Ok(state.icon_cache.get_icons(lookups).await)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("userData"));
            let dict_dir = data_dir.join("dict-pack");
            let icon_cache = NteIconCache::new(&data_dir);
            let store = LocalStore::new(&data_dir)?;
            if store.list_profiles()?.is_empty() {
                let _ = store.create_profile(ProfileMeta {
                    profile_id: "default".to_string(),
                    uid: None,
                    label: "Default".to_string(),
                    region: None,
                    timezone_offset: "+08:00".to_string(),
                });
            }
            let dict = DictPack::load_best(&dict_dir)?;
            let _ = backfill_store_with_dict(&store, &dict);
            app.manage(AppState {
                store: Mutex::new(store),
                dict: Mutex::new(dict),
                dict_dir,
                icon_cache,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_localized_items,
            get_localized_banners,
            update_dict_pack_online,
            import_dict_pack_dir,
            list_profiles,
            list_profile_summaries,
            create_profile,
            update_profile,
            delete_profile,
            get_profile_overview,
            get_pool_records,
            import_pcap_file,
            import_pcap_bytes,
            import_json_content,
            export_profile_file,
            list_backups,
            list_all_backups,
            create_manual_backup,
            restore_backup,
            delete_backup,
            save_share_image,
            get_item_icons,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NTE Gacha Export");
}

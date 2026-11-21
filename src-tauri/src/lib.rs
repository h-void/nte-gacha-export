use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use nte_core::{
    GachaRecord, MergeReport, PoolGroup, ProfileMeta, ProfileOverview, Rarity, compute_overview,
};
use nte_dict::{DictManifest, DictPack, MatchCandidate, OcrContextDetection};
use nte_export::{export_csv, export_native_json, export_xlsx, import_json_str};
use nte_store::{BackupEntry, LocalStore};
use serde::Serialize;
use tauri::{Manager, State};

pub struct AppState {
    pub store: Mutex<LocalStore>,
    pub dict: Mutex<DictPack>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub dict_manifest: DictManifest,
    pub supported_locales: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportSummary {
    pub detected_format: String,
    pub pools_merged: BTreeMap<PoolGroup, MergeReport>,
    pub total_added: usize,
    pub total_duplicates: usize,
}

#[tauri::command]
fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        dict_manifest: dict.manifest.clone(),
        supported_locales: dict.manifest.locales.clone(),
    })
}

#[tauri::command]
fn list_profiles(state: State<'_, AppState>) -> Result<Vec<ProfileMeta>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    store.list_profiles().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_profile(meta: ProfileMeta, state: State<'_, AppState>) -> Result<ProfileMeta, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let doc = store.create_profile(meta).map_err(|e| e.to_string())?;
    Ok(doc.profile)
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
    Ok(compute_overview(&doc, &featured))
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
fn match_ocr_candidate(
    locale: String,
    raw_text: String,
    pool_filter: Option<PoolGroup>,
    rarity_filter: Option<Rarity>,
    state: State<'_, AppState>,
) -> Result<Vec<MatchCandidate>, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    dict.match_ocr_item(&locale, &raw_text, pool_filter, rarity_filter, 5)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn detect_ocr_context(
    texts: Vec<String>,
    state: State<'_, AppState>,
) -> Result<OcrContextDetection, String> {
    let dict = state.dict.lock().map_err(|e| e.to_string())?;
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    Ok(dict.detect_ocr_context(&refs))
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
            let dict = DictPack::load_bundled()?;
            app.manage(AppState {
                store: Mutex::new(store),
                dict: Mutex::new(dict),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            list_profiles,
            create_profile,
            get_profile_overview,
            get_pool_records,
            import_json_content,
            export_profile_file,
            list_backups,
            match_ocr_candidate,
            detect_ocr_context,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NTE Gacha Export");
}

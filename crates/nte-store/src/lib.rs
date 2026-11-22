use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use nte_core::{
    GachaDocument, GachaRecord, MergeReport, PoolGroup, ProfileMeta, Rarity, merge_pool_records,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const MAX_BACKUPS_PER_PROFILE: usize = 20;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid profile id: {0}")]
    InvalidProfileId(String),
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error("invalid backup filename: {0}")]
    InvalidBackupFile(String),
    #[error("backup not found: {0}")]
    BackupNotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    Auto,
    Manual,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    pub filename: String,
    pub profile_id: String,
    pub kind: BackupKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub created_at: String,
    pub size_bytes: u64,
    pub total_pulls: usize,
    pub s_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    pub profile: ProfileMeta,
    pub total_pulls: usize,
    pub s_count: usize,
    pub updated_at: String,
}

fn count_doc_stats(doc: &GachaDocument) -> (usize, usize) {
    let mut total_pulls = 0usize;
    let mut s_count = 0usize;
    for records in doc.pools.values() {
        for rec in records {
            if rec.counts_as_pull {
                total_pulls += 1;
                if rec.rarity == Rarity::S {
                    s_count += 1;
                }
            }
        }
    }
    (total_pulls, s_count)
}

#[derive(Debug, Clone)]
pub struct LocalStore {
    root: PathBuf,
}

impl LocalStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root = root.into();
        fs::create_dir_all(root.join("profiles"))?;
        fs::create_dir_all(root.join("backups"))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn validate_id(profile_id: &str) -> Result<(), StoreError> {
        let valid = !profile_id.is_empty()
            && profile_id.len() <= 64
            && profile_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if valid {
            Ok(())
        } else {
            Err(StoreError::InvalidProfileId(profile_id.to_string()))
        }
    }

    fn validate_backup_filename(filename: &str) -> Result<(), StoreError> {
        if filename.is_empty()
            || !filename.ends_with(".json")
            || filename.contains('/')
            || filename.contains('\\')
            || filename.contains("..")
        {
            return Err(StoreError::InvalidBackupFile(filename.to_string()));
        }
        Ok(())
    }

    fn profile_path(&self, profile_id: &str) -> Result<PathBuf, StoreError> {
        Self::validate_id(profile_id)?;
        Ok(self
            .root
            .join("profiles")
            .join(format!("{profile_id}.json")))
    }

    pub fn list_profiles(&self) -> Result<Vec<ProfileMeta>, StoreError> {
        let mut profiles = Vec::new();
        for entry in fs::read_dir(self.root.join("profiles"))? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let bytes = fs::read(&path)?;
            let doc: GachaDocument = serde_json::from_slice(&bytes)?;
            profiles.push(doc.profile);
        }
        profiles.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        Ok(profiles)
    }

    pub fn list_profile_summaries(&self) -> Result<Vec<ProfileSummary>, StoreError> {
        let mut summaries = Vec::new();
        for entry in fs::read_dir(self.root.join("profiles"))? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let bytes = fs::read(&path)?;
            let doc: GachaDocument = serde_json::from_slice(&bytes)?;
            let (total_pulls, s_count) = count_doc_stats(&doc);
            summaries.push(ProfileSummary {
                profile: doc.profile,
                total_pulls,
                s_count,
                updated_at: doc.exported_at,
            });
        }
        summaries.sort_by(|a, b| a.profile.profile_id.cmp(&b.profile.profile_id));
        Ok(summaries)
    }

    pub fn load_profile(&self, profile_id: &str) -> Result<GachaDocument, StoreError> {
        let path = self.profile_path(profile_id)?;
        if !path.exists() {
            return Err(StoreError::ProfileNotFound(profile_id.to_string()));
        }
        let bytes = fs::read(&path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn create_profile(&self, meta: ProfileMeta) -> Result<GachaDocument, StoreError> {
        let path = self.profile_path(&meta.profile_id)?;
        if path.exists() {
            return self.load_profile(&meta.profile_id);
        }
        let doc = GachaDocument::empty(meta, Utc::now().to_rfc3339());
        self.save_profile(&doc)?;
        Ok(doc)
    }

    /// Updates a profile's metadata (label, UID, region, timezone) while preserving all records.
    pub fn update_profile(&self, meta: ProfileMeta) -> Result<ProfileMeta, StoreError> {
        let mut doc = self.load_profile(&meta.profile_id)?;
        doc.profile = meta.clone();
        self.save_profile(&doc)?;
        Ok(meta)
    }

    /// Deletes a profile after saving a `deleted-` recovery snapshot.
    /// If no profiles remain afterwards, recreates a fresh `"default"` profile so the app stays valid.
    pub fn delete_profile(&self, profile_id: &str) -> Result<Vec<ProfileSummary>, StoreError> {
        let path = self.profile_path(profile_id)?;
        if !path.exists() {
            return Err(StoreError::ProfileNotFound(profile_id.to_string()));
        }
        let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        let backup_name = format!("deleted-{profile_id}-{stamp}.json");
        let backup_path = self.root.join("backups").join(&backup_name);
        fs::copy(&path, &backup_path)?;
        fs::remove_file(&path)?;

        let mut remaining = self.list_profile_summaries()?;
        if remaining.is_empty() {
            let _ = self.create_profile(ProfileMeta {
                profile_id: "default".to_string(),
                uid: None,
                label: "Default".to_string(),
                region: None,
                timezone_offset: "+08:00".to_string(),
            })?;
            remaining = self.list_profile_summaries()?;
        }
        Ok(remaining)
    }

    /// Atomically writes a profile document, creating a rolling pre-write backup if it already exists.
    pub fn save_profile(&self, doc: &GachaDocument) -> Result<(), StoreError> {
        let path = self.profile_path(&doc.profile.profile_id)?;
        if path.exists() {
            self.create_backup(&doc.profile.profile_id, &path)?;
        }

        let mut updated = doc.clone();
        updated.exported_at = Utc::now().to_rfc3339();
        let bytes = serde_json::to_vec_pretty(&updated)?;

        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn merge_into_profile(
        &self,
        profile_id: &str,
        pool_group: PoolGroup,
        incoming: &[GachaRecord],
    ) -> Result<(GachaDocument, MergeReport), StoreError> {
        let mut doc = self.load_profile(profile_id)?;
        let existing = doc.pools.get(&pool_group).cloned().unwrap_or_default();
        let (merged, report) = merge_pool_records(&existing, incoming);
        doc.pools.insert(pool_group, merged);
        self.save_profile(&doc)?;
        Ok((doc, report))
    }

    fn create_backup(&self, profile_id: &str, src: &Path) -> Result<(), StoreError> {
        let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        let backup_name = format!("{profile_id}-{stamp}.json");
        let backup_path = self.root.join("backups").join(&backup_name);
        fs::copy(src, &backup_path)?;
        self.prune_backups(profile_id)?;
        Ok(())
    }

    pub fn create_manual_backup(&self, profile_id: &str) -> Result<BackupEntry, StoreError> {
        let path = self.profile_path(profile_id)?;
        if !path.exists() {
            return Err(StoreError::ProfileNotFound(profile_id.to_string()));
        }
        let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        let backup_name = format!("manual-{profile_id}-{stamp}.json");
        let backup_path = self.root.join("backups").join(&backup_name);
        fs::copy(&path, &backup_path)?;
        self.inspect_backup_file(&backup_path)
    }

    fn prune_backups(&self, profile_id: &str) -> Result<(), StoreError> {
        let prefix = format!("{profile_id}-");
        let mut files: Vec<PathBuf> = fs::read_dir(self.root.join("backups"))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    n.starts_with(&prefix)
                        && !n.starts_with("manual-")
                        && !n.starts_with("deleted-")
                        && n.ends_with(".json")
                })
            })
            .collect();
        files.sort();
        while files.len() > MAX_BACKUPS_PER_PROFILE {
            let oldest = files.remove(0);
            let _ = fs::remove_file(oldest);
        }
        Ok(())
    }

    fn inspect_backup_file(&self, path: &Path) -> Result<BackupEntry, StoreError> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let meta = fs::metadata(path)?;
        let (kind, rest) = if let Some(stripped) = name.strip_prefix("manual-") {
            (BackupKind::Manual, stripped)
        } else if let Some(stripped) = name.strip_prefix("deleted-") {
            (BackupKind::Deleted, stripped)
        } else {
            (BackupKind::Auto, name.as_str())
        };
        let stem = rest.trim_end_matches(".json");
        let (fallback_profile_id, created_at) = match stem.rsplit_once('-') {
            Some((pid, stamp)) => (pid.to_string(), stamp.to_string()),
            None => (stem.to_string(), String::new()),
        };

        let bytes = fs::read(path)?;
        let parsed: Option<GachaDocument> = serde_json::from_slice(&bytes).ok();
        let (profile_id, label, uid, total_pulls, s_count) = match parsed {
            Some(doc) => {
                let (pulls, s) = count_doc_stats(&doc);
                (
                    doc.profile.profile_id,
                    Some(doc.profile.label),
                    doc.profile.uid,
                    pulls,
                    s,
                )
            }
            None => (fallback_profile_id, None, None, 0, 0),
        };

        Ok(BackupEntry {
            filename: name,
            profile_id,
            kind,
            label,
            uid,
            created_at,
            size_bytes: meta.len(),
            total_pulls,
            s_count,
        })
    }

    pub fn list_all_backups(&self) -> Result<Vec<BackupEntry>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join("backups"))? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Ok(info) = self.inspect_backup_file(&path) {
                out.push(info);
            }
        }
        out.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.filename.cmp(&a.filename))
        });
        Ok(out)
    }

    pub fn list_backups(&self, profile_id: &str) -> Result<Vec<BackupEntry>, StoreError> {
        Self::validate_id(profile_id)?;
        let all = self.list_all_backups()?;
        Ok(all
            .into_iter()
            .filter(|b| b.profile_id == profile_id)
            .collect())
    }

    pub fn restore_backup(
        &self,
        profile_id: &str,
        filename: &str,
    ) -> Result<GachaDocument, StoreError> {
        Self::validate_id(profile_id)?;
        Self::validate_backup_filename(filename)?;
        let doc = self.restore_backup_by_filename(filename)?;
        if doc.profile.profile_id != profile_id {
            return Err(StoreError::InvalidProfileId(filename.to_string()));
        }
        Ok(doc)
    }

    /// Restores any valid backup snapshot (auto, manual, or previously deleted profile).
    /// If the target profile already exists, `save_profile` creates a pre-restore safety backup first.
    pub fn restore_backup_by_filename(&self, filename: &str) -> Result<GachaDocument, StoreError> {
        Self::validate_backup_filename(filename)?;
        let backup_path = self.root.join("backups").join(filename);
        if !backup_path.exists() {
            return Err(StoreError::BackupNotFound(filename.to_string()));
        }
        let bytes = fs::read(&backup_path)?;
        let doc: GachaDocument = serde_json::from_slice(&bytes)?;
        Self::validate_id(&doc.profile.profile_id)?;
        self.save_profile(&doc)?;
        Ok(doc)
    }

    pub fn delete_backup(&self, filename: &str) -> Result<(), StoreError> {
        Self::validate_backup_filename(filename)?;
        let backup_path = self.root.join("backups").join(filename);
        if !backup_path.exists() {
            return Err(StoreError::BackupNotFound(filename.to_string()));
        }
        fs::remove_file(&backup_path)?;
        Ok(())
    }

    /// Backfills unknown/non-canonical item metadata across all stored profiles using `resolver`,
    /// saving only profiles with changed records (each protected by a pre-write backup).
    pub fn backfill_all_profiles<F>(&self, resolver: F) -> Result<usize, StoreError>
    where
        F: Fn(&str) -> Option<(String, nte_core::ItemCategory, nte_core::Rarity, String)>,
    {
        let mut total_updated = 0usize;
        for profile in self.list_profiles()? {
            let mut doc = self.load_profile(&profile.profile_id)?;
            let updated = nte_core::backfill_document_metadata(&mut doc, &resolver);
            if updated > 0 {
                self.save_profile(&doc)?;
                total_updated += updated;
            }
        }
        Ok(total_updated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nte_core::{ItemCategory, Rarity, RecordSource, RollType, SourceMethod};
    use tempfile::TempDir;

    #[test]
    fn atomic_save_creates_rolling_backup_and_restores() {
        let dir = TempDir::new().unwrap();
        let store = LocalStore::new(dir.path()).unwrap();
        let meta = ProfileMeta {
            profile_id: "main".to_string(),
            uid: Some("10001".to_string()),
            label: "Main".to_string(),
            region: Some("CN".to_string()),
            timezone_offset: "+08:00".to_string(),
        };
        store.create_profile(meta).unwrap();
        assert_eq!(store.list_profiles().unwrap().len(), 1);

        let rec = GachaRecord {
            record_id: String::new(),
            pool_group: PoolGroup::LimitedCharacter,
            banner_id: None,
            occurrence_id: None,
            obtained_at: "2026-05-01 12:00:00".to_string(),
            event_ordinal: 0,
            item_id: "1003".to_string(),
            raw_name: "早雾".to_string(),
            category: ItemCategory::Character,
            rarity: Rarity::S,
            quantity: 1,
            roll_type: RollType::Dice,
            roll_points: Some(5),
            counts_as_pull: true,
            source: RecordSource {
                method: SourceMethod::Manual,
                locale: Some("zh-Hans".to_string()),
            },
        };
        let (doc, report) = store
            .merge_into_profile("main", PoolGroup::LimitedCharacter, &[rec])
            .unwrap();
        assert_eq!(report.added_count, 1);
        assert_eq!(doc.pools[&PoolGroup::LimitedCharacter].len(), 1);

        let backups = store.list_backups("main").unwrap();
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].kind, BackupKind::Auto);
        assert_eq!(backups[0].total_pulls, 0);

        // Restoring the pre-merge backup returns to 0 records.
        let restored = store.restore_backup("main", &backups[0].filename).unwrap();
        assert_eq!(restored.pools[&PoolGroup::LimitedCharacter].len(), 0);
    }

    #[test]
    fn supports_profile_update_delete_manual_snapshot_and_deleted_profile_recovery() {
        let dir = TempDir::new().unwrap();
        let store = LocalStore::new(dir.path()).unwrap();
        store
            .create_profile(ProfileMeta {
                profile_id: "alt-eu".to_string(),
                uid: Some("90001".to_string()),
                label: "Alt EU".to_string(),
                region: Some("EU".to_string()),
                timezone_offset: "+01:00".to_string(),
            })
            .unwrap();

        let rec = GachaRecord {
            record_id: String::new(),
            pool_group: PoolGroup::LimitedCharacter,
            banner_id: Some("CardPool_Character".to_string()),
            occurrence_id: None,
            obtained_at: "2026-06-01 12:00:00".to_string(),
            event_ordinal: 0,
            item_id: "1010".to_string(),
            raw_name: "Nanali".to_string(),
            category: ItemCategory::Character,
            rarity: Rarity::S,
            quantity: 1,
            roll_type: RollType::Dice,
            roll_points: Some(6),
            counts_as_pull: true,
            source: RecordSource {
                method: SourceMethod::Manual,
                locale: Some("en".to_string()),
            },
        };
        store
            .merge_into_profile("alt-eu", PoolGroup::LimitedCharacter, &[rec])
            .unwrap();

        // Update profile metadata without losing records.
        store
            .update_profile(ProfileMeta {
                profile_id: "alt-eu".to_string(),
                uid: Some("90001".to_string()),
                label: "Alt Europe Main".to_string(),
                region: Some("EU".to_string()),
                timezone_offset: "+02:00".to_string(),
            })
            .unwrap();
        let summaries = store.list_profile_summaries().unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].profile.label, "Alt Europe Main");
        assert_eq!(summaries[0].total_pulls, 1);
        assert_eq!(summaries[0].s_count, 1);

        // Create manual snapshot.
        let snap = store.create_manual_backup("alt-eu").unwrap();
        assert_eq!(snap.kind, BackupKind::Manual);
        assert_eq!(snap.total_pulls, 1);
        assert_eq!(snap.s_count, 1);

        // Path traversal must be rejected.
        assert!(matches!(
            store.restore_backup_by_filename("../profiles/alt-eu.json"),
            Err(StoreError::InvalidBackupFile(_))
        ));

        // Delete profile -> creates deleted- snapshot and auto-recreates "default".
        let remaining = store.delete_profile("alt-eu").unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].profile.profile_id, "default");

        let all_backups = store.list_all_backups().unwrap();
        let deleted_snap = all_backups
            .iter()
            .find(|b| b.kind == BackupKind::Deleted && b.profile_id == "alt-eu")
            .expect("deleted backup should exist");
        assert_eq!(deleted_snap.total_pulls, 1);

        // One-click restore deleted profile!
        let restored = store
            .restore_backup_by_filename(&deleted_snap.filename)
            .unwrap();
        assert_eq!(restored.profile.profile_id, "alt-eu");
        assert_eq!(restored.profile.label, "Alt Europe Main");
        assert_eq!(restored.pools[&PoolGroup::LimitedCharacter].len(), 1);

        // Delete a backup snapshot cleanly.
        store.delete_backup(&snap.filename).unwrap();
        assert!(
            !store
                .list_all_backups()
                .unwrap()
                .iter()
                .any(|b| b.filename == snap.filename)
        );
    }

    #[test]
    fn backfills_unknown_records_when_dictionary_updates() {
        let dir = TempDir::new().unwrap();
        let store = LocalStore::new(dir.path()).unwrap();
        store
            .create_profile(ProfileMeta {
                profile_id: "p1".to_string(),
                uid: None,
                label: "P1".to_string(),
                region: None,
                timezone_offset: "+08:00".to_string(),
            })
            .unwrap();

        let unknown_rec = GachaRecord {
            record_id: String::new(),
            pool_group: PoolGroup::LimitedCharacter,
            banner_id: None,
            occurrence_id: None,
            obtained_at: "2026-12-01 10:00:00".to_string(),
            event_ordinal: 0,
            item_id: "new_char_9999".to_string(),
            raw_name: "new_char_9999".to_string(),
            category: ItemCategory::Unknown,
            rarity: Rarity::Unknown,
            quantity: 1,
            roll_type: RollType::Dice,
            roll_points: Some(6),
            counts_as_pull: true,
            source: RecordSource {
                method: SourceMethod::OfflinePcap,
                locale: None,
            },
        };
        store
            .merge_into_profile("p1", PoolGroup::LimitedCharacter, &[unknown_rec])
            .unwrap();

        let original_id = store.load_profile("p1").unwrap().pools[&PoolGroup::LimitedCharacter][0]
            .record_id
            .clone();

        let updated = store
            .backfill_all_profiles(|id| {
                if id.eq_ignore_ascii_case("new_char_9999") {
                    Some((
                        "New_Char_9999".to_string(),
                        ItemCategory::Character,
                        Rarity::S,
                        "Future Hero".to_string(),
                    ))
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(updated, 1);

        let loaded = store.load_profile("p1").unwrap();
        let rec = &loaded.pools[&PoolGroup::LimitedCharacter][0];
        assert_eq!(rec.record_id, original_id);
        assert_eq!(rec.item_id, "New_Char_9999");
        assert_eq!(rec.category, ItemCategory::Character);
        assert_eq!(rec.rarity, Rarity::S);
        assert_eq!(rec.raw_name, "Future Hero");
    }
}

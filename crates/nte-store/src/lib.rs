use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use nte_core::{
    GachaDocument, GachaRecord, MergeReport, PoolGroup, ProfileMeta, merge_pool_records,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    pub filename: String,
    pub created_at: String,
    pub size_bytes: u64,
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

    fn prune_backups(&self, profile_id: &str) -> Result<(), StoreError> {
        let prefix = format!("{profile_id}-");
        let mut files: Vec<PathBuf> = fs::read_dir(self.root.join("backups"))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json"))
            })
            .collect();
        files.sort();
        while files.len() > MAX_BACKUPS_PER_PROFILE {
            let oldest = files.remove(0);
            let _ = fs::remove_file(oldest);
        }
        Ok(())
    }

    pub fn list_backups(&self, profile_id: &str) -> Result<Vec<BackupEntry>, StoreError> {
        Self::validate_id(profile_id)?;
        let prefix = format!("{profile_id}-");
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join("backups"))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with(&prefix) || !name.ends_with(".json") {
                continue;
            }
            let meta = entry.metadata()?;
            let created_at = name
                .trim_start_matches(&prefix)
                .trim_end_matches(".json")
                .to_string();
            out.push(BackupEntry {
                filename: name,
                created_at,
                size_bytes: meta.len(),
            });
        }
        out.sort_by(|a, b| b.filename.cmp(&a.filename));
        Ok(out)
    }

    pub fn restore_backup(
        &self,
        profile_id: &str,
        filename: &str,
    ) -> Result<GachaDocument, StoreError> {
        Self::validate_id(profile_id)?;
        let prefix = format!("{profile_id}-");
        if !filename.starts_with(&prefix) || filename.contains('/') || filename.contains('\\') {
            return Err(StoreError::InvalidProfileId(filename.to_string()));
        }
        let backup_path = self.root.join("backups").join(filename);
        let bytes = fs::read(&backup_path)?;
        let doc: GachaDocument = serde_json::from_slice(&bytes)?;
        self.save_profile(&doc)?;
        Ok(doc)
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
                confidence: Some(1.0),
                reviewed: true,
            },
        };
        let (doc, report) = store
            .merge_into_profile("main", PoolGroup::LimitedCharacter, &[rec])
            .unwrap();
        assert_eq!(report.added_count, 1);
        assert_eq!(doc.pools[&PoolGroup::LimitedCharacter].len(), 1);

        let backups = store.list_backups("main").unwrap();
        assert_eq!(backups.len(), 1);

        // Restoring the pre-merge backup returns to 0 records.
        let restored = store.restore_backup("main", &backups[0].filename).unwrap();
        assert_eq!(restored.pools[&PoolGroup::LimitedCharacter].len(), 0);
    }
}

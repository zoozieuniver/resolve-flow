use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{info, warn};

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupManifest {
    pub id: String,
    pub original_path: PathBuf,
    pub backup_filename: String,
    pub timestamp: DateTime<Utc>,
    pub file_size_bytes: u64,
}

pub struct TrashManager {
    trash_dir: PathBuf,
}

impl TrashManager {
    pub fn new(trash_dir: PathBuf) -> Result<Self> {
        if !trash_dir.exists() {
            fs::create_dir_all(&trash_dir)
                .with_context(|| format!("Failed to create trash dir: {}", trash_dir.display()))?;
        }
        Ok(Self { trash_dir })
    }

    pub fn backup_original(&self, original_path: &Path) -> Result<PathBuf> {
        if !original_path.exists() {
            anyhow::bail!("File does not exist: {}", original_path.display());
        }

        let file_size = fs::metadata(original_path)?.len();
        let filename = original_path
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("Invalid file name"))?
            .to_string_lossy();

        let id = format!("{}_{}", Utc::now().format("%Y%m%d_%H%M%S"), filename);
        let backup_file_name = format!("{}.bak", id);
        let backup_path = self.trash_dir.join(&backup_file_name);
        let manifest_path = self.trash_dir.join(format!("{}.json", id));

        fs::rename(original_path, &backup_path).or_else(|_| {
            fs::copy(original_path, &backup_path)?;
            fs::remove_file(original_path)?;
            Ok::<(), std::io::Error>(())
        })?;

        let manifest = BackupManifest {
            id: id.clone(),
            original_path: original_path.to_path_buf(),
            backup_filename: backup_file_name,
            timestamp: Utc::now(),
            file_size_bytes: file_size,
        };

        let json = serde_json::to_string_pretty(&manifest)?;
        fs::write(&manifest_path, json)?;

        info!(
            "Safely backed up original file to trash: {} -> {}",
            original_path.display(),
            backup_path.display()
        );

        Ok(backup_path)
    }

    pub fn list_backups(&self) -> Result<Vec<BackupManifest>> {
        let mut manifests = Vec::new();
        if !self.trash_dir.exists() {
            return Ok(manifests);
        }

        for entry in fs::read_dir(&self.trash_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(manifest) = serde_json::from_str::<BackupManifest>(&content) {
                        manifests.push(manifest);
                    }
                }
            }
        }

        manifests.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(manifests)
    }

    pub fn restore_backup(&self, id_query: &str) -> Result<PathBuf> {
        let manifests = self.list_backups()?;
        let target = manifests
            .into_iter()
            .find(|m| m.id.contains(id_query) || m.backup_filename.contains(id_query))
            .ok_or_else(|| anyhow::anyhow!("No backup matching query: {}", id_query))?;

        let backup_path = self.trash_dir.join(&target.backup_filename);
        let manifest_path = self.trash_dir.join(format!("{}.json", target.id));

        if !backup_path.exists() {
            anyhow::bail!("Backup file missing at {}", backup_path.display());
        }

        if let Some(parent) = target.original_path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::rename(&backup_path, &target.original_path).or_else(|_| {
            fs::copy(&backup_path, &target.original_path)?;
            fs::remove_file(&backup_path)?;
            Ok::<(), std::io::Error>(())
        })?;

        let _ = fs::remove_file(manifest_path);

        info!(
            "Restored backup {} to {}",
            target.id,
            target.original_path.display()
        );

        Ok(target.original_path)
    }

    pub fn purge_trash(&self) -> Result<usize> {
        let mut count = 0;
        if !self.trash_dir.exists() {
            return Ok(0);
        }

        for entry in fs::read_dir(&self.trash_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Err(e) = fs::remove_file(&path) {
                    warn!("Failed to delete trash file {}: {}", path.display(), e);
                } else {
                    count += 1;
                }
            }
        }

        info!("Purged {} files from trash backup directory", count);
        Ok(count)
    }
}

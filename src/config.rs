use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub backup: BackupConfig,
    pub ingest: FolderWatchConfig,
    pub export: FolderWatchConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub ffmpeg_threads: usize,
    pub ffmpeg_path: String,
    pub enable_notifications: bool,
    pub autostart_watcher_daemon: bool,
    pub log_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupConfig {
    pub delete_original_after_transcode: bool,
    pub trash_dir: String,
    pub auto_purge_days: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderWatchConfig {
    pub watch_dir: String,
    pub output_dir: String,
    pub preset: String,
    pub output_extension: String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            ffmpeg_threads: 4,
            ffmpeg_path: "ffmpeg".to_string(),
            enable_notifications: true,
            autostart_watcher_daemon: true,
            log_level: "info".to_string(),
        }
    }
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            delete_original_after_transcode: true,
            trash_dir: "./.resolve-flow-trash".to_string(),
            auto_purge_days: 7,
        }
    }
}

impl Default for FolderWatchConfig {
    fn default() -> Self {
        Self {
            watch_dir: "~/Videos/Resolve/Ingest_Input".to_string(),
            output_dir: "~/Videos/Resolve/Ingest_Ready".to_string(),
            preset: "prores_422".to_string(),
            output_extension: "mov".to_string(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            backup: BackupConfig::default(),
            ingest: FolderWatchConfig {
                watch_dir: "~/Videos/Resolve/Ingest_Input".to_string(),
                output_dir: "~/Videos/Resolve/Ingest_Ready".to_string(),
                preset: "prores_422".to_string(),
                output_extension: "mov".to_string(),
            },
            export: FolderWatchConfig {
                watch_dir: "~/Videos/Resolve/Export_Masters".to_string(),
                output_dir: "~/Videos/Resolve/Export_Web".to_string(),
                preset: "web_h264".to_string(),
                output_extension: "mp4".to_string(),
            },
        }
    }
}

impl Config {
    pub fn load_from_file(path: &Path) -> Result<Self> {
        if !path.exists() {
            let default_cfg = Config::default();
            let toml_str = toml::to_string_pretty(&default_cfg)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, toml_str)?;
            tracing::info!("Created default configuration at {}", path.display());
            return Ok(default_cfg);
        }

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file at {}", path.display()))?;
        let config: Config = toml::from_str(&content)
            .with_context(|| format!("Failed to parse TOML config at {}", path.display()))?;
        Ok(config)
    }

    pub fn expand_path(p: &str) -> PathBuf {
        if p.starts_with("~/") || p == "~" {
            if let Some(home) = std::env::var_os("HOME") {
                let mut path = PathBuf::from(home);
                if p.starts_with("~/") {
                    path.push(&p[2..]);
                }
                return path;
            }
        }
        PathBuf::from(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = Config::default();
        assert_eq!(cfg.general.ffmpeg_threads, 4);
        assert_eq!(cfg.ingest.preset, "prores_422");
        assert_eq!(cfg.export.preset, "web_h264");
    }

    #[test]
    fn test_expand_path() {
        let expanded = Config::expand_path("~/Videos/test");
        assert!(!expanded.to_string_lossy().starts_with("~"));
    }
}


use crate::backup::TrashManager;
use crate::config::Config;
use crate::engine::{FFmpegEngine, Preset};
use crate::notifier::Notifier;
use anyhow::Result;
use notify::{Config as NotifyConfig, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::Mutex;
use tracing::{error, info, warn};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobKind {
    Ingest,
    Export,
}

#[derive(Debug, Clone)]
pub struct ConversionTask {
    pub input_file: PathBuf,
    pub kind: JobKind,
}

pub struct FolderWatcherService {
    config: Config,
    notifier: Notifier,
    #[allow(dead_code)]
    trash_manager: TrashManager,
    processed_paths: Arc<Mutex<HashSet<PathBuf>>>,
}

impl FolderWatcherService {
    pub fn new(config: Config) -> Result<Self> {
        let notifier = Notifier::new(config.general.enable_notifications);
        let trash_dir = Config::expand_path(&config.backup.trash_dir);
        let trash_manager = TrashManager::new(trash_dir)?;

        Ok(Self {
            config,
            notifier,
            trash_manager,
            processed_paths: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub async fn run(&self) -> Result<()> {
        let (tx, mut rx) = mpsc::channel::<ConversionTask>(100);

        let ingest_watch_dir = Config::expand_path(&self.config.ingest.watch_dir);
        let export_watch_dir = Config::expand_path(&self.config.export.watch_dir);

        std::fs::create_dir_all(&ingest_watch_dir)?;
        std::fs::create_dir_all(&export_watch_dir)?;

        let tx_ingest = tx.clone();
        let ingest_dir_clone = ingest_watch_dir.clone();
        let mut watcher_ingest = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    Self::handle_notify_event(event, JobKind::Ingest, &ingest_dir_clone, &tx_ingest);
                }
            },
            NotifyConfig::default(),
        )?;

        let tx_export = tx.clone();
        let export_dir_clone = export_watch_dir.clone();
        let mut watcher_export = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    Self::handle_notify_event(event, JobKind::Export, &export_dir_clone, &tx_export);
                }
            },
            NotifyConfig::default(),
        )?;

        watcher_ingest.watch(&ingest_watch_dir, RecursiveMode::NonRecursive)?;
        watcher_export.watch(&export_watch_dir, RecursiveMode::NonRecursive)?;

        info!(
            "Started passive folder watcher:\n  Ingest watch: {}\n  Export watch: {}",
            ingest_watch_dir.display(),
            export_watch_dir.display()
        );

        self.notifier.notify_info(
            "resolve-flow active",
            &format!("Monitoring folders:\nIngest: {}\nExport: {}", ingest_watch_dir.display(), export_watch_dir.display()),
        );

        // Initial scan of existing files in directories
        Self::scan_existing_files(&ingest_watch_dir, JobKind::Ingest, &tx).await;
        Self::scan_existing_files(&export_watch_dir, JobKind::Export, &tx).await;

        let ffmpeg = Arc::new(FFmpegEngine::new(
            self.config.general.ffmpeg_path.clone(),
            self.config.general.ffmpeg_threads,
        ));

        while let Some(task) = rx.recv().await {
            {
                let mut processed = self.processed_paths.lock().await;
                if processed.contains(&task.input_file) {
                    continue;
                }
                processed.insert(task.input_file.clone());
            }

            let cfg = self.config.clone();
            let ffmpeg_engine = ffmpeg.clone();
            let notifier = Notifier::new(cfg.general.enable_notifications);
            let trash_dir = Config::expand_path(&cfg.backup.trash_dir);
            let trash = TrashManager::new(trash_dir);

            tokio::spawn(async move {
                if let Err(e) = Self::process_single_task(task, cfg, ffmpeg_engine, notifier, trash).await {
                    error!("Error processing task: {:?}", e);
                }
            });
        }

        Ok(())
    }

    fn handle_notify_event(
        event: Event,
        kind: JobKind,
        _watch_root: &Path,
        tx: &mpsc::Sender<ConversionTask>,
    ) {
        match event.kind {
            EventKind::Create(_) | EventKind::Modify(_) => {
                for path in event.paths {
                    if Self::is_valid_video_file(&path) {
                        let _ = tx.try_send(ConversionTask {
                            input_file: path,
                            kind: kind.clone(),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    async fn scan_existing_files(dir: &Path, kind: JobKind, tx: &mpsc::Sender<ConversionTask>) {
        if let Ok(mut entries) = tokio::fs::read_dir(dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.is_file() && Self::is_valid_video_file(&path) {
                    let _ = tx.try_send(ConversionTask {
                        input_file: path,
                        kind: kind.clone(),
                    });
                }
            }
        }
    }

    pub fn is_valid_video_file(path: &Path) -> bool {
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            let ext_lower = ext.to_lowercase();
            if matches!(
                ext_lower.as_str(),
                "mp4" | "mov" | "mkv" | "avi" | "m4v" | "mts" | "m2ts" | "flv" | "webm" | "mpg" | "mpeg"
            ) {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with('.') && !name.ends_with(".part") && !name.ends_with(".crdownload") && !name.ends_with(".bak") {
                    return true;
                }
            }
        }
        false
    }

    async fn process_single_task(
        task: ConversionTask,
        config: Config,
        ffmpeg: Arc<FFmpegEngine>,
        notifier: Notifier,
        trash_manager_res: Result<TrashManager>,
    ) -> Result<()> {
        let input_path = task.input_file;
        let filename = input_path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();

        let (watch_cfg, kind_str) = match task.kind {
            JobKind::Ingest => (&config.ingest, "Ingest (DaVinci Ready)"),
            JobKind::Export => (&config.export, "Export (Web Master)"),
        };

        let output_dir = Config::expand_path(&watch_cfg.output_dir);
        let output_file = output_dir.join(format!("{}.{}", filename, watch_cfg.output_extension));

        let preset = Preset::parse(&watch_cfg.preset)?;

        info!(
            "Detected new media file [{}]: {}",
            kind_str,
            input_path.display()
        );

        // 1. Wait for file write stability (make sure copy or DaVinci render finished)
        if let Err(e) = FFmpegEngine::wait_for_file_stability(&input_path, 2, 2).await {
            warn!("Skipping transcode: {}", e);
            return Ok(());
        }

        notifier.notify_info(
            &format!("Conversion started: {}", filename),
            &format!("Target: {}\nPreset: {}", watch_cfg.preset, kind_str),
        );

        // 2. Execute FFmpeg transcode
        match ffmpeg.run_transcode(&input_path, &output_file, preset).await {
            Ok(_) => {
                notifier.notify_info(
                    &format!("Conversion complete!"),
                    &format!("Saved to: {}", output_file.display()),
                );

                // 3. Optional Safe Original Removal / Backup
                if config.backup.delete_original_after_transcode {
                    if let Ok(trash) = trash_manager_res {
                        if let Err(e) = trash.backup_original(&input_path) {
                            error!("Failed to backup original file {}: {}", input_path.display(), e);
                        } else {
                            info!("Original media moved to trash backup.");
                        }
                    }
                }
            }
            Err(e) => {
                notifier.notify_error(
                    &format!("Conversion failed: {}", filename),
                    &format!("Error: {}", e),
                );
                return Err(e);
            }
        }

        Ok(())
    }
}

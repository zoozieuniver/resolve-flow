mod backup;
mod config;
mod engine;
mod notifier;
mod ui;
mod watcher;

use anyhow::Result;
use backup::TrashManager;
use clap::Parser;
use config::Config;
use engine::{FFmpegEngine, Preset};
use tracing::info;
use tracing_subscriber::EnvFilter;
use ui::{Cli, Commands};
use watcher::FolderWatcherService;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config_path = cli.config;

    match &cli.command {
        Some(Commands::InitConfig) => {
            let cfg = Config::default();
            let toml_str = toml::to_string_pretty(&cfg)?;
            std::fs::write(&config_path, toml_str)?;
            println!("✅ Generated default configuration at: {}", config_path.display());
            return Ok(());
        }
        Some(Commands::Gui) => {
            let cfg = Config::load_from_file(&config_path)?;
            ui::run_gui(cfg, config_path).map_err(|e| anyhow::anyhow!("GUI error: {}", e))?;
            return Ok(());
        }
        Some(Commands::ListTrash) => {
            let cfg = Config::load_from_file(&config_path)?;
            let trash_dir = Config::expand_path(&cfg.backup.trash_dir);
            let trash = TrashManager::new(trash_dir)?;
            let manifests = trash.list_backups()?;
            println!("🗑️  Backed up original files in trash ({})", manifests.len());
            for m in manifests {
                println!(
                    "  • [{}] {} (Original: {}) - {} MB",
                    m.timestamp.format("%Y-%m-%d %H:%M:%S"),
                    m.id,
                    m.original_path.display(),
                    m.file_size_bytes / (1024 * 1024)
                );
            }
            return Ok(());
        }
        Some(Commands::Restore { query }) => {
            let cfg = Config::load_from_file(&config_path)?;
            let trash_dir = Config::expand_path(&cfg.backup.trash_dir);
            let trash = TrashManager::new(trash_dir)?;
            let restored = trash.restore_backup(query)?;
            println!("✅ Restored original file to: {}", restored.display());
            return Ok(());
        }
        Some(Commands::PurgeTrash) => {
            let cfg = Config::load_from_file(&config_path)?;
            let trash_dir = Config::expand_path(&cfg.backup.trash_dir);
            let trash = TrashManager::new(trash_dir)?;
            let count = trash.purge_trash()?;
            println!("🧹 Purged {} backup files from trash.", count);
            return Ok(());
        }
        Some(Commands::Convert {
            input,
            output,
            preset,
        }) => {
            let cfg = Config::load_from_file(&config_path)?;
            let preset_enum = Preset::parse(preset)?;
            let engine = FFmpegEngine::new(cfg.general.ffmpeg_path, cfg.general.ffmpeg_threads);
            println!(
                "🎬 Converting {} -> {} using preset '{}'...",
                input.display(),
                output.display(),
                preset
            );
            engine.run_transcode(input, output, preset_enum).await?;
            println!("✅ Conversion complete!");
            return Ok(());
        }
        Some(Commands::Watch) | None => {
            info!("Initializing resolve-flow background daemon...");
            let cfg = Config::load_from_file(&config_path)?;
            let service = FolderWatcherService::new(cfg)?;
            service.run().await?;
        }
    }

    Ok(())
}

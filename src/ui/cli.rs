use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "resolve-flow",
    author = "Antigravity",
    version = "0.1.0",
    about = "Automated passive media watcher and transcode utility for DaVinci Resolve workflows."
)]
pub struct Cli {
    /// Path to config TOML file
    #[arg(short, long, default_value = "config.toml")]
    pub config: PathBuf,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run the passive folder watcher daemon (default)
    Watch,

    /// Launch interactive desktop GUI interface
    Gui,

    /// Convert a single video file manually
    Convert {
        /// Input video file path
        #[arg(short, long)]
        input: PathBuf,

        /// Output video file path
        #[arg(short, long)]
        output: PathBuf,

        /// Transcode preset ("prores_422", "dnxhr_hq", "dnxhr_sq", "h264_pcm", "web_h264", "web_h265")
        #[arg(short, long, default_value = "prores_422")]
        preset: String,
    },

    /// List backed up original files in trash
    ListTrash,

    /// Restore a backed up original file by ID or filename substring
    Restore {
        /// ID or filename query of the backed up file
        #[arg(short, long)]
        query: String,
    },

    /// Permanently clear backup trash folder
    PurgeTrash,

    /// Create default config.toml file
    InitConfig,
}

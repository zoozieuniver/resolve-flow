use crate::engine::presets::Preset;
use anyhow::{anyhow, Context, Result};
use std::path::Path;
use std::time::Duration;
use tokio::fs;
use tokio::process::Command;
use tokio::time::sleep;
use tracing::{debug, info, warn};

pub struct FFmpegEngine {
    ffmpeg_path: String,
    threads: usize,
}

impl FFmpegEngine {
    pub fn new(ffmpeg_path: String, threads: usize) -> Self {
        Self {
            ffmpeg_path,
            threads,
        }
    }

    /// Polls file size over time until file size remains unchanged for consecutive checks.
    /// This prevents starting conversion on an active render or ongoing file copy.
    pub async fn wait_for_file_stability(
        path: &Path,
        check_interval_secs: u64,
        required_stable_checks: usize,
    ) -> Result<()> {
        debug!("Checking file stability for {}", path.display());
        let mut last_size: Option<u64> = None;
        let mut stable_count = 0;

        for _ in 0..120 {
            // max 120 polling iterations
            if !path.exists() {
                anyhow::bail!("File disappeared during stability check: {}", path.display());
            }

            match fs::metadata(path).await {
                Ok(meta) => {
                    let current_size = meta.len();
                    if let Some(prev) = last_size {
                        if current_size > 0 && current_size == prev {
                            stable_count += 1;
                            if stable_count >= required_stable_checks {
                                debug!(
                                    "File {} is stable (size: {} bytes)",
                                    path.display(),
                                    current_size
                                );
                                return Ok(());
                            }
                        } else {
                            stable_count = 0; // reset if file is still growing
                        }
                    }
                    last_size = Some(current_size);
                }
                Err(e) => {
                    warn!("Could not read metadata for {}: {}", path.display(), e);
                }
            }

            sleep(Duration::from_secs(check_interval_secs)).await;
        }

        Err(anyhow!(
            "Timeout waiting for file stability for {}",
            path.display()
        ))
    }

    pub async fn run_transcode(
        &self,
        input: &Path,
        output: &Path,
        preset: Preset,
    ) -> Result<()> {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .await
                .with_context(|| format!("Failed to create output folder {}", parent.display()))?;
        }

        let args = preset.build_ffmpeg_args(input, output, self.threads);
        info!(
            "Starting FFmpeg transcode for {} -> preset: {:?}",
            input.display(),
            preset
        );

        let mut cmd = Command::new(&self.ffmpeg_path);
        cmd.args(&args);

        // Run with standard output capture
        let output_res = cmd
            .output()
            .await
            .with_context(|| format!("Failed to execute FFmpeg command at '{}'", self.ffmpeg_path))?;

        if !output_res.status.success() {
            let stderr = String::from_utf8_lossy(&output_res.stderr);
            return Err(anyhow!(
                "FFmpeg transcode failed (exit code {:?}):\n{}",
                output_res.status.code(),
                stderr
            ));
        }

        info!("Transcode finished successfully: {}", output.display());
        Ok(())
    }
}

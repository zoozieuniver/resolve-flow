use anyhow::{anyhow, Result};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    ProRes422,
    DnxhrHq,
    DnxhrSq,
    H264Pcm,
    WebH264,
    WebH265,
}

impl Preset {
    pub fn parse(name: &str) -> Result<Self> {
        match name.to_lowercase().as_str() {
            "prores_422" | "prores" => Ok(Preset::ProRes422),
            "dnxhr_hq" | "dnxhr" => Ok(Preset::DnxhrHq),
            "dnxhr_sq" => Ok(Preset::DnxhrSq),
            "h264_pcm" => Ok(Preset::H264Pcm),
            "web_h264" | "h264" => Ok(Preset::WebH264),
            "web_h265" | "h265" | "hevc" => Ok(Preset::WebH265),
            _ => Err(anyhow!("Unknown transcode preset: '{}'. Supported: prores_422, dnxhr_hq, dnxhr_sq, h264_pcm, web_h264, web_h265", name)),
        }
    }

    pub fn build_ffmpeg_args(
        &self,
        input: &Path,
        output: &Path,
        threads: usize,
    ) -> Vec<String> {
        let mut args = vec![
            "-y".to_string(), // Overwrite output without prompt
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "warning".to_string(),
            "-i".to_string(),
            input.to_string_lossy().to_string(),
        ];

        if threads > 0 {
            args.push("-threads".to_string());
            args.push(threads.to_string());
        }

        match self {
            Preset::ProRes422 => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "prores_ks".to_string(),
                    "-profile:v".to_string(),
                    "2".to_string(), // 2 = ProRes 422 Standard
                    "-vendor".to_string(),
                    "apl0".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv422p10le".to_string(),
                    "-c:a".to_string(),
                    "pcm_s24le".to_string(),
                ]);
            }
            Preset::DnxhrHq => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "dnxhd".to_string(),
                    "-profile:v".to_string(),
                    "dnxhr_hq".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv422p".to_string(),
                    "-c:a".to_string(),
                    "pcm_s24le".to_string(),
                ]);
            }
            Preset::DnxhrSq => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "dnxhd".to_string(),
                    "-profile:v".to_string(),
                    "dnxhr_sq".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv422p".to_string(),
                    "-c:a".to_string(),
                    "pcm_s24le".to_string(),
                ]);
            }
            Preset::H264Pcm => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "libx264".to_string(),
                    "-preset".to_string(),
                    "fast".to_string(),
                    "-crf".to_string(),
                    "18".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                    "-c:a".to_string(),
                    "pcm_s16le".to_string(),
                ]);
            }
            Preset::WebH264 => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "libx264".to_string(),
                    "-preset".to_string(),
                    "medium".to_string(),
                    "-crf".to_string(),
                    "20".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-b:a".to_string(),
                    "192k".to_string(),
                    "-movflags".to_string(),
                    "+faststart".to_string(),
                ]);
            }
            Preset::WebH265 => {
                args.extend(vec![
                    "-c:v".to_string(),
                    "libx265".to_string(),
                    "-preset".to_string(),
                    "medium".to_string(),
                    "-crf".to_string(),
                    "22".to_string(),
                    "-tag:v".to_string(),
                    "hvc1".to_string(),
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-b:a".to_string(),
                    "192k".to_string(),
                    "-movflags".to_string(),
                    "+faststart".to_string(),
                ]);
            }
        }

        args.push(output.to_string_lossy().to_string());
        args
    }
}

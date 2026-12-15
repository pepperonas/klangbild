use klangbild_core::ReferenceDna;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::process::Command;

#[derive(Debug, Error)]
pub enum IngestError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("External tool failed ({tool}): {stderr}")]
    ToolFailed { tool: &'static str, stderr: String },
    #[error("Invalid JSON output: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Unsupported or missing input file: {0}")]
    InvalidInput(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestedReference {
    pub title: String,
    pub source_kind: String,
    pub source_origin: String,
    pub audio_path: Option<String>,
    pub image_path: Option<String>,
    pub dna: Option<ReferenceDna>,
    pub dna_json_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct IngestPipeline {
    pub yt_dlp_bin: PathBuf,
    pub ffmpeg_bin: PathBuf,
    pub uv_bin: PathBuf,
    pub dsp_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl IngestPipeline {
    pub fn discover(dsp_dir: PathBuf, cache_dir: PathBuf) -> Self {
        Self {
            yt_dlp_bin: resolve_bin(
                "yt-dlp",
                &["/opt/homebrew/bin/yt-dlp", "/usr/local/bin/yt-dlp"],
            ),
            ffmpeg_bin: resolve_bin(
                "ffmpeg",
                &["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"],
            ),
            uv_bin: resolve_bin("uv", &["/opt/homebrew/bin/uv", "/usr/local/bin/uv"]),
            dsp_dir,
            cache_dir,
        }
    }

    pub fn python_bin(&self) -> PathBuf {
        let venv_py = self.dsp_dir.join(".venv").join("bin").join("python");
        if venv_py.exists() {
            venv_py
        } else {
            resolve_bin(
                "python3",
                &["/opt/homebrew/bin/python3", "/usr/bin/python3"],
            )
        }
    }

    /// Ensures `dsp/.venv` is provisioned via `uv sync`.
    pub async fn ensure_dsp_runtime(&self) -> Result<PathBuf, IngestError> {
        let py = self.dsp_dir.join(".venv").join("bin").join("python");
        if py.exists() {
            return Ok(py);
        }
        let out = Command::new(&self.uv_bin)
            .env("PATH", enriched_macos_path())
            .arg("sync")
            .current_dir(&self.dsp_dir)
            .output()
            .await?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: "uv sync",
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        Ok(self.python_bin())
    }

    /// Downloads audio + thumbnail from a YouTube / SoundCloud / Bandcamp URL into the local cache.
    pub async fn ingest_url(
        &self,
        url: &str,
        use_demucs: bool,
    ) -> Result<IngestedReference, IngestError> {
        let trimmed = url.trim();
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return Err(IngestError::InvalidInput(format!(
                "Not a valid HTTP(S) URL: {trimmed}"
            )));
        }

        let slot_id = uuid::Uuid::new_v4().to_string();
        let slot_dir = self.cache_dir.join("ingest").join(&slot_id);
        tokio::fs::create_dir_all(&slot_dir).await?;

        // 1. Fetch title metadata cleanly
        let title_out = Command::new(&self.yt_dlp_bin)
            .env("PATH", enriched_macos_path())
            .args(["--no-playlist", "--print", "%(title)s", trimmed])
            .output()
            .await?;
        let title = if title_out.status.success() {
            let t = String::from_utf8_lossy(&title_out.stdout)
                .lines()
                .next()
                .unwrap_or("URL Reference")
                .trim()
                .to_string();
            if t.is_empty() {
                "URL Reference".to_string()
            } else {
                t
            }
        } else {
            "URL Reference".to_string()
        };

        // 2. Download best audio + thumbnail converted to PNG into isolated cache
        let out_tpl = slot_dir.join("ref.%(ext)s").to_string_lossy().into_owned();
        let dl_out = Command::new(&self.yt_dlp_bin)
            .env("PATH", enriched_macos_path())
            .args([
                "--no-playlist",
                "-x",
                "--audio-format",
                "m4a",
                "--audio-quality",
                "0",
                "--write-thumbnail",
                "--convert-thumbnails",
                "png",
                "-o",
                &out_tpl,
                trimmed,
            ])
            .output()
            .await?;

        if !dl_out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: "yt-dlp",
                stderr: String::from_utf8_lossy(&dl_out.stderr).into_owned(),
            });
        }

        let mut audio_file: Option<PathBuf> = None;
        let mut thumb_file: Option<PathBuf> = None;
        let mut entries = tokio::fs::read_dir(&slot_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let p = entry.path();
            if is_audio_file(&p) {
                audio_file = Some(p);
            } else if is_image_file(&p) {
                thumb_file = Some(p);
            }
        }

        let audio_path = audio_file.ok_or_else(|| {
            IngestError::InvalidInput("yt-dlp finished without producing an audio file".to_string())
        })?;

        let dna_json_path = slot_dir.join("ReferenceDna.json");
        let dna = self
            .analyze_audio_dna(&audio_path, &dna_json_path, &title, use_demucs)
            .await?;

        Ok(IngestedReference {
            title,
            source_kind: "url".to_string(),
            source_origin: trimmed.to_string(),
            audio_path: Some(audio_path.to_string_lossy().into_owned()),
            image_path: thumb_file.map(|p| p.to_string_lossy().into_owned()),
            dna: Some(dna),
            dna_json_path: Some(dna_json_path.to_string_lossy().into_owned()),
        })
    }

    /// Ingests a local audio and/or image file, extracting embedded cover art & Deep Stem DNA if audio is supplied.
    pub async fn ingest_local_file(
        &self,
        file_path: &Path,
        use_demucs: bool,
    ) -> Result<IngestedReference, IngestError> {
        if !file_path.exists() {
            return Err(IngestError::InvalidInput(format!(
                "File does not exist: {}",
                file_path.display()
            )));
        }
        let title = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Reference")
            .to_string();

        let slot_id = uuid::Uuid::new_v4().to_string();
        let slot_dir = self.cache_dir.join("ingest").join(&slot_id);
        tokio::fs::create_dir_all(&slot_dir).await?;

        if is_image_file(file_path) {
            return Ok(IngestedReference {
                title,
                source_kind: "image_file".to_string(),
                source_origin: file_path.to_string_lossy().into_owned(),
                audio_path: None,
                image_path: Some(file_path.to_string_lossy().into_owned()),
                dna: None,
                dna_json_path: None,
            });
        }

        if !is_audio_file(file_path) {
            return Err(IngestError::InvalidInput(format!(
                "Unsupported media extension: {}",
                file_path.display()
            )));
        }

        // Try extracting embedded cover art from MP3/M4A/FLAC if present
        let cover_candidate = slot_dir.join("embedded_cover.png");
        let _ = Command::new(&self.ffmpeg_bin)
            .args([
                "-y",
                "-v",
                "error",
                "-i",
                &file_path.to_string_lossy(),
                "-an",
                "-vcodec",
                "png",
                &cover_candidate.to_string_lossy(),
            ])
            .output()
            .await;
        let image_path = if cover_candidate.exists() {
            Some(cover_candidate.to_string_lossy().into_owned())
        } else {
            None
        };

        let dna_json_path = slot_dir.join("ReferenceDna.json");
        let dna = self
            .analyze_audio_dna(file_path, &dna_json_path, &title, use_demucs)
            .await?;

        Ok(IngestedReference {
            title,
            source_kind: "audio_file".to_string(),
            source_origin: file_path.to_string_lossy().into_owned(),
            audio_path: Some(file_path.to_string_lossy().into_owned()),
            image_path,
            dna: Some(dna),
            dna_json_path: Some(dna_json_path.to_string_lossy().into_owned()),
        })
    }

    pub async fn analyze_audio_dna(
        &self,
        audio_path: &Path,
        out_json_path: &Path,
        title: &str,
        use_demucs: bool,
    ) -> Result<ReferenceDna, IngestError> {
        let py = self.ensure_dsp_runtime().await?;
        let mut cmd = Command::new(&py);
        cmd.env("PATH", enriched_macos_path())
            .current_dir(&self.dsp_dir)
            .args([
                "-m",
                "klangbild_dsp.analyze_dna",
                &audio_path.to_string_lossy(),
                "--out",
                &out_json_path.to_string_lossy(),
                "--title",
                title,
            ]);
        if !use_demucs {
            cmd.arg("--no-demucs");
        }
        let out = cmd.output().await?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: "klangbild_dsp.analyze_dna",
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        let raw = tokio::fs::read_to_string(out_json_path).await?;
        let dna: ReferenceDna = serde_json::from_str(&raw)?;
        Ok(dna)
    }

    /// Cuts an 18-second game/trailer drop clip from `intro_cue_sec` when `GameSoundtrack` mastering is chosen.
    pub async fn render_intro_drop_clip(
        &self,
        master_wav: &Path,
        out_clip_m4a: &Path,
        cue_sec: f64,
    ) -> Result<(), IngestError> {
        let out = Command::new(&self.ffmpeg_bin)
            .args([
                "-y",
                "-v",
                "error",
                "-ss",
                &format!("{cue_sec:.3}"),
                "-t",
                "18",
                "-i",
                &master_wav.to_string_lossy(),
                "-map_metadata",
                "-1",
                "-vn",
                "-ar",
                "44100",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-movflags",
                "+faststart",
                &out_clip_m4a.to_string_lossy(),
            ])
            .output()
            .await?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: "ffmpeg intro clip",
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        Ok(())
    }
}

pub fn enriched_macos_path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let base =
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".to_string());
    format!("{home}/.local/bin:{home}/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:{base}")
}

pub fn resolve_bin(name: &str, candidates: &[&str]) -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let local = Path::new(&home).join(".local").join("bin").join(name);
        if local.exists() {
            return local;
        }
    }
    for c in candidates {
        let p = Path::new(c);
        if p.exists() {
            return p.to_path_buf();
        }
    }
    PathBuf::from(name)
}

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "mp3" | "m4a" | "wav" | "flac" | "ogg" | "aac" | "opus" | "aiff"
            )
        })
        .unwrap_or(false)
}

pub fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "avif"
            )
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_audio_and_image_extensions() {
        assert!(is_audio_file(Path::new("/tmp/track.M4A")));
        assert!(is_audio_file(Path::new("/tmp/song.flac")));
        assert!(!is_audio_file(Path::new("/tmp/cover.png")));
        assert!(is_image_file(Path::new("/tmp/cover.PNG")));
        assert!(is_image_file(Path::new("/tmp/thumb.webp")));
    }
}

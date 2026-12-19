use klangbild_core::errors::{describe_io_error, detail_line, with_detail};
use klangbild_core::ReferenceDna;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::process::Command;

/// External programs the ingest pipeline relies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// `yt-dlp` – downloads audio from links.
    YtDlp,
    /// `ffmpeg` – converts and cuts audio.
    Ffmpeg,
    /// `uv sync` – installs the Python analysis environment.
    UvSync,
    /// `klangbild_dsp.analyze_dna` – the audio analysis.
    AnalyzeDna,
}

#[derive(Debug, Error)]
pub enum IngestError {
    #[error("Eine Datei konnte nicht gelesen oder gespeichert werden: {}.", describe_io_error(.0))]
    Io(#[from] std::io::Error),
    #[error("{}", tool_missing_message(*.0))]
    ToolMissing(Tool),
    #[error("{}", tool_failed_message(*.tool, .stderr))]
    ToolFailed { tool: Tool, stderr: String },
    #[error("Die Analyse hat ein unlesbares Ergebnis geliefert. Bitte die Referenz erneut laden.")]
    Json(#[from] serde_json::Error),
    #[error("„{0}“ ist kein gültiger Link. Bitte eine Adresse einfügen, die mit http:// oder https:// beginnt.")]
    InvalidUrl(String),
    #[error("Die Datei „{0}“ wurde nicht gefunden. Wurde sie verschoben oder gelöscht?")]
    FileMissing(String),
    #[error("„{0}“ wird nicht unterstützt. Möglich sind Audiodateien (MP3, M4A, WAV, FLAC, OGG, AAC, Opus, AIFF) und Bilder (PNG, JPG, WEBP, AVIF).")]
    UnsupportedFile(String),
    #[error("Unter diesem Link wurde keine Audiospur gefunden. Bitte einen Link zu einem Song oder Video verwenden.")]
    NoAudioDownloaded,
}

fn tool_missing_message(tool: Tool) -> String {
    match tool {
        Tool::YtDlp => "yt-dlp ist nicht installiert – es wird für Links gebraucht. \
             Installation im Terminal: `brew install yt-dlp`."
            .to_string(),
        Tool::Ffmpeg => {
            "ffmpeg ist nicht installiert. Installation im Terminal: `brew install ffmpeg`."
                .to_string()
        }
        Tool::UvSync => "uv ist nicht installiert – es richtet die Audioanalyse ein. \
             Installation im Terminal: `brew install uv`."
            .to_string(),
        Tool::AnalyzeDna => {
            "Die Analyse-Umgebung fehlt. Bitte im Projektordner `cd dsp && uv sync` ausführen."
                .to_string()
        }
    }
}

fn tool_failed_message(tool: Tool, stderr: &str) -> String {
    match tool {
        Tool::YtDlp => describe_ytdlp_failure(stderr),
        Tool::AnalyzeDna => describe_analysis_failure(stderr),
        Tool::UvSync => with_detail(
            "Die Analyse-Umgebung (Python) konnte nicht eingerichtet werden. \
             Bitte die Internetverbindung prüfen und erneut versuchen.",
            detail_line(stderr).as_deref(),
        ),
        Tool::Ffmpeg => with_detail(
            "Die Audiodatei konnte nicht umgewandelt werden – sie ist möglicherweise beschädigt.",
            detail_line(stderr).as_deref(),
        ),
    }
}

fn has(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| text.contains(n))
}

/// Turns `yt-dlp` error output into a sentence the user can act on.
pub fn describe_ytdlp_failure(stderr: &str) -> String {
    let lower = stderr.to_ascii_lowercase();
    let msg = if has(&lower, &["private video"]) {
        "Dieses Video ist privat und kann nicht geladen werden."
    } else if has(
        &lower,
        &[
            "confirm your age",
            "age-restricted",
            "inappropriate for some users",
        ],
    ) {
        "Dieses Video hat eine Altersbeschränkung und kann ohne Anmeldung nicht geladen werden."
    } else if has(
        &lower,
        &["not a bot", "http error 429", "too many requests"],
    ) {
        "Die Plattform blockiert den Download gerade. Bitte später erneut versuchen \
         oder yt-dlp aktualisieren (`brew upgrade yt-dlp`)."
    } else if has(&lower, &["requested format is not available"]) {
        "Für diesen Link gibt es keine ladbare Tonspur."
    } else if has(
        &lower,
        &[
            "video unavailable",
            "not available",
            "has been removed",
            "no longer available",
            "http error 404",
            "does not exist",
        ],
    ) {
        "Dieser Inhalt ist nicht (mehr) verfügbar – vielleicht gelöscht oder in deinem Land gesperrt."
    } else if has(&lower, &["unsupported url"]) {
        "Diese Seite wird nicht unterstützt. Funktionieren z. B. YouTube, SoundCloud und Bandcamp."
    } else if has(&lower, &["http error 403", "forbidden"]) {
        "Der Download wurde von der Plattform abgelehnt. Meist hilft es, yt-dlp zu aktualisieren \
         (`brew upgrade yt-dlp`)."
    } else if has(
        &lower,
        &[
            "unable to download webpage",
            "getaddrinfo",
            "nodename nor servname",
            "name or service not known",
            "timed out",
            "network is unreachable",
            "connection refused",
        ],
    ) {
        "Keine Verbindung zum Internet oder zur Plattform. Bitte die Verbindung prüfen."
    } else if has(
        &lower,
        &["ffmpeg not found", "ffprobe and ffmpeg not found"],
    ) {
        "ffmpeg fehlt, damit kann die Tonspur nicht umgewandelt werden. \
         Installation im Terminal: `brew install ffmpeg`."
    } else {
        return with_detail(
            "Der Link konnte nicht geladen werden.",
            detail_line(stderr).as_deref(),
        );
    };
    msg.to_string()
}

/// Turns a Python traceback from the analysis into a sentence the user can act on.
pub fn describe_analysis_failure(stderr: &str) -> String {
    let lower = stderr.to_ascii_lowercase();
    let msg = if has(&lower, &["modulenotfounderror", "no module named"]) {
        "Die Analyse-Umgebung ist unvollständig. Bitte im Projektordner `cd dsp && uv sync` ausführen."
    } else if has(
        &lower,
        &[
            "memoryerror",
            "out of memory",
            "mps backend out of memory",
            "killed",
        ],
    ) {
        "Für die Analyse reicht der Arbeitsspeicher nicht. Bitte andere Programme schließen \
         oder die Stem-Trennung (Demucs) ausschalten."
    } else if has(
        &lower,
        &[
            "nobackenderror",
            "libsndfileerror",
            "format not recognised",
            "could not be decoded",
            "invalid data found",
            "error opening",
        ],
    ) {
        "Die Audiodatei lässt sich nicht lesen – sie ist möglicherweise beschädigt oder in einem \
         ungewöhnlichen Format. Bitte als WAV oder MP3 versuchen."
    } else if has(&lower, &["demucs", "torch"]) {
        "Die Stem-Trennung (Demucs) ist fehlgeschlagen. Bitte ohne Stem-Trennung erneut versuchen."
    } else {
        return with_detail(
            "Die Audioanalyse ist fehlgeschlagen.",
            detail_line(stderr).as_deref(),
        );
    };
    msg.to_string()
}

/// Maps a failure to start a program: "not found" means it is not installed.
fn spawn_error(tool: Tool) -> impl FnOnce(std::io::Error) -> IngestError {
    move |e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            IngestError::ToolMissing(tool)
        } else {
            IngestError::Io(e)
        }
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string())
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
            .await
            .map_err(spawn_error(Tool::UvSync))?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: Tool::UvSync,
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
            return Err(IngestError::InvalidUrl(trimmed.to_string()));
        }

        let slot_id = uuid::Uuid::new_v4().to_string();
        let slot_dir = self.cache_dir.join("ingest").join(&slot_id);
        tokio::fs::create_dir_all(&slot_dir).await?;

        // 1. Fetch title metadata cleanly
        let title_out = Command::new(&self.yt_dlp_bin)
            .env("PATH", enriched_macos_path())
            .args(["--no-playlist", "--print", "%(title)s", trimmed])
            .output()
            .await
            .map_err(spawn_error(Tool::YtDlp))?;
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
            .await
            .map_err(spawn_error(Tool::YtDlp))?;

        if !dl_out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: Tool::YtDlp,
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

        let audio_path = audio_file.ok_or(IngestError::NoAudioDownloaded)?;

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
            return Err(IngestError::FileMissing(display_name(file_path)));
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
            return Err(IngestError::UnsupportedFile(display_name(file_path)));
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
        let out = cmd.output().await.map_err(spawn_error(Tool::AnalyzeDna))?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: Tool::AnalyzeDna,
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
            .await
            .map_err(spawn_error(Tool::Ffmpeg))?;
        if !out.status.success() {
            return Err(IngestError::ToolFailed {
                tool: Tool::Ffmpeg,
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
    use super::{describe_analysis_failure, describe_ytdlp_failure, IngestError, Tool};

    #[test]
    fn ytdlp_failures_read_as_actionable_sentences() {
        assert!(
            describe_ytdlp_failure("ERROR: [youtube] x: Private video. Sign in")
                .starts_with("Dieses Video ist privat")
        );
        assert!(
            describe_ytdlp_failure("ERROR: [youtube] x: Video unavailable")
                .contains("nicht (mehr) verfügbar")
        );
        assert!(
            describe_ytdlp_failure("ERROR: Requested format is not available")
                .contains("keine ladbare Tonspur")
        );
        assert!(
            describe_ytdlp_failure("ERROR: Unsupported URL: https://example.com")
                .contains("nicht unterstützt")
        );
        assert!(
            describe_ytdlp_failure("ERROR: Sign in to confirm you're not a bot")
                .contains("blockiert")
        );
        assert!(describe_ytdlp_failure(
            "ERROR: Unable to download webpage: <urlopen error [Errno 8] nodename nor servname provided>"
        )
        .contains("Keine Verbindung"));
    }

    #[test]
    fn a_429_inside_a_video_id_is_not_mistaken_for_rate_limiting() {
        let msg = describe_ytdlp_failure("ERROR: [youtube] ab429cd: something odd happened");
        assert_eq!(
            msg,
            "Der Link konnte nicht geladen werden. (Details: ERROR: [youtube] ab429cd: something odd happened)"
        );
    }

    #[test]
    fn analysis_tracebacks_are_reduced_to_their_meaning() {
        let tb = "Traceback (most recent call last):\n  File \"x.py\"\nModuleNotFoundError: No module named 'librosa'\n";
        assert!(describe_analysis_failure(tb).contains("uv sync"));
        assert!(
            describe_analysis_failure("RuntimeError: MPS backend out of memory")
                .contains("Arbeitsspeicher")
        );
        assert!(
            describe_analysis_failure("soundfile.LibsndfileError: Error opening 'x'")
                .contains("lässt sich nicht lesen")
        );
        assert_eq!(
            describe_analysis_failure("Traceback ...\nValueError: odd\n"),
            "Die Audioanalyse ist fehlgeschlagen. (Details: ValueError: odd)"
        );
    }

    #[test]
    fn ingest_errors_never_show_raw_english_wrappers() {
        let msgs = [
            IngestError::InvalidUrl("foo".into()).to_string(),
            IngestError::FileMissing("song.mp3".into()).to_string(),
            IngestError::UnsupportedFile("notes.txt".into()).to_string(),
            IngestError::NoAudioDownloaded.to_string(),
            IngestError::ToolMissing(Tool::YtDlp).to_string(),
            IngestError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied)).to_string(),
        ];
        for m in &msgs {
            assert!(!m.contains("error"), "raw wording leaked: {m}");
        }
        assert!(msgs[4].contains("brew install yt-dlp"));
        assert!(msgs[2].contains("„notes.txt“"));
    }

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

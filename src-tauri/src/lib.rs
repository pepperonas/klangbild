use base64::Engine as _;
use klangbild_agy::{AgyRunner, AgyTurnRequest};
use klangbild_core::errors::describe_io_error;
use klangbild_core::{
    compile_creation_prompt, compile_refinement_prompt, sanitize_generated_title,
    user_supplied_title, AgyProgressEvent, ArtworkAsset, AspectRatio, CreateWorkRequest,
    MasteringPreset, NeonModel, ProjectRecord, QaReport, QuotaLine, ReferenceDna, StudioMode,
    TITLE_FILE, UNTITLED,
};
use klangbild_ingest::{IngestPipeline, IngestedReference};
use klangbild_library::{NewProjectInput, NewTakeInput, StudioLibrary};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::process::Command;

pub struct StudioState {
    pub library: StudioLibrary,
    pub ingest: IngestPipeline,
    pub agy: AgyRunner,
    pub dsp_dir: PathBuf,
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioStatus {
    pub agy_bin: String,
    pub agy_available: bool,
    pub yt_dlp_available: bool,
    pub ffmpeg_available: bool,
    pub dsp_ready: bool,
    pub data_dir: String,
    pub quota: Vec<QuotaLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaPayload {
    pub mime: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportOutcome {
    pub export_dir: String,
    pub exported_files: Vec<String>,
}

fn discover_dsp_dir(data_dir: &Path) -> PathBuf {
    if let Ok(custom) = std::env::var("KLANGBILD_DSP_DIR") {
        let p = PathBuf::from(custom);
        if p.exists() {
            return p;
        }
    }
    let compile_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("dsp"))
        .unwrap_or_else(|| PathBuf::from("dsp"));
    if compile_root.exists() {
        return compile_root;
    }
    if let Ok(exe) = std::env::current_exe() {
        // macOS .app bundle layout: klangbild.app/Contents/MacOS/klangbild -> ../Resources/_up_/dsp
        if let Some(macos_dir) = exe.parent() {
            let bundled = macos_dir.join("../Resources/_up_/dsp");
            let app_dsp = data_dir.join("dsp");
            if bundled.join("pyproject.toml").exists() && !app_dsp.join("pyproject.toml").exists() {
                let _ = std::fs::create_dir_all(app_dsp.join("klangbild_dsp"));
                let _ = std::fs::copy(
                    bundled.join("pyproject.toml"),
                    app_dsp.join("pyproject.toml"),
                );
                if let Ok(entries) = std::fs::read_dir(bundled.join("klangbild_dsp")) {
                    for entry in entries.flatten() {
                        let _ = std::fs::copy(
                            entry.path(),
                            app_dsp.join("klangbild_dsp").join(entry.file_name()),
                        );
                    }
                }
            }
            if app_dsp.join("pyproject.toml").exists() {
                return app_dsp;
            }
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("dsp")
}

fn default_data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("io.celox.klangbild")
    } else {
        PathBuf::from("./studio-data")
    }
}

/// "„name“" – the file name in German quotes, for messages.
fn quoted_name(path: &Path) -> String {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string());
    format!("„{name}“")
}

fn export_error(dst: &Path, e: &std::io::Error) -> String {
    format!(
        "{} konnte nicht exportiert werden: {}.",
        quoted_name(dst),
        describe_io_error(e)
    )
}

const TAKE_NOT_FOUND: &str =
    "Diese Version (Take) wurde nicht gefunden – vielleicht wurde das Werk inzwischen gelöscht.";

fn workspace_error(e: &std::io::Error) -> String {
    format!(
        "Der Arbeitsordner für das neue Werk konnte nicht vorbereitet werden: {}.",
        describe_io_error(e)
    )
}

#[tauri::command]
async fn get_studio_status(state: State<'_, StudioState>) -> Result<StudioStatus, String> {
    let agy_available = Command::new(&state.agy.agy_bin)
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let yt_dlp_available = Command::new(&state.ingest.yt_dlp_bin)
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let ffmpeg_available = Command::new(&state.ingest.ffmpeg_bin)
        .arg("-version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let dsp_ready = state
        .dsp_dir
        .join(".venv")
        .join("bin")
        .join("python")
        .exists();
    let quota = if agy_available {
        state.agy.fetch_quota().await
    } else {
        Vec::new()
    };

    Ok(StudioStatus {
        agy_bin: state.agy.agy_bin.to_string_lossy().into_owned(),
        agy_available,
        yt_dlp_available,
        ffmpeg_available,
        dsp_ready,
        data_dir: state.data_dir.to_string_lossy().into_owned(),
        quota,
    })
}

#[tauri::command]
async fn ingest_local_reference(
    state: State<'_, StudioState>,
    path: String,
    use_demucs: bool,
) -> Result<IngestedReference, String> {
    state
        .ingest
        .ingest_local_file(Path::new(&path), use_demucs)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn ingest_url_reference(
    state: State<'_, StudioState>,
    url: String,
    use_demucs: bool,
) -> Result<IngestedReference, String> {
    state
        .ingest
        .ingest_url(&url, use_demucs)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_projects(state: State<'_, StudioState>) -> Result<Vec<ProjectRecord>, String> {
    state.library.list_projects().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_project(state: State<'_, StudioState>, project_id: String) -> Result<ProjectRecord, String> {
    state
        .library
        .get_project(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_project(state: State<'_, StudioState>, project_id: String) -> Result<(), String> {
    state
        .library
        .delete_project(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cancel_generation(state: State<'_, StudioState>) -> Result<bool, String> {
    Ok(state.agy.cancel_active().await)
}

#[tauri::command]
async fn read_media_base64(path: String) -> Result<MediaPayload, String> {
    let p = Path::new(&path);
    let bytes = tokio::fs::read(p).await.map_err(|e| {
        format!(
            "Die Datei {} konnte nicht geladen werden: {}.",
            quoted_name(p),
            describe_io_error(&e)
        )
    })?;
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
    .to_string();

    Ok(MediaPayload {
        mime,
        base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

#[tauri::command]
async fn create_work(
    app: AppHandle,
    state: State<'_, StudioState>,
    mut req: CreateWorkRequest,
) -> Result<ProjectRecord, String> {
    let dna_opt: Option<ReferenceDna> = if let Some(ref dna_p) = req.reference_dna_path {
        if Path::new(dna_p).exists() {
            let txt = tokio::fs::read_to_string(dna_p).await.map_err(|e| {
                format!(
                    "Die Analyse der Referenz konnte nicht gelesen werden: {}. \
                     Bitte die Referenz erneut laden.",
                    describe_io_error(&e)
                )
            })?;
            Some(serde_json::from_str(&txt).map_err(|_| {
                "Die Analyse der Referenz ist beschädigt. Bitte die Referenz erneut laden."
                    .to_string()
            })?)
        } else {
            None
        }
    } else {
        None
    };

    let project = if let Some(ref pid) = req.project_id {
        state.library.get_project(pid).map_err(|e| e.to_string())?
    } else {
        let source_kind = if req.reference_audio_path.is_some() {
            "audio"
        } else if req.reference_image_path.is_some() {
            "image"
        } else {
            "prompt"
        };
        let origin = req
            .reference_audio_path
            .clone()
            .or_else(|| req.reference_image_path.clone())
            .unwrap_or_else(|| "Studio Prompt".to_string());
        state
            .library
            .create_project(NewProjectInput {
                title: user_supplied_title(&req).unwrap_or(UNTITLED),
                artist: &req.artist,
                source_kind,
                source_origin: &origin,
                reference_audio_path: req.reference_audio_path.as_deref(),
                reference_image_path: req.reference_image_path.as_deref(),
                reference_dna: dna_opt.as_ref(),
            })
            .map_err(|e| e.to_string())?
    };

    let next_num = state
        .library
        .next_take_number(&project.id)
        .map_err(|e| e.to_string())?;
    let take_dir = state
        .library
        .prepare_take_dir(&project.id, next_num)
        .map_err(|e| e.to_string())?;

    // Copy ReferenceDna.json into take_dir so the `agy` Neon agent can inspect it directly
    let active_dna = dna_opt.or_else(|| project.reference_dna.clone());
    if let Some(ref d) = active_dna {
        let local_dna_path = take_dir.join("ReferenceDna.json");
        let pretty = serde_json::to_string_pretty(d).map_err(|_| {
            "Die Analyse der Referenz ist beschädigt. Bitte die Referenz erneut laden.".to_string()
        })?;
        tokio::fs::write(&local_dna_path, pretty)
            .await
            .map_err(|e| workspace_error(&e))?;
        req.reference_dna_path = Some(local_dna_path.to_string_lossy().into_owned());
    }

    let py_bin = state
        .ingest
        .ensure_dsp_runtime()
        .await
        .map_err(|e| e.to_string())?;

    let prompt = compile_creation_prompt(
        &req,
        active_dna.as_ref(),
        &state.dsp_dir.to_string_lossy(),
        &py_bin.to_string_lossy(),
        &take_dir.to_string_lossy(),
    );

    let mut extra_dirs = vec![state.dsp_dir.clone()];
    if let Some(ref img) = req.reference_image_path {
        if let Some(parent) = Path::new(img).parent() {
            extra_dirs.push(parent.to_path_buf());
        }
    }

    let job_id = uuid::Uuid::new_v4().to_string();
    let app_emitter = app.clone();
    let outcome = state
        .agy
        .run_turn(
            AgyTurnRequest {
                job_id: &job_id,
                model: req.model,
                prompt: &prompt,
                workspace_dir: &take_dir,
                extra_dirs: &extra_dirs,
                resume_conversation_id: None,
            },
            move |ev: AgyProgressEvent| {
                let _ = app_emitter.emit("klangbild://agy-progress", &ev);
            },
        )
        .await
        .map_err(|e| e.to_string())?;

    let (wav_opt, m4a_opt, intro_opt, qa_opt, artworks) = collect_take_artifacts(
        &state,
        &take_dir,
        req.mode,
        req.song.mastering_preset,
        active_dna.as_ref(),
    )
    .await?;

    // No title given: adopt the one agy invented (written to TITLE_FILE).
    if user_supplied_title(&req).is_none() && project.title == UNTITLED {
        if let Ok(raw) = tokio::fs::read_to_string(take_dir.join(TITLE_FILE)).await {
            if let Some(generated) = sanitize_generated_title(&raw) {
                state
                    .library
                    .rename_project(&project.id, &generated)
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    let summary = if outcome.response_text.trim().is_empty() {
        req.free_text_prompt.clone()
    } else {
        outcome.response_text.trim().to_string()
    };

    state
        .library
        .insert_take(NewTakeInput {
            project_id: &project.id,
            label: &format!("Take {next_num}"),
            mode: req.mode,
            model: req.model.cli_id(),
            twin_fidelity: req.song.twin_fidelity,
            prompt_summary: &summary,
            agy_conversation_id: outcome.conversation_id.as_deref(),
            wav_path: wav_opt.as_deref(),
            m4a_path: m4a_opt.as_deref(),
            intro_clip_path: intro_opt.as_deref(),
            qa_report: qa_opt.as_ref(),
            artworks: &artworks,
        })
        .map_err(|e| e.to_string())?;

    state
        .library
        .get_project(&project.id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn refine_take(
    app: AppHandle,
    state: State<'_, StudioState>,
    project_id: String,
    take_id: String,
    instruction: String,
    model: NeonModel,
    regenerate_audio: bool,
    regenerate_artwork: bool,
) -> Result<ProjectRecord, String> {
    let project = state
        .library
        .get_project(&project_id)
        .map_err(|e| e.to_string())?;
    let prev_take = project
        .takes
        .iter()
        .find(|t| t.id == take_id)
        .ok_or_else(|| TAKE_NOT_FOUND.to_string())?
        .clone();

    let prev_take_dir = state
        .library
        .projects_dir()
        .join(&project.id)
        .join(format!("take_{:02}", prev_take.take_number));

    let next_num = state
        .library
        .next_take_number(&project.id)
        .map_err(|e| e.to_string())?;
    let new_take_dir = state
        .library
        .prepare_take_dir(&project.id, next_num)
        .map_err(|e| e.to_string())?;

    let py_bin = state
        .ingest
        .ensure_dsp_runtime()
        .await
        .map_err(|e| e.to_string())?;

    let prompt = compile_refinement_prompt(
        &instruction,
        &new_take_dir.to_string_lossy(),
        &prev_take_dir.to_string_lossy(),
        &py_bin.to_string_lossy(),
        regenerate_audio,
        regenerate_artwork,
    );

    let extra_dirs = vec![state.dsp_dir.clone(), prev_take_dir.clone()];
    let job_id = uuid::Uuid::new_v4().to_string();
    let app_emitter = app.clone();
    let outcome = state
        .agy
        .run_turn(
            AgyTurnRequest {
                job_id: &job_id,
                model,
                prompt: &prompt,
                workspace_dir: &new_take_dir,
                extra_dirs: &extra_dirs,
                resume_conversation_id: prev_take.agy_conversation_id.as_deref(),
            },
            move |ev: AgyProgressEvent| {
                let _ = app_emitter.emit("klangbild://agy-progress", &ev);
            },
        )
        .await
        .map_err(|e| e.to_string())?;

    let (mut wav_opt, mut m4a_opt, mut intro_opt, mut qa_opt, mut artworks) =
        collect_take_artifacts(
            &state,
            &new_take_dir,
            prev_take.mode,
            MasteringPreset::ClubStudio,
            project.reference_dna.as_ref(),
        )
        .await?;

    // Preserve untouched assets from previous take if only audio or only artwork was refined
    if !regenerate_audio && wav_opt.is_none() {
        wav_opt = prev_take.wav_path.clone();
        m4a_opt = prev_take.m4a_path.clone();
        intro_opt = prev_take.intro_clip_path.clone();
        qa_opt = prev_take.qa_report.clone();
    }
    if !regenerate_artwork && artworks.is_empty() {
        artworks = prev_take.artworks.clone();
    }

    let short_label: String = instruction.chars().take(28).collect();
    let summary = if outcome.response_text.trim().is_empty() {
        instruction
    } else {
        outcome.response_text.trim().to_string()
    };

    state
        .library
        .insert_take(NewTakeInput {
            project_id: &project.id,
            label: &format!("Take {next_num} · {short_label}"),
            mode: prev_take.mode,
            model: model.cli_id(),
            twin_fidelity: prev_take.twin_fidelity,
            prompt_summary: &summary,
            agy_conversation_id: outcome
                .conversation_id
                .as_deref()
                .or(prev_take.agy_conversation_id.as_deref()),
            wav_path: wav_opt.as_deref(),
            m4a_path: m4a_opt.as_deref(),
            intro_clip_path: intro_opt.as_deref(),
            qa_report: qa_opt.as_ref(),
            artworks: &artworks,
        })
        .map_err(|e| e.to_string())?;

    state
        .library
        .get_project(&project.id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_take_bundle(
    state: State<'_, StudioState>,
    project_id: String,
    take_id: String,
    destination_dir: String,
) -> Result<ExportOutcome, String> {
    let project = state
        .library
        .get_project(&project_id)
        .map_err(|e| e.to_string())?;
    let take = project
        .takes
        .iter()
        .find(|t| t.id == take_id)
        .ok_or_else(|| TAKE_NOT_FOUND.to_string())?;

    let safe_title: String = project
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let bundle_dir = Path::new(&destination_dir).join(format!(
        "{} - Take {:02}",
        safe_title.trim(),
        take.take_number
    ));
    tokio::fs::create_dir_all(&bundle_dir).await.map_err(|e| {
        format!(
            "Der Exportordner {} konnte nicht angelegt werden: {}.",
            quoted_name(&bundle_dir),
            describe_io_error(&e)
        )
    })?;

    let mut exported = Vec::new();

    if let Some(ref wav) = take.wav_path {
        if Path::new(wav).exists() {
            let dst = bundle_dir.join(format!("{safe_title}.wav"));
            tokio::fs::copy(wav, &dst)
                .await
                .map_err(|e| export_error(&dst, &e))?;
            exported.push(dst.to_string_lossy().into_owned());
        }
    }

    let square_cover = take
        .artworks
        .iter()
        .find(|a| a.aspect_ratio == AspectRatio::SquareCover && Path::new(&a.file_path).exists());

    if let Some(ref m4a) = take.m4a_path {
        if Path::new(m4a).exists() {
            let dst = bundle_dir.join(format!("{safe_title}.m4a"));
            // Embed 1:1 cover artwork + clean artist/title tags directly into the exported M4A!
            if let Some(cov) = square_cover {
                let status = Command::new(&state.ingest.ffmpeg_bin)
                    .args([
                        "-y",
                        "-v",
                        "error",
                        "-i",
                        m4a,
                        "-i",
                        &cov.file_path,
                        "-map",
                        "0:a",
                        "-map",
                        "1:v",
                        "-c",
                        "copy",
                        "-disposition:v:0",
                        "attached_pic",
                        "-metadata",
                        &format!("title={}", project.title),
                        "-metadata",
                        &format!("artist={}", project.artist),
                        &dst.to_string_lossy(),
                    ])
                    .status()
                    .await;
                if !matches!(status, Ok(s) if s.success()) {
                    tokio::fs::copy(m4a, &dst)
                        .await
                        .map_err(|e| export_error(&dst, &e))?;
                }
            } else {
                tokio::fs::copy(m4a, &dst)
                    .await
                    .map_err(|e| export_error(&dst, &e))?;
            }
            exported.push(dst.to_string_lossy().into_owned());
        }
    }

    if let Some(ref clip) = take.intro_clip_path {
        if Path::new(clip).exists() {
            let dst = bundle_dir.join(format!("{safe_title} - 18s Drop.m4a"));
            tokio::fs::copy(clip, &dst)
                .await
                .map_err(|e| export_error(&dst, &e))?;
            exported.push(dst.to_string_lossy().into_owned());
        }
    }

    for art in &take.artworks {
        let src = Path::new(&art.file_path);
        if src.exists() {
            let dst = bundle_dir.join(art.aspect_ratio.filename_slug());
            tokio::fs::copy(src, &dst)
                .await
                .map_err(|e| export_error(&dst, &e))?;
            exported.push(dst.to_string_lossy().into_owned());
        }
    }

    Ok(ExportOutcome {
        export_dir: bundle_dir.to_string_lossy().into_owned(),
        exported_files: exported,
    })
}

async fn collect_take_artifacts(
    state: &StudioState,
    take_dir: &Path,
    mode: StudioMode,
    mastering: MasteringPreset,
    ref_dna: Option<&ReferenceDna>,
) -> Result<
    (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<QaReport>,
        Vec<ArtworkAsset>,
    ),
    String,
> {
    let wav_cand = take_dir.join("master.wav");
    let m4a_cand = take_dir.join("master.m4a");
    let qa_cand = take_dir.join("qa_report.json");

    let wav_opt = wav_cand
        .exists()
        .then(|| wav_cand.to_string_lossy().into_owned());
    let mut m4a_opt = m4a_cand
        .exists()
        .then(|| m4a_cand.to_string_lossy().into_owned());

    if wav_opt.is_some() && m4a_opt.is_none() {
        let _ = Command::new(&state.ingest.ffmpeg_bin)
            .args([
                "-y",
                "-v",
                "error",
                "-i",
                &wav_cand.to_string_lossy(),
                "-map_metadata",
                "-1",
                "-c:a",
                "aac",
                "-b:a",
                "320k",
                "-movflags",
                "+faststart",
                &m4a_cand.to_string_lossy(),
            ])
            .status()
            .await;
        if m4a_cand.exists() {
            m4a_opt = Some(m4a_cand.to_string_lossy().into_owned());
        }
    }

    // Ensure QA report exists if audio was generated
    if !matches!(mode, StudioMode::ImageOnly) && !qa_cand.exists() {
        if let Some(audio_p) = wav_opt.as_ref().or(m4a_opt.as_ref()) {
            let py = state.ingest.python_bin();
            let mut qa_cmd = Command::new(&py);
            qa_cmd.current_dir(&state.dsp_dir).args([
                "-m",
                "klangbild_dsp.qa_verify",
                audio_p,
                "--target-lufs",
                &format!("{:.1}", mastering.target_lufs()),
                "--out",
                &qa_cand.to_string_lossy(),
            ]);
            let ref_file = take_dir.join("ReferenceDna.json");
            if ref_file.exists() {
                qa_cmd.arg("--ref-dna").arg(&ref_file);
            }
            let _ = qa_cmd.status().await;
        }
    }

    let qa_opt: Option<QaReport> = if qa_cand.exists() {
        tokio::fs::read_to_string(&qa_cand)
            .await
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    } else {
        None
    };

    // Optional 18-second game intro drop clip
    let mut intro_opt = None;
    if matches!(mastering, MasteringPreset::GameSoundtrack) && wav_cand.exists() {
        let drop_sec = ref_dna
            .and_then(|d| {
                d.sections
                    .iter()
                    .find(|s| s.role == "drop")
                    .map(|s| s.time_start_sec)
            })
            .unwrap_or(15.0);
        let clip_path = take_dir.join("intro_18s.m4a");
        if state
            .ingest
            .render_intro_drop_clip(&wav_cand, &clip_path, drop_sec)
            .await
            .is_ok()
        {
            intro_opt = Some(clip_path.to_string_lossy().into_owned());
        }
    }

    // Collect artworks from `take_dir/artwork/` (and any root PNGs created by generate_image)
    let mut artworks = Vec::new();
    let art_dir = take_dir.join("artwork");
    for ratio in [
        AspectRatio::SquareCover,
        AspectRatio::WideStage,
        AspectRatio::VerticalStory,
    ] {
        let p = art_dir.join(ratio.filename_slug());
        if p.exists() {
            artworks.push(ArtworkAsset {
                aspect_ratio: ratio,
                file_path: p.to_string_lossy().into_owned(),
            });
        }
    }

    if artworks.is_empty() {
        for dir in [&art_dir, take_dir] {
            if let Ok(mut rd) = tokio::fs::read_dir(dir).await {
                while let Ok(Some(entry)) = rd.next_entry().await {
                    let p = entry.path();
                    if klangbild_ingest::is_image_file(&p) {
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                        let ratio = if name.contains("16x9")
                            || name.contains("stage")
                            || name.contains("wide")
                        {
                            AspectRatio::WideStage
                        } else if name.contains("9x16") || name.contains("story") {
                            AspectRatio::VerticalStory
                        } else {
                            AspectRatio::SquareCover
                        };
                        artworks.push(ArtworkAsset {
                            aspect_ratio: ratio,
                            file_path: p.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
        }
    }

    Ok((wav_opt, m4a_opt, intro_opt, qa_opt, artworks))
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let data_dir = default_data_dir();
    let dsp_dir = discover_dsp_dir(&data_dir);
    let cache_dir = data_dir.join("cache");
    let library =
        StudioLibrary::open(&data_dir).expect("failed to initialize klangbild SQLite library");
    let ingest = IngestPipeline::discover(dsp_dir.clone(), cache_dir);
    let agy = AgyRunner::discover();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(StudioState {
            library,
            ingest,
            agy,
            dsp_dir,
            data_dir,
        })
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_title("klangbild");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_studio_status,
            ingest_local_reference,
            ingest_url_reference,
            list_projects,
            get_project,
            delete_project,
            create_work,
            refine_take,
            cancel_generation,
            read_media_base64,
            export_take_bundle,
        ])
        .run(tauri::generate_context!())
        .expect("error while running klangbild desktop application");
}

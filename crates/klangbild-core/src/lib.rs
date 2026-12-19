pub mod errors;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioMode {
    SongAndArtwork,
    SongOnly,
    ImageOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeonModel {
    #[serde(rename = "gemini-4-neon-high")]
    NeonHigh,
    #[serde(rename = "gemini-4-neon-xhigh")]
    NeonXHigh,
    #[serde(rename = "gemini-4-neon-medium")]
    NeonMedium,
    #[serde(rename = "gemini-4-neon-low")]
    NeonLow,
}

impl NeonModel {
    pub fn cli_id(self) -> &'static str {
        match self {
            Self::NeonHigh => "gemini-4-neon-high",
            Self::NeonXHigh => "gemini-4-neon-xhigh",
            Self::NeonMedium => "gemini-4-neon-medium",
            Self::NeonLow => "gemini-4-neon-low",
        }
    }

    pub fn default_effort(self) -> &'static str {
        match self {
            Self::NeonXHigh => "xhigh",
            Self::NeonHigh => "high",
            Self::NeonMedium => "medium",
            Self::NeonLow => "low",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwinFidelityTier {
    /// 75..=100 % (Default 85 %): Tightly anchored to reference BPM, Key/Camelot, swing pocket,
    /// 4-bar section dramaturgy & spectral warmth, with an original sibling melody & fresh charm.
    CloseTwin,
    /// 45..=74 %: Shares genre groove, tempo zone & emotional turnaround with fresh instrumentation.
    BalancedHomage,
    /// 0..=44 %: Transfers harmonic soul into a new genre/tempo reinterpretation.
    FreeReimagination,
}

impl TwinFidelityTier {
    pub fn from_percent(pct: u8) -> Self {
        match pct {
            75..=100 => Self::CloseTwin,
            45..=74 => Self::BalancedHomage,
            _ => Self::FreeReimagination,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocalMode {
    AutoFromReference,
    Instrumental,
    FormantChoir,
    VocoderHook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteringPreset {
    /// -10.8 LUFS, True Peak <= -1.5 dBFS (punchy modern release / club / trailer)
    ClubStudio,
    /// -14.0 LUFS, True Peak <= -1.5 dBFS (Spotify / Apple Music / YouTube standard)
    Streaming,
    /// -16.0 LUFS + 18-second high-impact drop clip (in-game radio / B2B showcase ready)
    GameSoundtrack,
}

impl MasteringPreset {
    pub fn target_lufs(self) -> f64 {
        match self {
            Self::ClubStudio => -10.8,
            Self::Streaming => -14.0,
            Self::GameSoundtrack => -16.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurationPreset {
    MatchReference,
    Loop30s,
    Compact120s,
    Radio165s,
    FullAnthem240s,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AspectRatio {
    #[serde(rename = "1:1")]
    SquareCover,
    #[serde(rename = "16:9")]
    WideStage,
    #[serde(rename = "9:16")]
    VerticalStory,
}

impl AspectRatio {
    pub fn filename_slug(self) -> &'static str {
        match self {
            Self::SquareCover => "cover_1x1.png",
            Self::WideStage => "stage_16x9.png",
            Self::VerticalStory => "story_9x16.png",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SquareCover => "1:1 Vinyl / Single Cover (1024×1024)",
            Self::WideStage => "16:9 YouTube / Stage Visual",
            Self::VerticalStory => "9:16 Story / Reel Card",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionBlock {
    pub bar_start: u32,
    pub bar_end: u32,
    pub time_start_sec: f64,
    pub role: String,
    pub energy: f64,
    pub drums: f64,
    pub bass: f64,
    pub harmony: f64,
    pub vocals: f64,
    pub stereo_width: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepNote {
    pub step: u32,
    pub midi: i32,
    pub note: String,
    pub hz: f64,
    pub energy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceDna {
    pub source_title: String,
    pub analysis_backend: String,
    pub duration_sec: f64,
    pub bpm: f64,
    pub beat_offset_ms: f64,
    pub swing_ms: f64,
    pub swing_percent: f64,
    pub total_bars: u32,
    pub key_name: String,
    pub camelot: String,
    pub chord_loop_4bar: Vec<String>,
    pub chroma_12: BTreeMap<String, f64>,
    pub stem_shares: BTreeMap<String, f64>,
    pub has_prominent_vocals: bool,
    pub recommended_vocal_mode: String,
    pub lufs_integrated: f64,
    pub lra_lu: f64,
    pub true_peak_dbfs: f64,
    pub octave_spectrum_db: BTreeMap<String, f64>,
    pub drum_grid_16: BTreeMap<String, Vec<f64>>,
    pub top_bass_notes: Vec<String>,
    pub top_lead_notes: Vec<String>,
    pub bass_sequence_32: Vec<StepNote>,
    pub lead_motif_contour_32: Vec<StepNote>,
    pub sections: Vec<SectionBlock>,
    pub waveform_peaks: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongParams {
    /// 0..=100 %, default 85 % ("im Zweifel stark am Original orientieren")
    pub twin_fidelity: u8,
    pub bpm_override: Option<f64>,
    pub key_override: Option<String>,
    pub era_palette: String,
    pub vocal_mode: VocalMode,
    pub duration_preset: DurationPreset,
    pub mastering_preset: MasteringPreset,
    pub punch_amount: u8,
    pub warmth_amount: u8,
}

impl Default for SongParams {
    fn default() -> Self {
        Self {
            twin_fidelity: 85,
            bpm_override: None,
            key_override: None,
            era_palette: "auto_reference".to_string(),
            vocal_mode: VocalMode::AutoFromReference,
            duration_preset: DurationPreset::MatchReference,
            mastering_preset: MasteringPreset::ClubStudio,
            punch_amount: 72,
            warmth_amount: 65,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtworkParams {
    pub enabled: bool,
    pub twin_fidelity: u8,
    pub aspect_ratios: Vec<AspectRatio>,
    pub visual_style: String,
    pub color_mood: String,
    pub include_typography: bool,
    pub title_overlay: Option<String>,
}

impl Default for ArtworkParams {
    fn default() -> Self {
        Self {
            enabled: true,
            twin_fidelity: 82,
            aspect_ratios: vec![AspectRatio::SquareCover, AspectRatio::WideStage],
            visual_style: "reference_inspired_vinyl".to_string(),
            color_mood: "auto_from_sound_and_ref".to_string(),
            include_typography: false,
            title_overlay: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWorkRequest {
    pub project_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub mode: StudioMode,
    pub model: NeonModel,
    pub reference_audio_path: Option<String>,
    pub reference_image_path: Option<String>,
    pub reference_dna_path: Option<String>,
    pub song: SongParams,
    pub artwork: ArtworkParams,
    pub free_text_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QaReport {
    pub passed: bool,
    pub duration_sec: f64,
    pub noise_floor_hf_p10_db: f64,
    pub noise_floor_hf_p50_db: f64,
    pub hf_crest_db: f64,
    pub lufs_integrated: f64,
    pub lra_lu: f64,
    pub true_peak_dbfs: f64,
    pub octave_spectrum_db: BTreeMap<String, f64>,
    pub spectral_rmse_db: f64,
    pub similarity_score: f64,
    pub waveform_peaks: Vec<f64>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtworkAsset {
    pub aspect_ratio: AspectRatio,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TakeRecord {
    pub id: String,
    pub project_id: String,
    pub take_number: u32,
    pub label: String,
    pub mode: StudioMode,
    pub model: String,
    pub twin_fidelity: u8,
    pub prompt_summary: String,
    pub agy_conversation_id: Option<String>,
    pub wav_path: Option<String>,
    pub m4a_path: Option<String>,
    pub intro_clip_path: Option<String>,
    pub qa_report: Option<QaReport>,
    pub artworks: Vec<ArtworkAsset>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source_kind: String,
    pub source_origin: String,
    pub reference_audio_path: Option<String>,
    pub reference_image_path: Option<String>,
    pub reference_dna: Option<ReferenceDna>,
    pub takes: Vec<TakeRecord>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgyProgressEvent {
    Started {
        job_id: String,
        model: String,
    },
    ConversationInitialized {
        job_id: String,
        conversation_id: String,
    },
    AgentDelta {
        job_id: String,
        step_index: u32,
        step_type: String,
        text: String,
    },
    PhaseChanged {
        job_id: String,
        phase: String,
        detail: String,
    },
    Completed {
        job_id: String,
        conversation_id: Option<String>,
        duration_seconds: f64,
    },
    Failed {
        job_id: String,
        error: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaLine {
    pub family: String,
    pub window: String,
    pub remaining_percent: u8,
    pub resets_at: Option<String>,
}

/// Compiles the full clean-room Antigravity CLI task prompt for a new creation turn.
/// File inside a take directory where `agy` writes the title it invented
/// when the user left the title field empty.
pub const TITLE_FILE: &str = "title.txt";

/// Fallback project title while `agy` has not (yet) named the work.
pub const UNTITLED: &str = "Unbenanntes Werk";

/// The title the user typed, or `None` if `agy` should name the work.
pub fn user_supplied_title(req: &CreateWorkRequest) -> Option<&str> {
    Some(req.title.trim()).filter(|t| !t.is_empty() && *t != UNTITLED)
}

/// Cleans the raw content of [`TITLE_FILE`]: first non-empty line, surrounding
/// quotes and markdown markers stripped, whitespace collapsed, max 80 chars.
pub fn sanitize_generated_title(raw: &str) -> Option<String> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    let stripped = line
        .trim_start_matches(['#', '*', '-', ' '])
        .trim_end_matches('*')
        .trim()
        .trim_matches(['"', '\'', '„', '“', '”', '«', '»', '`'])
        .trim();
    let collapsed = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(
        collapsed
            .chars()
            .take(80)
            .collect::<String>()
            .trim_end()
            .to_string(),
    )
}

pub fn compile_creation_prompt(
    req: &CreateWorkRequest,
    dna: Option<&ReferenceDna>,
    dsp_root_dir: &str,
    python_bin: &str,
    take_dir: &str,
) -> String {
    let tier = TwinFidelityTier::from_percent(req.song.twin_fidelity);
    let tier_rules = match tier {
        TwinFidelityTier::CloseTwin => format!(
            "CLOSE SONIC & GROOVE TWIN ({}% — 'Im Zweifel stark am Original orientieren'):\n\
             - Lock exact tempo (within ±0.5 BPM of target), exact Key/Camelot mode, and exact 16th-note swing pocket.\n\
             - Mirror the reference's 4-bar structural section dramaturgy (Intro, Drops, Breakdown 'Eye of the Storm', Climax, Outro) at the same relative proportions.\n\
             - Match the reference's drum transient pattern, bass rhythm/register, and 10-band octave spectral tilt within ±2.5 dB.\n\
             - Compose an ORIGINAL, charismatic sibling melody & chord voicing turnarounds that capture the exact emotional goosebumps of the reference WITHOUT 1:1 melody cloning or raw sample copying.",
            req.song.twin_fidelity
        ),
        TwinFidelityTier::BalancedHomage => format!(
            "BALANCED CHARACTER HOMAGE ({}%):\n\
             - Preserve the reference's core groove feel, tempo zone (±4 %), and harmonic mood.\n\
             - Bring fresh arrangement flourishes, new counter-melodies, and distinctive timbral layering.",
            req.song.twin_fidelity
        ),
        TwinFidelityTier::FreeReimagination => format!(
            "CREATIVE REIMAGINATION ({}%):\n\
             - Translate the harmonic soul and emotional arc of the reference into a fresh stylistic statement guided by the Era/Palette & Free-Text instructions.",
            req.song.twin_fidelity
        ),
    };

    let user_title = user_supplied_title(req);
    let title_line = match user_title {
        Some(t) => format!("Project Title: \"{t}\""),
        None => format!(
            "Project Title: none given — YOU name this work. Invent one short, original, evocative title \
             (1–4 words, no quotes, no artist name, no reference/third-party titles or trademarks) that fits \
             the musical and visual character you create, and write ONLY that title as a single line to `{take_dir}/{TITLE_FILE}`."
        ),
    };

    let mut sections = Vec::new();
    sections.push(format!(
        "You are the master audio-DSP composer & visual art director inside **klangbild**.\n\
         {} | Artist Tag: \"{}\"\n\
         Workspace for this Take: `{}`",
        title_line, req.artist, take_dir
    ));

    if let Some(d) = dna {
        let target_bpm = req.song.bpm_override.unwrap_or(d.bpm);
        let target_key = req
            .song
            .key_override
            .clone()
            .unwrap_or_else(|| d.key_name.clone());
        let target_dur = match req.song.duration_preset {
            DurationPreset::MatchReference => d.duration_sec.clamp(45.0, 270.0),
            DurationPreset::Loop30s => 30.0,
            DurationPreset::Compact120s => 120.0,
            DurationPreset::Radio165s => 165.0,
            DurationPreset::FullAnthem240s => 240.0,
        };
        sections.push(format!(
            "## Extracted Reference Musical DNA (Clean-Room Numeric Blueprint)\n\
             - Full blueprint JSON file: `{}`\n\
             - Reference Source: \"{}\" ({:.1}s, Backend: {})\n\
             - Target Tempo: **{:.2} BPM** (Reference: {:.2} BPM, Swing: {:.1}% / +{:.2} ms)\n\
             - Target Key: **{}** (Reference: {} / Camelot {})\n\
             - Reference 4-Bar Chord Loop: `{:?}`\n\
             - Dominant Bass Notes: `{:?}` | Dominant Lead Notes: `{:?}`\n\
             - Stem Energy Shares: `{:?}` (Prominent Vocals: {})\n\
             - Reference Loudness: {:.2} LUFS (LRA {:.2} LU) | Target Duration: ~{:.0}s\n\
             - 10-Band Reference Octave Spectrum (dBFS): `{:?}`",
            req.reference_dna_path
                .as_deref()
                .unwrap_or("ReferenceDna.json"),
            d.source_title,
            d.duration_sec,
            d.analysis_backend,
            target_bpm,
            d.bpm,
            d.swing_percent,
            d.swing_ms,
            target_key,
            d.key_name,
            d.camelot,
            d.chord_loop_4bar,
            d.top_bass_notes,
            d.top_lead_notes,
            d.stem_shares,
            d.has_prominent_vocals,
            d.lufs_integrated,
            d.lra_lu,
            target_dur,
            d.octave_spectrum_db,
        ));
    }

    if !matches!(req.mode, StudioMode::ImageOnly) {
        let target_lufs = req.song.mastering_preset.target_lufs();
        sections.push(format!(
            "## Task A — Zero-Noise 48/96 kHz Procedural Music Synthesis\n\
             {}\n\n\
             Studio Parameters:\n\
             - Era / Instrument Palette: `{}`\n\
             - Vocal Mode: `{:?}` (NEVER use noisy TTS speech static; use `synth_formant_choir` or expressive instrumental leads)\n\
             - Punch: `{}%` | Analog Warmth: `{}%`\n\
             - Target Mastering Loudness: `{:.1} LUFS` (True Peak <= -1.5 dBFS)\n\n\
             Mandatory Execution Steps:\n\
             1. Read `{}/ReferenceDna.json` if present to study the exact 16-step `drum_grid_16`, `bass_sequence_32`, `lead_motif_contour_32`, and `sections` energy map.\n\
             2. Write `{}/compose_track.py` importing our pre-installed Zero-Noise DSP library from `{}` (`sys.path.insert(0, \"{}\")`, `import klangbild_dsp as kd`).\n\
                - Available primitives in `klangbild_dsp`: `SR`, `midi_to_hz`, `note_to_midi`, `bandlimited_saw`, `bandlimited_square`, `bandlimited_supersaw`, `analytical_sync_lead`, `fm_operator_pair`, `biquad_lp`, `biquad_hp`, `biquad_bp`, `biquad_peaking_eq`, `oversample_2x_saturate`, `add_clip`, `stereo_chorus`, `velvet_hall_reverb`, `dotted_eighth_delay`, `apply_sidechain_duck`, `master_bus`, `export_master_files`, `synth_kick`, `synth_snare_clap`, `synth_hat`, `synth_tom`, `synth_bass_note`, `synth_piano_chord`, `synth_guitar`, `synth_string_pad`, `synth_brass_stab`, `synth_formant_choir`, `verify_master`.\n\
                - You may also craft custom band-limited instruments on top of these primitives, strictly obeying: NO naive modulo saw/square (`f*t % 1`), NO `tanh` on broadband drum noise, NO white-noise reverb IRs, NO sampling of the reference audio file!\n\
             3. Export `{}/master.wav` and `{}/master.m4a` via `kd.export_master_files(...)` and run `kd.verify_master(...)` writing `{}/qa_report.json`.\n\
             4. Run the script with `{}` (`{} {}/compose_track.py`). Inspect `{}/qa_report.json`: if `passed` is `false` or `spectral_rmse_db > 5.5`, refine the mix/EQ/arrangement and re-run until `qa_report.json` passes cleanly!",
            tier_rules,
            req.song.era_palette,
            req.song.vocal_mode,
            req.song.punch_amount,
            req.song.warmth_amount,
            target_lufs,
            take_dir,
            take_dir,
            dsp_root_dir,
            dsp_root_dir,
            take_dir,
            take_dir,
            take_dir,
            python_bin,
            python_bin,
            take_dir,
            take_dir,
        ));
    }

    if matches!(req.mode, StudioMode::SongAndArtwork | StudioMode::ImageOnly)
        && req.artwork.enabled
        && !req.artwork.aspect_ratios.is_empty()
    {
        let ref_img_note = req
            .reference_image_path
            .as_deref()
            .map(|p| {
                format!(
                    "- View the reference image/thumbnail at `{}` first (`view_file`) and orient the visual composition, palette, lighting mood, and atmosphere at **{}% Visual Twin-Fidelity** while creating a fresh original artwork (never copy third-party logos or artist names).",
                    p, req.artwork.twin_fidelity
                )
            })
            .unwrap_or_else(|| {
                "- Derive the visual world directly from the musical mood, tempo energy, era palette, and free-text art direction.".to_string()
            });

        let ratio_lines: Vec<String> = req
            .artwork
            .aspect_ratios
            .iter()
            .map(|r| {
                format!(
                    "  - `{}` -> save exact PNG to `{}/artwork/{}`",
                    r.label(),
                    take_dir,
                    r.filename_slug()
                )
            })
            .collect();

        let typo_rule = if req.artwork.include_typography {
            match req
                .artwork
                .title_overlay
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .or(user_title)
            {
                Some(t) => format!("Include clean editorial typography reading \"{t}\" if tasteful."),
                None => format!(
                    "Include clean editorial typography reading the title you wrote to `{take_dir}/{TITLE_FILE}` if tasteful."
                ),
            }
        } else {
            "Pure artwork without text/watermarks/logos (zero third-party trademarks).".to_string()
        };

        sections.push(format!(
            "## Task B — Visual Artwork Suite (Nano Banana)\n\
             {}\n\
             - Visual Style Preset: `{}` | Color Mood: `{}`\n\
             - Typography Rule: {}\n\
             - Use your built-in `generate_image` tool (or `image-generator` subagent) and ensure the generated PNG files exist at these exact paths inside `{}/artwork/`:\n{}",
            ref_img_note,
            req.artwork.visual_style,
            req.artwork.color_mood,
            typo_rule,
            take_dir,
            ratio_lines.join("\n"),
        ));
    }

    if !req.free_text_prompt.trim().is_empty() {
        sections.push(format!(
            "## Creative Director Free-Text Brief (Highest Priority Nuances)\n{}",
            req.free_text_prompt.trim()
        ));
    }

    sections.push(
        "## Completion Summary\n\
         When all requested files (`master.wav`, `master.m4a`, `qa_report.json` and/or `artwork/*.png`) are verified on disk, output a concise 3-bullet German studio summary describing the musical & visual character created."
            .to_string(),
    );

    sections.join("\n\n")
}

/// Compiles a follow-up refinement prompt for `agy --resume <conversation_id>`.
pub fn compile_refinement_prompt(
    instruction: &str,
    new_take_dir: &str,
    previous_take_dir: &str,
    python_bin: &str,
    regenerate_audio: bool,
    regenerate_artwork: bool,
) -> String {
    format!(
        "## Studio Refinement Request ('Nachschärfen')\n\
         Previous take directory: `{}`\n\
         New output take directory: `{}`\n\n\
         User Refinement Direction:\n\
         > {}\n\n\
         Instructions:\n\
         - Copy or adapt from `{}` into `{}` so the previous take remains untouched.\n\
         - Audio update requested: `{}` (if true, update `{}/compose_track.py`, run with `{}`, and ensure `{}/master.wav`, `{}/master.m4a`, and `{}/qa_report.json` pass the Zero-Noise QA gate).\n\
         - Artwork update requested: `{}` (if true, generate updated PNGs into `{}/artwork/` matching the same filenames).\n\
         - Reply with a short German summary of what you refined.",
        previous_take_dir,
        new_take_dir,
        instruction.trim(),
        previous_take_dir,
        new_take_dir,
        regenerate_audio,
        new_take_dir,
        python_bin,
        new_take_dir,
        new_take_dir,
        new_take_dir,
        regenerate_artwork,
        new_take_dir,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request(twin: u8, mode: StudioMode) -> CreateWorkRequest {
        CreateWorkRequest {
            project_id: None,
            title: "Riviera Horizon".to_string(),
            artist: "klangbild Studio".to_string(),
            mode,
            model: NeonModel::NeonHigh,
            reference_audio_path: Some("/tmp/ref.m4a".to_string()),
            reference_image_path: Some("/tmp/thumb.jpg".to_string()),
            reference_dna_path: Some("/tmp/take1/ReferenceDna.json".to_string()),
            song: SongParams {
                twin_fidelity: twin,
                ..SongParams::default()
            },
            artwork: ArtworkParams::default(),
            free_text_prompt: "Warmer Rhodes-Breakdown vor dem letzten Drop.".to_string(),
        }
    }

    #[test]
    fn default_twin_fidelity_is_close_twin_85_percent() {
        let def = SongParams::default();
        assert_eq!(def.twin_fidelity, 85);
        assert_eq!(
            TwinFidelityTier::from_percent(def.twin_fidelity),
            TwinFidelityTier::CloseTwin
        );
        assert_eq!(
            TwinFidelityTier::from_percent(60),
            TwinFidelityTier::BalancedHomage
        );
        assert_eq!(
            TwinFidelityTier::from_percent(25),
            TwinFidelityTier::FreeReimagination
        );
    }

    #[test]
    fn prompt_compiler_enforces_close_twin_zero_noise_and_artwork_paths() {
        let req = sample_request(88, StudioMode::SongAndArtwork);
        let prompt = compile_creation_prompt(
            &req,
            None,
            "/opt/klangbild/dsp",
            "/opt/klangbild/dsp/.venv/bin/python",
            "/tmp/take1",
        );

        assert!(prompt.contains("CLOSE SONIC & GROOVE TWIN (88%"));
        assert!(prompt.contains("WITHOUT 1:1 melody cloning or raw sample copying"));
        assert!(prompt.contains("klangbild_dsp"));
        assert!(prompt.contains("cover_1x1.png"));
        assert!(prompt.contains("stage_16x9.png"));
        assert!(prompt.contains("Warmer Rhodes-Breakdown vor dem letzten Drop."));
    }

    #[test]
    fn empty_title_asks_agy_to_name_the_work() {
        let mut req = sample_request(85, StudioMode::SongAndArtwork);
        req.title = "   ".to_string();
        req.artwork.include_typography = true;
        let prompt = compile_creation_prompt(&req, None, "/opt/dsp", "python", "/tmp/take1");
        assert!(prompt.contains("YOU name this work"));
        assert!(prompt.contains("/tmp/take1/title.txt"));
        assert!(prompt.contains("reading the title you wrote to `/tmp/take1/title.txt`"));
        assert!(!prompt.contains("Project Title: \"   \""));

        req.title = UNTITLED.to_string();
        assert!(user_supplied_title(&req).is_none());
    }

    #[test]
    fn given_title_is_used_verbatim_and_no_title_file_requested() {
        let mut req = sample_request(85, StudioMode::SongAndArtwork);
        req.artwork.include_typography = true;
        let prompt = compile_creation_prompt(&req, None, "/opt/dsp", "python", "/tmp/take1");
        assert!(prompt.contains("Project Title: \"Riviera Horizon\""));
        assert!(prompt.contains("typography reading \"Riviera Horizon\""));
        assert!(!prompt.contains("title.txt"));
    }

    #[test]
    fn generated_title_is_sanitized() {
        assert_eq!(
            sanitize_generated_title("\n  \"Neon Tide\"\n"),
            Some("Neon Tide".into())
        );
        assert_eq!(
            sanitize_generated_title("# **Glass  Harbour**"),
            Some("Glass Harbour".into())
        );
        assert_eq!(
            sanitize_generated_title("„Abendrot“"),
            Some("Abendrot".into())
        );
        assert_eq!(sanitize_generated_title("  \n \"\" \n"), None);
        assert_eq!(
            sanitize_generated_title(&"x".repeat(200)).map(|t| t.len()),
            Some(80)
        );
    }

    #[test]
    fn image_only_mode_skips_music_synthesis_section() {
        let req = sample_request(80, StudioMode::ImageOnly);
        let prompt = compile_creation_prompt(&req, None, "/dsp", "/py", "/tmp/img_take");
        assert!(!prompt.contains("Task A — Zero-Noise"));
        assert!(prompt.contains("Task B — Visual Artwork Suite"));
    }
}

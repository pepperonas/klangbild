export type StudioMode = 'song_and_artwork' | 'song_only' | 'image_only'

export type NeonModel =
  | 'gemini-4-neon-high'
  | 'gemini-4-neon-xhigh'
  | 'gemini-4-neon-medium'
  | 'gemini-4-neon-low'

export type VocalMode = 'auto_from_reference' | 'instrumental' | 'formant_choir' | 'vocoder_hook'

export type MasteringPreset = 'club_studio' | 'streaming' | 'game_soundtrack'

export type DurationPreset =
  | 'match_reference'
  | 'loop30s'
  | 'compact120s'
  | 'radio165s'
  | 'full_anthem240s'

export type AspectRatio = '1:1' | '16:9' | '9:16'

export interface SectionBlock {
  bar_start: number
  bar_end: number
  time_start_sec: number
  role: string
  energy: number
  drums: number
  bass: number
  harmony: number
  vocals: number
  stereo_width: number
}

export interface StepNote {
  step: number
  midi: number
  note: string
  hz: number
  energy: number
}

export interface ReferenceDna {
  source_title: string
  analysis_backend: string
  duration_sec: number
  bpm: number
  beat_offset_ms: number
  swing_ms: number
  swing_percent: number
  total_bars: number
  key_name: string
  camelot: string
  chord_loop_4bar: string[]
  chroma_12: Record<string, number>
  stem_shares: Record<string, number>
  has_prominent_vocals: boolean
  recommended_vocal_mode: string
  lufs_integrated: number
  lra_lu: number
  true_peak_dbfs: number
  octave_spectrum_db: Record<string, number>
  drum_grid_16: Record<string, number[]>
  top_bass_notes: string[]
  top_lead_notes: string[]
  bass_sequence_32: StepNote[]
  lead_motif_contour_32: StepNote[]
  sections: SectionBlock[]
  waveform_peaks: number[]
}

export interface IngestedReference {
  title: string
  source_kind: string
  source_origin: string
  audio_path: string | null
  image_path: string | null
  dna: ReferenceDna | null
  dna_json_path: string | null
}

export interface SongParams {
  twin_fidelity: number
  bpm_override: number | null
  key_override: string | null
  era_palette: string
  vocal_mode: VocalMode
  duration_preset: DurationPreset
  mastering_preset: MasteringPreset
  punch_amount: number
  warmth_amount: number
}

export interface ArtworkParams {
  enabled: boolean
  twin_fidelity: number
  aspect_ratios: AspectRatio[]
  visual_style: string
  color_mood: string
  include_typography: boolean
  title_overlay: string | null
}

export interface CreateWorkRequest {
  project_id: string | null
  title: string
  artist: string
  mode: StudioMode
  model: NeonModel
  reference_audio_path: string | null
  reference_image_path: string | null
  reference_dna_path: string | null
  song: SongParams
  artwork: ArtworkParams
  free_text_prompt: string
}

export interface QaReport {
  passed: boolean
  duration_sec: number
  noise_floor_hf_p10_db: number
  noise_floor_hf_p50_db: number
  hf_crest_db: number
  lufs_integrated: number
  lra_lu: number
  true_peak_dbfs: number
  octave_spectrum_db: Record<string, number>
  spectral_rmse_db: number
  similarity_score: number
  waveform_peaks: number[]
  issues: string[]
}

export interface ArtworkAsset {
  aspect_ratio: AspectRatio
  file_path: string
}

export interface TakeRecord {
  id: string
  project_id: string
  take_number: number
  label: string
  mode: StudioMode
  model: string
  twin_fidelity: number
  prompt_summary: string
  agy_conversation_id: string | null
  wav_path: string | null
  m4a_path: string | null
  intro_clip_path: string | null
  qa_report: QaReport | null
  artworks: ArtworkAsset[]
  created_at: string
}

export interface ProjectRecord {
  id: string
  title: string
  artist: string
  source_kind: string
  source_origin: string
  reference_audio_path: string | null
  reference_image_path: string | null
  reference_dna: ReferenceDna | null
  takes: TakeRecord[]
  created_at: string
  updated_at: string
}

export interface QuotaLine {
  family: string
  window: string
  remaining_percent: number
  resets_at: string | null
}

export interface StudioStatus {
  agy_bin: string
  agy_available: boolean
  yt_dlp_available: boolean
  ffmpeg_available: boolean
  dsp_ready: boolean
  data_dir: string
  quota: QuotaLine[]
}

export interface ExportOutcome {
  export_dir: string
  exported_files: string[]
}

export type AgyProgressEvent =
  | { kind: 'started'; job_id: string; model: string }
  | { kind: 'conversation_initialized'; job_id: string; conversation_id: string }
  | { kind: 'agent_delta'; job_id: string; step_index: number; step_type: string; text: string }
  | { kind: 'phase_changed'; job_id: string; phase: string; detail: string }
  | { kind: 'completed'; job_id: string; conversation_id: string | null; duration_seconds: number }
  | { kind: 'failed'; job_id: string; error: string }

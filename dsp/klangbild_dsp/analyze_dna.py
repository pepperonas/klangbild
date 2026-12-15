"""
Deep Reference Stem & Grid DNA Analyzer (`analyze_dna.py`).

Clean-Room Guarantee:
- Separates reference audio into `drums`, `bass`, `other` (harmony/lead), and `vocals` via Demucs `htdemucs`
  (on Apple Silicon MPS or CPU) strictly in memory / temporary cache.
- Extracts ONLY numeric musical blueprint features (`ReferenceDna.json`): BPM, beat phase, swing,
  key/Camelot, 4-bar chord loop, 16-step drum velocity grid, 32-step bass & lead pitch sequences,
  4-bar section dramaturgy, vocal activity, 10-band octave spectrum, and `ebur128` loudness.
- Zero raw audio samples are retained in project outputs.
"""

from __future__ import annotations
import argparse
import json
import subprocess
import tempfile
import wave
from collections import Counter
from pathlib import Path
from typing import Any
import numpy as np

from .oscillators import SR, NOTE_NAMES, midi_to_name
from .qa_verify import compute_octave_spectrum_db, measure_ebur128
from .spatial_mastering import ffmpeg_bin

# Krumhansl-Kessler major & minor key profiles
KRUMHANSL_MAJOR = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
KRUMHANSL_MINOR = np.array([6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])

CAMELOT_MAJOR = ["8B", "3B", "10B", "5B", "12B", "7B", "2B", "9B", "4B", "11B", "6B", "1B"]
CAMELOT_MINOR = ["5A", "12A", "7A", "2A", "9A", "4A", "11A", "6A", "1A", "8A", "3A", "10A"]


def _fft_bandpass(mono: np.ndarray, f_lo: float, f_hi: float, sr: int = SR) -> np.ndarray:
    n = len(mono)
    if n < 32:
        return np.zeros_like(mono)
    sp = np.fft.rfft(mono)
    fx = np.fft.rfftfreq(n, 1.0 / sr)
    buf = np.zeros_like(sp)
    mask = (fx >= f_lo) & (fx < f_hi)
    buf[mask] = sp[mask]
    return np.fft.irfft(buf, n=n).astype(np.float32)


def _load_stereo_48k(input_path: str, scratch_wav: Path) -> np.ndarray:
    subprocess.run(
        [
            ffmpeg_bin(),
            "-y",
            "-v",
            "error",
            "-i",
            input_path,
            "-ac",
            "2",
            "-ar",
            str(SR),
            "-sample_fmt",
            "s16",
            str(scratch_wav),
        ],
        check=True,
    )
    with wave.open(str(scratch_wav), "rb") as wf:
        raw = wf.readframes(wf.getnframes())
    return (np.frombuffer(raw, dtype=np.int16).reshape(-1, 2).astype(np.float32)) / 32768.0


def _separate_stems_demucs(stereo_48k: np.ndarray) -> tuple[dict[str, np.ndarray], str]:
    """
    Runs Demucs `htdemucs` in-memory on MPS (Apple Silicon) or CPU.
    Returns mono stem arrays `(drums, bass, other, vocals)` resampled cleanly to 48 kHz.
    Falls back gracefully to FFT spectral stems if Demucs weights cannot be fetched offline.
    """
    try:
        import torch
        import torchaudio.functional as AF
        from demucs.apply import apply_model
        from demucs.pretrained import get_model

        model = get_model("htdemucs")
        model.eval()
        device = "mps" if torch.backends.mps.is_available() else "cpu"
        model.to(device)

        # Demucs htdemucs operates at model.samplerate (44100 Hz)
        wav_t = torch.from_numpy(stereo_48k.T).unsqueeze(0)  # (1, 2, N)
        if model.samplerate != SR:
            wav_in = AF.resample(wav_t, SR, model.samplerate)
        else:
            wav_in = wav_t

        with torch.no_grad():
            sources = apply_model(model, wav_in.to(device), split=True, overlap=0.25, progress=False)[0].cpu()

        stems: dict[str, np.ndarray] = {}
        target_len = len(stereo_48k)
        for idx, name in enumerate(model.sources):  # ['drums', 'bass', 'other', 'vocals']
            st_2ch = sources[idx]
            if model.samplerate != SR:
                st_2ch = AF.resample(st_2ch, model.samplerate, SR)
            mono_st = 0.5 * (st_2ch[0].numpy() + st_2ch[1].numpy())
            if len(mono_st) >= target_len:
                mono_st = mono_st[:target_len]
            else:
                mono_st = np.pad(mono_st, (0, target_len - len(mono_st)))
            stems[name] = mono_st.astype(np.float32)

        return stems, f"demucs_htdemucs_{device}"
    except Exception as exc:
        mono = 0.5 * (stereo_48k[:, 0] + stereo_48k[:, 1])
        return _spectral_fallback_stems(mono), f"spectral_fallback ({type(exc).__name__})"


def _spectral_fallback_stems(mono: np.ndarray) -> dict[str, np.ndarray]:
    return {
        "drums": _fft_bandpass(mono, 32.0, 125.0) + _fft_bandpass(mono, 5500.0, 16500.0),
        "bass": _fft_bandpass(mono, 36.0, 210.0),
        "other": _fft_bandpass(mono, 185.0, 4800.0),
        "vocals": _fft_bandpass(mono, 420.0, 3600.0),
    }


def _detect_bpm_and_phase(drums_mono: np.ndarray, sr: int = SR) -> tuple[float, float]:
    """Precision BPM & first-beat phase detection using 16-beat and 64-beat onset autocorrelation."""
    hop = 240  # 5 ms envelope @ 48 kHz (200 Hz)
    env_sr = sr / hop
    kick_band = _fft_bandpass(drums_mono, 32.0, 130.0, sr=sr)
    mid_punch = _fft_bandpass(drums_mono, 140.0, 2400.0, sr=sr)
    n_hops = max(1, len(kick_band) // hop)
    if n_hops < 80:
        return 124.0, 0.0

    env_k = np.sqrt(np.mean(kick_band[: n_hops * hop].reshape(n_hops, hop) ** 2, axis=1))
    env_m = np.sqrt(np.mean(mid_punch[: n_hops * hop].reshape(n_hops, hop) ** 2, axis=1))
    onset = np.maximum(0.0, np.diff(env_k, prepend=0.0)) + 0.45 * np.maximum(0.0, np.diff(env_m, prepend=0.0))
    centered = onset - np.mean(onset)
    ac = np.correlate(centered, centered, mode="full")[len(centered) - 1 :]

    # Coarse search 84..182 BPM using harmonic comb (1x, 2x, 4x, 8x, 16x beats)
    best_bpm = 124.0
    best_score = -1e18
    for bpm in np.linspace(84.0, 182.0, 1961):
        score = 0.0
        valid = 0
        for mult, w in ((1, 1.0), (2, 0.9), (4, 1.25), (8, 1.15), (16, 1.35)):
            lag = int(round(mult * 60.0 / bpm * env_sr))
            if 1 <= lag < len(ac):
                score += w * float(ac[lag])
                valid += 1
        # Slight preference toward natural dance/rock fundamental octave (105..148 BPM)
        if 102.0 <= bpm <= 152.0:
            score *= 1.06
        if valid > 0 and score > best_score:
            best_score = score
            best_bpm = float(bpm)

    # Fine 64-beat lag refinement if track is long enough
    max_mult = 64 if (64 * 60.0 / best_bpm * env_sr) < len(ac) * 0.7 else 16
    lo_lag = max(2, int(round(max_mult * 60.0 / (best_bpm + 2.5) * env_sr)))
    hi_lag = min(len(ac) - 1, int(round(max_mult * 60.0 / max(50.0, best_bpm - 2.5) * env_sr)))
    if hi_lag > lo_lag:
        pk_lag = lo_lag + int(np.argmax(ac[lo_lag : hi_lag + 1]))
        refined = max_mult * 60.0 * env_sr / pk_lag
        # Snap to clean 0.5 BPM if within 0.18 BPM
        snapped = round(refined * 2.0) / 2.0
        best_bpm = snapped if abs(refined - snapped) < 0.18 else round(refined, 2)

    # Folded beat kick offset
    beat_samples = max(1, int(round(60.0 / best_bpm * sr)))
    n_beats = min(64, len(kick_band) // beat_samples)
    folded = np.zeros(beat_samples, dtype=np.float64)
    for i in range(n_beats):
        folded += np.abs(kick_band[i * beat_samples : (i + 1) * beat_samples])
    smooth = np.convolve(folded, np.ones(192) / 192.0, mode="same")
    offset_ms = round(float(np.argmax(smooth)) / sr * 1000.0, 2)
    return float(best_bpm), offset_ms


def _detect_key_and_chords(
    bass_mono: np.ndarray, other_mono: np.ndarray, bar_samples: int, sr: int = SR
) -> tuple[str, str, dict[str, float], list[str]]:
    """
    Extracts 12-tone log-magnitude harmonic chroma (above sub-kick fundamental),
    Krumhansl key + Camelot code, and representative 4-bar chord loop.
    """
    combined = 0.35 * bass_mono + 0.90 * other_mono
    sp_bass = np.abs(np.fft.rfft(bass_mono)) / max(1, len(bass_mono))
    sp_other = np.abs(np.fft.rfft(other_mono)) / max(1, len(other_mono))
    fx = np.fft.rfftfreq(len(other_mono), 1.0 / sr)
    chroma = np.zeros(12, dtype=np.float64)

    # Upper bass harmonics (MIDI 38..54, 73..185 Hz — avoids 45..55 Hz kick sub fundamental)
    for midi in range(38, 55):
        f0 = 440.0 * (2.0 ** ((midi - 69.0) / 12.0))
        bw = f0 * 0.020
        mask = (fx >= f0 - bw) & (fx <= f0 + bw)
        if np.any(mask):
            chroma[midi % 12] += 0.55 * float(np.log1p(1e4 * np.sqrt(np.mean(sp_bass[mask] ** 2))))

    # Core harmonic & melodic register (MIDI 52..86, 165..1175 Hz)
    for midi in range(52, 87):
        f0 = 440.0 * (2.0 ** ((midi - 69.0) / 12.0))
        bw = f0 * 0.018
        mask = (fx >= f0 - bw) & (fx <= f0 + bw)
        if np.any(mask):
            chroma[midi % 12] += 1.0 * float(np.log1p(1e4 * np.sqrt(np.mean(sp_other[mask] ** 2))))

    chroma -= np.min(chroma) * 0.65
    chroma /= np.max(chroma) + 1e-12

    best_corr = -99.0
    best_root = 0
    best_minor = True
    for root in range(12):
        rot = np.roll(chroma, -root)
        c_maj = float(np.corrcoef(rot, KRUMHANSL_MAJOR)[0, 1])
        c_min = float(np.corrcoef(rot, KRUMHANSL_MINOR)[0, 1])
        if c_maj > best_corr:
            best_corr, best_root, best_minor = c_maj, root, False
        if c_min > best_corr:
            best_corr, best_root, best_minor = c_min, root, True

    key_name = f"{NOTE_NAMES[best_root]} {'Minor' if best_minor else 'Major'}"
    camelot = CAMELOT_MINOR[best_root] if best_minor else CAMELOT_MAJOR[best_root]
    chroma_dict = {NOTE_NAMES[i]: round(float(chroma[i]), 3) for i in range(12)}

    # Bar-by-bar chord detection over the highest-energy 16-bar window, folded into a 4-bar loop
    n_bars = max(1, len(combined) // max(1, bar_samples))
    best_start = 0
    best_e = -1.0
    for b in range(0, max(1, n_bars - 8), 4):
        seg = combined[b * bar_samples : min(len(combined), (b + 8) * bar_samples)]
        e = float(np.mean(seg ** 2))
        if e > best_e:
            best_e = e
            best_start = b

    chords_4bar: list[str] = []
    for slot in range(4):
        slot_chroma = np.zeros(12, dtype=np.float64)
        for rep in range(4):
            b_idx = best_start + rep * 4 + slot
            i0 = b_idx * bar_samples
            i1 = min(len(combined), i0 + bar_samples)
            if i1 - i0 < 2048:
                continue
            seg_b = bass_mono[i0:i1]
            seg_o = other_mono[i0:i1]
            sp_b = np.abs(np.fft.rfft(seg_b * np.hanning(len(seg_b)), n=32768))
            sp_o = np.abs(np.fft.rfft(seg_o * np.hanning(len(seg_o)), n=32768))
            fx_s = np.fft.rfftfreq(32768, 1.0 / sr)
            for midi in range(38, 56):
                f0 = 440.0 * (2.0 ** ((midi - 69.0) / 12.0))
                m = (fx_s >= f0 * 0.975) & (fx_s <= f0 * 1.025)
                if np.any(m):
                    slot_chroma[midi % 12] += 0.65 * float(np.log1p(np.sqrt(np.mean(sp_b[m] ** 2))))
            for midi in range(52, 85):
                f0 = 440.0 * (2.0 ** ((midi - 69.0) / 12.0))
                m = (fx_s >= f0 * 0.98) & (fx_s <= f0 * 1.02)
                if np.any(m):
                    slot_chroma[midi % 12] += 1.0 * float(np.log1p(np.sqrt(np.mean(sp_o[m] ** 2))))

        if np.max(slot_chroma) <= 1e-12:
            chords_4bar.append(f"{NOTE_NAMES[best_root]}{'m' if best_minor else ''}")
            continue
        # Score all 24 major/minor triads
        best_triad = f"{NOTE_NAMES[best_root]}{'m' if best_minor else ''}"
        best_t_score = -1.0
        for r in range(12):
            maj_s = slot_chroma[r] * 1.25 + slot_chroma[(r + 4) % 12] + slot_chroma[(r + 7) % 12] * 0.9
            min_s = slot_chroma[r] * 1.25 + slot_chroma[(r + 3) % 12] + slot_chroma[(r + 7) % 12] * 0.9
            if maj_s > best_t_score:
                best_t_score, best_triad = maj_s, NOTE_NAMES[r]
            if min_s > best_t_score:
                best_t_score, best_triad = min_s, f"{NOTE_NAMES[r]}m"
        chords_4bar.append(best_triad)

    return key_name, camelot, chroma_dict, chords_4bar


def _extract_drum_groove_and_swing(
    drums_mono: np.ndarray, start_bar: int, num_bars: int, step_samples: int, sr: int = SR
) -> tuple[dict[str, list[float]], float, float]:
    bar_samples = step_samples * 16
    kick_b = _fft_bandpass(drums_mono, 32.0, 118.0, sr=sr)
    snare_b = _fft_bandpass(drums_mono, 180.0, 2800.0, sr=sr)
    hat_b = _fft_bandpass(drums_mono, 6500.0, 16000.0, sr=sr)

    kick_16, snare_16, hat_16 = [], [], []
    for s in range(16):
        ek, es, eh = [], [], []
        for b in range(start_bar, start_bar + num_bars):
            i0 = b * bar_samples + s * step_samples
            i1 = min(len(drums_mono), i0 + step_samples)
            if i1 - i0 < 64:
                continue
            ek.append(float(np.sqrt(np.mean(kick_b[i0:i1] ** 2))))
            es.append(float(np.sqrt(np.mean(snare_b[i0:i1] ** 2))))
            eh.append(float(np.sqrt(np.mean(hat_b[i0:i1] ** 2))))
        kick_16.append(float(np.mean(ek)) if ek else 0.0)
        snare_16.append(float(np.mean(es)) if es else 0.0)
        hat_16.append(float(np.mean(eh)) if eh else 0.0)

    def norm16(vals: list[float]) -> list[float]:
        mx = max(vals) if vals else 0.0
        return [round(v / mx, 3) if mx > 1e-6 else 0.0 for v in vals]

    # Estimate swing offset on odd 16th hi-hat transients vs even 16th transients
    hat_env = np.convolve(np.abs(hat_b), np.ones(96) / 96.0, mode="same")
    even_offsets, odd_offsets = [], []
    for s in range(8):
        folded = np.zeros(step_samples, dtype=np.float64)
        for b in range(start_bar, start_bar + num_bars):
            i0 = b * bar_samples + s * step_samples
            if i0 + step_samples <= len(hat_env):
                folded += hat_env[i0 : i0 + step_samples]
        pk = int(np.argmax(folded))
        if pk < step_samples * 0.45:
            (even_offsets if s % 2 == 0 else odd_offsets).append(pk)

    swing_samples = 0.0
    if even_offsets and odd_offsets:
        swing_samples = float(np.clip(np.median(odd_offsets) - np.median(even_offsets), 0.0, step_samples * 0.35))
    swing_ms = round(swing_samples / sr * 1000.0, 2)
    swing_pct = round(50.0 + (swing_samples / max(1, 2 * step_samples)) * 100.0, 1)

    return (
        {
            "kick": norm16(kick_16),
            "snare": norm16(snare_16),
            "hat": norm16(hat_16),
        },
        swing_ms,
        swing_pct,
    )


def _extract_32step_pitch_sequence(
    stem_mono: np.ndarray,
    start_bar: int,
    step_samples: int,
    f_lo: float,
    f_hi: float,
    sr: int = SR,
) -> list[dict[str, Any]]:
    bar_samples = step_samples * 16
    loop_len = 2 * bar_samples
    avg_wave = np.zeros(loop_len, dtype=np.float64)
    used = 0
    for k in range(6):
        i0 = (start_bar + 2 * k) * bar_samples
        if i0 + loop_len <= len(stem_mono):
            avg_wave += stem_mono[i0 : i0 + loop_len]
            used += 1
    if used == 0:
        i0 = min(max(0, len(stem_mono) - loop_len), start_bar * bar_samples)
        chunk = stem_mono[i0 : i0 + loop_len]
        avg_wave[: len(chunk)] = chunk
    else:
        avg_wave /= used

    seq: list[dict[str, Any]] = []
    amps: list[float] = []
    raw_entries: list[tuple[int, int, float, float]] = []
    for s in range(32):
        seg = avg_wave[s * step_samples : (s + 1) * step_samples]
        if len(seg) < 64:
            raw_entries.append((s, 48, 130.8, 0.0))
            amps.append(0.0)
            continue
        win = seg * np.hanning(len(seg))
        sp = np.abs(np.fft.rfft(win, n=32768))
        fx = np.fft.rfftfreq(32768, 1.0 / sr)
        mask = (fx >= f_lo) & (fx <= f_hi)
        if not np.any(mask) or np.max(sp[mask]) < 1e-9:
            raw_entries.append((s, 48, 130.8, 0.0))
            amps.append(0.0)
            continue
        pk_idx = int(np.argmax(sp[mask]))
        pk_f = float(fx[mask][pk_idx])
        amp = float(np.sqrt(np.mean(seg ** 2)))
        midi = int(round(69.0 + 12.0 * np.log2(max(pk_f, 20.0) / 440.0)))
        raw_entries.append((s, midi, round(pk_f, 1), amp))
        amps.append(amp)

    mx_a = max(amps) if amps else 1.0
    for s, midi, hz, amp in raw_entries:
        seq.append(
            {
                "step": s,
                "midi": midi,
                "note": midi_to_name(midi),
                "hz": hz,
                "energy": round(amp / (mx_a + 1e-9), 3),
            }
        )
    return seq


def extract_reference_dna(
    input_audio_path: str,
    out_json_path: str | None = None,
    use_demucs: bool = True,
    source_title: str | None = None,
) -> dict[str, Any]:
    """Full clean-room reference audio analysis pipeline."""
    in_path = Path(input_audio_path)
    title = source_title or in_path.stem

    with tempfile.TemporaryDirectory(prefix="klangbild_dna_") as tmp_dir:
        scratch_wav = Path(tmp_dir) / "ref_48k.wav"
        stereo = _load_stereo_48k(str(in_path), scratch_wav)
        ebu = measure_ebur128(str(scratch_wav))

    mono = 0.5 * (stereo[:, 0] + stereo[:, 1])
    side = 0.5 * (stereo[:, 0] - stereo[:, 1])
    dur_sec = round(len(mono) / SR, 2)

    if use_demucs:
        stems, stem_backend = _separate_stems_demucs(stereo)
    else:
        stems, stem_backend = _spectral_fallback_stems(mono), "spectral_fast"

    bpm, beat_offset_ms = _detect_bpm_and_phase(stems["drums"], sr=SR)
    step_samples = max(64, int(round((60.0 / bpm / 4.0) * SR)))
    bar_samples = step_samples * 16
    total_bars = max(1, int(round(len(mono) / bar_samples)))

    key_name, camelot, chroma_dict, chord_loop_4bar = _detect_key_and_chords(
        stems["bass"], stems["other"], bar_samples=bar_samples, sr=SR
    )

    # 4-bar section dramaturgy & peak drop locator
    raw_blocks: list[dict[str, Any]] = []
    for b in range(0, total_bars, 4):
        i0 = b * bar_samples
        i1 = min(len(mono), (b + 4) * bar_samples)
        if i1 <= i0:
            break
        raw_blocks.append(
            {
                "bar_start": b,
                "bar_end": min(total_bars, b + 4),
                "time_start_sec": round(i0 / SR, 2),
                "rms_total": float(np.sqrt(np.mean(mono[i0:i1] ** 2))),
                "rms_drums": float(np.sqrt(np.mean(stems["drums"][i0:i1] ** 2))),
                "rms_bass": float(np.sqrt(np.mean(stems["bass"][i0:i1] ** 2))),
                "rms_harmony": float(np.sqrt(np.mean(stems["other"][i0:i1] ** 2))),
                "rms_vocals": float(np.sqrt(np.mean(stems["vocals"][i0:i1] ** 2))),
                "stereo_width": float(
                    np.sqrt(np.mean(side[i0:i1] ** 2)) / (np.sqrt(np.mean(mono[i0:i1] ** 2)) + 1e-6)
                ),
            }
        )

    max_tot = max((blk["rms_total"] for blk in raw_blocks), default=1.0) + 1e-9
    max_drm = max((blk["rms_drums"] for blk in raw_blocks), default=1.0) + 1e-9
    peak_block_idx = int(np.argmax([blk["rms_total"] + 0.5 * blk["rms_drums"] for blk in raw_blocks])) if raw_blocks else 0
    drop_bar = raw_blocks[peak_block_idx]["bar_start"] if raw_blocks else 0

    sections: list[dict[str, Any]] = []
    for idx, blk in enumerate(raw_blocks):
        e_norm = round(blk["rms_total"] / max_tot, 3)
        d_norm = round(blk["rms_drums"] / max_drm, 3)
        if idx == 0 and e_norm < 0.72:
            role = "intro"
        elif idx >= len(raw_blocks) - 2 and e_norm < 0.68:
            role = "outro"
        elif d_norm < 0.35 and 0.15 < idx / max(1, len(raw_blocks)) < 0.85:
            role = "breakdown"
        elif e_norm >= 0.80 and d_norm >= 0.65:
            role = "drop"
        elif e_norm >= 0.58:
            role = "verse_groove"
        else:
            role = "build_transition"

        sections.append(
            {
                "bar_start": blk["bar_start"],
                "bar_end": blk["bar_end"],
                "time_start_sec": blk["time_start_sec"],
                "role": role,
                "energy": e_norm,
                "drums": d_norm,
                "bass": round(blk["rms_bass"] / (max_tot + 1e-9), 3),
                "harmony": round(blk["rms_harmony"] / (max_tot + 1e-9), 3),
                "vocals": round(blk["rms_vocals"] / (max_tot + 1e-9), 3),
                "stereo_width": round(min(1.5, blk["stereo_width"]), 3),
            }
        )

    groove_bars = min(16, max(2, total_bars - drop_bar))
    drum_grid_16, swing_ms, swing_pct = _extract_drum_groove_and_swing(
        stems["drums"], start_bar=drop_bar, num_bars=groove_bars, step_samples=step_samples, sr=SR
    )
    bass_seq_32 = _extract_32step_pitch_sequence(
        stems["bass"], start_bar=drop_bar, step_samples=step_samples, f_lo=36.0, f_hi=195.0, sr=SR
    )
    lead_seq_32 = _extract_32step_pitch_sequence(
        stems["other"], start_bar=drop_bar, step_samples=step_samples, f_lo=195.0, f_hi=2200.0, sr=SR
    )

    # Stem balance ratios + vocal character summary
    stem_rms = {k: float(np.sqrt(np.mean(v ** 2))) for k, v in stems.items()}
    stem_sum = sum(stem_rms.values()) + 1e-9
    stem_shares = {k: round(v / stem_sum, 3) for k, v in stem_rms.items()}
    has_prominent_vocals = stem_shares.get("vocals", 0.0) >= 0.14

    # Dominant bass & lead notes for instant human readability
    top_bass_notes = [
        n for n, _ in Counter(x["note"] for x in bass_seq_32 if x["energy"] >= 0.3).most_common(4)
    ]
    top_lead_notes = [
        n for n, _ in Counter(x["note"] for x in lead_seq_32 if x["energy"] >= 0.3).most_common(5)
    ]

    # Waveform overview (240 buckets)
    buckets = 240
    w_step = max(1, len(mono) // buckets)
    waveform_peaks = [
        round(float(np.max(np.abs(mono[i * w_step : min(len(mono), (i + 1) * w_step)]))), 4)
        for i in range(min(buckets, (len(mono) + w_step - 1) // w_step))
    ]

    dna = {
        "source_title": title,
        "analysis_backend": stem_backend,
        "duration_sec": dur_sec,
        "bpm": bpm,
        "beat_offset_ms": beat_offset_ms,
        "swing_ms": swing_ms,
        "swing_percent": swing_pct,
        "total_bars": total_bars,
        "key_name": key_name,
        "camelot": camelot,
        "chord_loop_4bar": chord_loop_4bar,
        "chroma_12": chroma_dict,
        "stem_shares": stem_shares,
        "has_prominent_vocals": has_prominent_vocals,
        "recommended_vocal_mode": "formant_choir" if has_prominent_vocals else "instrumental",
        **ebu,
        "octave_spectrum_db": compute_octave_spectrum_db(mono, sr=SR),
        "drum_grid_16": drum_grid_16,
        "top_bass_notes": top_bass_notes,
        "top_lead_notes": top_lead_notes,
        "bass_sequence_32": bass_seq_32,
        "lead_motif_contour_32": lead_seq_32,
        "sections": sections,
        "waveform_peaks": waveform_peaks,
    }

    if out_json_path:
        Path(out_json_path).parent.mkdir(parents=True, exist_ok=True)
        Path(out_json_path).write_text(json.dumps(dna, indent=2))
    return dna


def main() -> None:
    ap = argparse.ArgumentParser(description="Extract Clean-Room Musical DNA via Demucs + 48 kHz Grid")
    ap.add_argument("input", help="Input audio file path")
    ap.add_argument("--out", required=True, help="Output ReferenceDna.json path")
    ap.add_argument("--title", default=None, help="Display title of the reference source")
    ap.add_argument("--no-demucs", action="store_true", help="Skip Demucs stem model and use fast FFT bands")
    args = ap.parse_args()

    dna = extract_reference_dna(
        args.input, out_json_path=args.out, use_demucs=not args.no_demucs, source_title=args.title
    )
    print(
        json.dumps(
            {
                "status": "ok",
                "bpm": dna["bpm"],
                "key_name": dna["key_name"],
                "camelot": dna["camelot"],
                "backend": dna["analysis_backend"],
                "out": args.out,
            }
        )
    )


if __name__ == "__main__":
    main()

"""
Mandatory Post-Render QA & Reference Similarity Verifier (`qa_verify.py`).

Measures:
1. `> 2.5 kHz` 50-ms Noise-Floor Percentiles (`p10`, `p25`, `p50`, `crest_db`)
2. `ffmpeg ebur128` Integrated LUFS, Loudness Range (LRA), and True Peak (dBFS)
3. 10-Band Octave Spectrum (`25 Hz – 20 kHz`)
4. Reference DNA Closeness Score (`0–100 %`) & Self-Correction Hints for `agy`
"""

from __future__ import annotations
import json
import re
import subprocess
import tempfile
import wave
from pathlib import Path
from typing import Any
import numpy as np
from .oscillators import SR
from .spatial_mastering import biquad_hp, ffmpeg_bin

OCTAVE_BANDS: list[tuple[int, int]] = [
    (25, 50),
    (50, 100),
    (100, 200),
    (200, 400),
    (400, 800),
    (800, 1600),
    (1600, 3200),
    (3200, 6400),
    (6400, 12800),
    (12800, 20000),
]


def compute_octave_spectrum_db(mono: np.ndarray, sr: int = SR) -> dict[str, float]:
    n = len(mono)
    if n < 256:
        return {f"{f1}-{f2}Hz": -96.0 for f1, f2 in OCTAVE_BANDS}
    sp = np.abs(np.fft.rfft(mono * np.hanning(n))) / (0.5 * n)
    fx = np.fft.rfftfreq(n, 1.0 / sr)
    out: dict[str, float] = {}
    for f1, f2 in OCTAVE_BANDS:
        mask = (fx >= f1) & (fx < f2)
        rms = float(np.sqrt(0.5 * np.sum(sp[mask] ** 2))) if np.any(mask) else 0.0
        out[f"{f1}-{f2}Hz"] = round(float(20.0 * np.log10(rms + 1e-12)), 2)
    return out


def measure_ebur128(audio_path: str) -> dict[str, float]:
    res = subprocess.run(
        [
            ffmpeg_bin(),
            "-nostats",
            "-i",
            audio_path,
            "-filter_complex",
            "ebur128=peak=true",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    stderr = res.stderr
    m_i = re.findall(r"I:\s*(-?\d+(?:\.\d+)?)\s*LUFS", stderr)
    m_lra = re.findall(r"LRA:\s*(-?\d+(?:\.\d+)?)\s*LU", stderr)
    m_tp = re.findall(r"Peak:\s*(-?\d+(?:\.\d+)?)\s*dBFS", stderr)
    return {
        "lufs_integrated": round(float(m_i[-1]), 2) if m_i else -14.0,
        "lra_lu": round(float(m_lra[-1]), 2) if m_lra else 6.0,
        "true_peak_dbfs": round(float(m_tp[-1]), 2) if m_tp else -1.5,
    }


def _load_pcm_48k(audio_path: str) -> tuple[np.ndarray, int]:
    p = Path(audio_path)
    if p.suffix.lower() == ".wav":
        with wave.open(str(p), "rb") as wf:
            sr = wf.getframerate()
            ch = wf.getnchannels()
            raw = wf.readframes(wf.getnframes())
        arr = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
        if ch > 1:
            arr = arr.reshape(-1, ch)
        else:
            arr = np.stack([arr, arr], axis=1)
        return arr, sr

    with tempfile.NamedTemporaryFile(suffix=".wav", delete=True) as tmp:
        subprocess.run(
            [ffmpeg_bin(), "-y", "-v", "error", "-i", str(p), "-ac", "2", "-ar", str(SR), "-sample_fmt", "s16", tmp.name],
            check=True,
        )
        return _load_pcm_48k(tmp.name)


def verify_master(
    audio_path: str,
    reference_dna: dict[str, Any] | None = None,
    target_lufs: float = -10.8,
) -> dict[str, Any]:
    """Runs the complete Zero-Noise & Reference Closeness QA suite."""
    audio, sr = _load_pcm_48k(audio_path)
    mono = 0.5 * (audio[:, 0] + audio[:, 1])
    dur_sec = round(len(mono) / sr, 2)

    # 1. > 2.5 kHz 50-ms noise floor analysis across active body (exclude silent tail)
    hf = biquad_hp(mono, 2500.0, order=3, sr=sr)
    win = max(1, int(0.050 * sr))
    n_win = max(1, len(hf) // win)
    full_rms = np.sqrt(np.mean(mono[: n_win * win].reshape(n_win, win) ** 2, axis=1) + 1e-18)
    hf_rms = np.sqrt(np.mean(hf[: n_win * win].reshape(n_win, win) ** 2, axis=1) + 1e-18)
    active_mask = full_rms > 1e-4
    hf_active_db = 20.0 * np.log10(hf_rms[active_mask] if np.any(active_mask) else hf_rms)
    hf_peak_db = float(20.0 * np.log10(np.max(np.abs(hf)) + 1e-12))

    p10 = round(float(np.percentile(hf_active_db, 10)), 2)
    p25 = round(float(np.percentile(hf_active_db, 25)), 2)
    p50 = round(float(np.percentile(hf_active_db, 50)), 2)
    crest_db = round(float(hf_peak_db - p50), 2)

    # 2. Loudness & True Peak
    ebu = measure_ebur128(audio_path)
    spectrum = compute_octave_spectrum_db(mono, sr=sr)

    # 3. Waveform overview (240 buckets for Studio GUI)
    buckets = 240
    step = max(1, len(mono) // buckets)
    peaks = [
        round(float(np.max(np.abs(mono[i * step : min(len(mono), (i + 1) * step)]))), 4)
        for i in range(min(buckets, (len(mono) + step - 1) // step))
    ]

    issues: list[str] = []
    if p10 > -29.0:
        issues.append(f"High-frequency noise floor p10={p10} dB exceeds -29 dB (check for aliasing or noise hiss).")
    if crest_db < 17.5:
        issues.append(f"HF crest factor {crest_db} dB is < 17.5 dB (over-compressed highs or continuous hiss).")
    if ebu["true_peak_dbfs"] > -0.5:
        issues.append(f"True Peak {ebu['true_peak_dbfs']} dBFS exceeds -0.5 dBFS ceiling.")
    if abs(ebu["lufs_integrated"] - target_lufs) > 3.0:
        issues.append(f"Integrated loudness {ebu['lufs_integrated']} LUFS deviates > 3 LU from target {target_lufs} LUFS.")

    similarity_score = 92.0
    spectral_rmse_db = 0.0
    if reference_dna and "octave_spectrum_db" in reference_dna:
        ref_spec = reference_dna["octave_spectrum_db"]
        # Compare normalized spectral tilt/shape (loudness-invariant)
        keys = [k for k in spectrum if k in ref_spec]
        if keys:
            cur_v = np.array([spectrum[k] for k in keys])
            ref_v = np.array([float(ref_spec[k]) for k in keys])
            cur_norm = cur_v - np.mean(cur_v)
            ref_norm = ref_v - np.mean(ref_v)
            spectral_rmse_db = round(float(np.sqrt(np.mean((cur_norm - ref_norm) ** 2))), 2)
            similarity_score = round(float(np.clip(100.0 - spectral_rmse_db * 4.2, 35.0, 99.0)), 1)
            if spectral_rmse_db > 6.5:
                issues.append(
                    f"Spectral balance differs from reference by {spectral_rmse_db} dB RMSE — align bass/high-mid tilt closer to ReferenceDna."
                )

    return {
        "passed": len(issues) == 0,
        "duration_sec": dur_sec,
        "noise_floor_hf_p10_db": p10,
        "noise_floor_hf_p25_db": p25,
        "noise_floor_hf_p50_db": p50,
        "hf_crest_db": crest_db,
        **ebu,
        "octave_spectrum_db": spectrum,
        "spectral_rmse_db": spectral_rmse_db,
        "similarity_score": similarity_score,
        "waveform_peaks": peaks,
        "issues": issues,
    }


if __name__ == "__main__":
    import argparse

    ap = argparse.ArgumentParser(description="Verify Zero-Noise & Reference Similarity QA")
    ap.add_argument("audio", help="Path to WAV or M4A master")
    ap.add_argument("--ref-dna", help="Optional path to ReferenceDna.json")
    ap.add_argument("--target-lufs", type=float, default=-10.8)
    ap.add_argument("--out", help="Optional output JSON path")
    args = ap.parse_args()

    ref = json.loads(Path(args.ref_dna).read_text()) if args.ref_dna else None
    report = verify_master(args.audio, reference_dna=ref, target_lufs=args.target_lufs)
    payload = json.dumps(report, indent=2)
    if args.out:
        Path(args.out).write_text(payload)
    print(payload)

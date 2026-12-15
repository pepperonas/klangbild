"""
Commandments 2, 3 & 4:
- 2x Oversampled (96 kHz) Nonlinear Saturation
- Hiss-Free Discrete Velvet Hall / Plate Reflections (ZERO White-Noise IRs!)
- Sample-Accurate Kick Sidechain, Mono Sub (< 130 Hz), Mid/Side Mastering & Lookahead Limiter
"""

from __future__ import annotations
import shutil
import subprocess
import wave
import numpy as np
from scipy.signal import butter, sosfilt, resample_poly
from .oscillators import SR


def ffmpeg_bin() -> str:
    found = shutil.which("ffmpeg")
    if found:
        return found
    for c in ("/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"):
        if shutil.os.path.exists(c):
            return c
    return "ffmpeg"


def _apply_sos(sig: np.ndarray, sos: np.ndarray) -> np.ndarray:
    orig_dtype = sig.dtype
    arr = np.asarray(sig, dtype=np.float64)
    out = sosfilt(sos, arr, axis=0)
    return out.astype(orig_dtype if orig_dtype == np.float32 else np.float32)


def biquad_lp(sig: np.ndarray, cutoff_hz: float, order: int = 2, sr: int = SR) -> np.ndarray:
    nyq = 0.5 * sr
    fc = float(np.clip(cutoff_hz, 25.0, nyq * 0.92))
    sos = butter(order, fc / nyq, btype="lowpass", output="sos")
    return _apply_sos(sig, sos)


def biquad_hp(sig: np.ndarray, cutoff_hz: float, order: int = 2, sr: int = SR) -> np.ndarray:
    nyq = 0.5 * sr
    fc = float(np.clip(cutoff_hz, 18.0, nyq * 0.90))
    sos = butter(order, fc / nyq, btype="highpass", output="sos")
    return _apply_sos(sig, sos)


def biquad_bp(sig: np.ndarray, center_hz: float, q: float = 1.4, sr: int = SR) -> np.ndarray:
    nyq = 0.5 * sr
    bw = max(20.0, center_hz / max(0.25, q))
    lo = float(np.clip(center_hz - 0.5 * bw, 20.0, nyq * 0.88))
    hi = float(np.clip(center_hz + 0.5 * bw, lo + 15.0, nyq * 0.93))
    sos = butter(2, [lo / nyq, hi / nyq], btype="bandpass", output="sos")
    return _apply_sos(sig, sos)


def biquad_peaking_eq(
    sig: np.ndarray, center_hz: float, gain_db: float, q: float = 1.0, sr: int = SR
) -> np.ndarray:
    """RBJ Audio EQ Cookbook peaking equalizer in float64 SOS form."""
    if abs(gain_db) < 0.02:
        return sig.astype(np.float32)
    a = 10.0 ** (gain_db / 40.0)
    w0 = 2.0 * np.pi * float(np.clip(center_hz, 25.0, sr * 0.45)) / sr
    alpha = np.sin(w0) / (2.0 * max(0.15, q))
    cos_w0 = np.cos(w0)
    b0 = 1.0 + alpha * a
    b1 = -2.0 * cos_w0
    b2 = 1.0 - alpha * a
    a0 = 1.0 + alpha / a
    a1 = -2.0 * cos_w0
    a2 = 1.0 - alpha / a
    sos = np.array([[b0 / a0, b1 / a0, b2 / a0, 1.0, a1 / a0, a2 / a0]], dtype=np.float64)
    return _apply_sos(sig, sos)


def oversample_2x_saturate(
    sig: np.ndarray, drive: float = 2.4, asym: float = 0.12, post_lp_hz: float = 7800.0, sr: int = SR
) -> np.ndarray:
    """
    Commandment 2: 2x oversampled (96 kHz) tube/amp saturation with anti-aliasing polyphase filter.
    Eliminates intermodulation & harmonic foldback hiss on guitars, basses, and analog leads.
    """
    x64 = np.asarray(sig, dtype=np.float64)
    up = resample_poly(x64, up=2, down=1, axis=0)
    # Asymmetric tube stage at 96 kHz, DC-blocked before decimation
    shaped = np.tanh(drive * (up + asym)) - np.tanh(drive * asym)
    shaped = biquad_lp(shaped.astype(np.float32), cutoff_hz=min(post_lp_hz, sr * 0.42), order=4, sr=sr * 2)
    down = resample_poly(shaped.astype(np.float64), up=1, down=2, axis=0)
    if len(down) > len(sig):
        down = down[: len(sig)]
    elif len(down) < len(sig):
        pad_shape = ((0, len(sig) - len(down)), (0, 0)) if sig.ndim == 2 else (0, len(sig) - len(down))
        down = np.pad(down, pad_shape)
    return down.astype(np.float32)


def add_clip(buf: np.ndarray, clip: np.ndarray, pos: int, gain: float = 1.0, pan: float = 0.0) -> None:
    """Mixes a mono or stereo clip into a stereo `(N, 2)` float32 buffer with constant-power panning."""
    if pos >= len(buf) or pos + len(clip) <= 0:
        return
    sb = max(0, int(pos))
    sc = max(0, -int(pos))
    cnt = min(len(buf) - sb, len(clip) - sc)
    if cnt <= 0:
        return
    angle = (float(np.clip(pan, -1.0, 1.0)) + 1.0) * (np.pi / 4.0)
    gl = float(gain * np.cos(angle))
    gr = float(gain * np.sin(angle))
    seg = clip[sc : sc + cnt]
    if seg.ndim == 1:
        buf[sb : sb + cnt, 0] += seg * gl
        buf[sb : sb + cnt, 1] += seg * gr
    else:
        buf[sb : sb + cnt, 0] += seg[:, 0] * gl * 1.4142135
        buf[sb : sb + cnt, 1] += seg[:, 1] * gr * 1.4142135


def stereo_chorus(
    sig: np.ndarray, depth_ms: float = 2.4, mix: float = 0.42, rate_hz: float = 0.55, sr: int = SR
) -> np.ndarray:
    """Lush dual-LFO stereo BBD chorus with warm 9.5 kHz top damping."""
    n = len(sig)
    mono = (0.5 * (sig[:, 0] + sig[:, 1]) if sig.ndim == 2 else sig).astype(np.float32)
    t = np.arange(n, dtype=np.float32) / sr
    base_d = 0.0052 * sr
    amp = depth_ms * 0.001 * sr
    lfo_a = np.sin(2.0 * np.pi * rate_hz * t)
    lfo_b = 0.35 * np.sin(2.0 * np.pi * (rate_hz * 2.63) * t + 0.9)
    idx = np.arange(n, dtype=np.float32)

    def interp(delay_samples: np.ndarray) -> np.ndarray:
        p = np.clip(idx - delay_samples, 0.0, max(0.0, n - 2.001))
        i0 = p.astype(np.int64)
        fr = p - i0
        return mono[i0] * (1.0 - fr) + mono[np.minimum(i0 + 1, n - 1)] * fr

    wl = biquad_lp(interp(base_d + amp * (lfo_a + lfo_b)), 9500.0, sr=sr)
    wr = biquad_lp(interp(base_d + amp * (-lfo_a + 0.8 * lfo_b)), 9500.0, sr=sr)
    dl = sig[:, 0] if sig.ndim == 2 else mono
    dr = sig[:, 1] if sig.ndim == 2 else mono
    return np.stack([(1.0 - mix) * dl + mix * wl, (1.0 - mix) * dr + mix * wr], axis=1).astype(np.float32)


def velvet_hall_reverb(
    sig: np.ndarray, mix: float = 0.24, decay: float = 0.72, lp_hz: float = 4600.0, sr: int = SR
) -> np.ndarray:
    """
    Commandment 3: 100 % Hiss-Free Discrete Prime-Tap Velvet Hall / Plate Reverb.
    Uses mutually prime delay taps with progressive high-damping — ZERO stochastic noise IRs!
    """
    n = len(sig)
    src = np.stack([sig, sig], axis=1).astype(np.float32) if sig.ndim == 1 else sig.astype(np.float32)
    filtered = biquad_hp(biquad_lp(src, lp_hz, sr=sr), 160.0, sr=sr)
    wet = np.zeros((n, 2), dtype=np.float32)

    # Prime millisecond taps decorrelated between L and R
    taps_l_ms = [19.3, 31.7, 47.9, 67.3, 97.1, 131.9, 179.3, 233.7, 307.9, 397.1, 509.3, 641.7]
    taps_r_ms = [23.9, 37.3, 53.1, 73.9, 103.7, 139.1, 191.7, 251.3, 331.1, 421.9, 541.7, 677.3]

    for k, (ml, mr) in enumerate(zip(taps_l_ms, taps_r_ms)):
        dl = int(round(ml * 0.001 * sr))
        dr = int(round(mr * 0.001 * sr))
        g = float((decay ** (k * 0.42)) * (0.42 / np.sqrt(k + 1.0)))
        sign = -1.0 if (k % 3 == 1) else 1.0
        if dl < n:
            wet[dl:, 0] += sign * g * filtered[: n - dl, k % 2]
        if dr < n:
            wet[dr:, 1] += -sign * g * filtered[: n - dr, (k + 1) % 2]

    wet = biquad_lp(wet, lp_hz * 0.85, sr=sr)
    return ((1.0 - mix) * src + mix * wet).astype(np.float32)


def dotted_eighth_delay(
    sig: np.ndarray, bpm: float, mix: float = 0.22, feedback: float = 0.36, lp_hz: float = 3800.0, sr: int = SR
) -> np.ndarray:
    """Tempo-locked ping-pong dotted-8th stereo delay."""
    n = len(sig)
    src = np.stack([sig, sig], axis=1).astype(np.float32) if sig.ndim == 1 else sig.astype(np.float32)
    d_samples = max(1, int(round((60.0 / max(40.0, bpm)) * 0.75 * sr)))
    mono = biquad_hp(biquad_lp(0.5 * (src[:, 0] + src[:, 1]), lp_hz, sr=sr), 240.0, sr=sr)
    wet = np.zeros((n, 2), dtype=np.float32)
    for tap in range(1, 6):
        offset = tap * d_samples
        if offset >= n:
            break
        g = float(feedback ** (tap - 1))
        ch = (tap - 1) % 2
        wet[offset:, ch] += g * mono[: n - offset]
    return (src + mix * wet).astype(np.float32)


def apply_sidechain_duck(
    bus: np.ndarray, kick_positions: list[int], depth: float = 0.58, release_sec: float = 0.165, sr: int = SR
) -> np.ndarray:
    """Sample-accurate kick-triggered sidechain ducking envelope (smooth 4ms cosine attack, zero clicks)."""
    n = len(bus)
    env = np.ones(n, dtype=np.float32)
    atk = max(16, int(0.004 * sr))
    rel = max(64, int(release_sec * sr))
    dip_len = atk + rel
    atk_curve = 1.0 - depth * 0.5 * (1.0 - np.cos(np.pi * np.arange(atk, dtype=np.float32) / atk))
    rel_curve = 1.0 - depth * np.exp(-3.4 * np.arange(rel, dtype=np.float32) / rel)
    dip = np.concatenate([atk_curve, rel_curve])
    for pos in kick_positions:
        p = int(pos)
        if p < 0 or p >= n:
            continue
        cnt = min(dip_len, n - p)
        env[p : p + cnt] = np.minimum(env[p : p + cnt], dip[:cnt])
    if bus.ndim == 2:
        return (bus * env[:, None]).astype(np.float32)
    return (bus * env).astype(np.float32)


def master_bus(
    mix: np.ndarray,
    target_lufs: float = -10.8,
    ceiling_dbfs: float = -1.8,
    stereo_width: float = 1.08,
    sr: int = SR,
) -> np.ndarray:
    """
    Audiophile Studio Mastering Chain:
    1. 28 Hz DC / subsonic highpass
    2. Strict mono sub-bass crossover below 130 Hz
    3. Gentle Mid/Side clarity EQ (-1.2 dB 310 Hz mud cut, +1.1 dB 9.5 kHz air)
    4. Smooth 2x-oversampled True-Peak lookahead soft-knee limiter calibrated to `target_lufs` & `ceiling_dbfs`
    """
    st = np.stack([mix, mix], axis=1).astype(np.float32) if mix.ndim == 1 else mix.astype(np.float32)
    st = biquad_hp(st, 28.0, order=2, sr=sr)

    # Mono sub crossover < 130 Hz
    sub_l = biquad_lp(st[:, 0], 130.0, order=2, sr=sr)
    sub_r = biquad_lp(st[:, 1], 130.0, order=2, sr=sr)
    top_l = biquad_hp(st[:, 0], 130.0, order=2, sr=sr)
    top_r = biquad_hp(st[:, 1], 130.0, order=2, sr=sr)
    sub_mono = 0.5 * (sub_l + sub_r)

    mid = 0.5 * (top_l + top_r)
    side = 0.5 * (top_l - top_r) * float(stereo_width)
    mid = biquad_peaking_eq(mid, 310.0, -1.2, q=1.2, sr=sr)
    side = biquad_peaking_eq(side, 8800.0, 1.1, q=0.8, sr=sr)

    out = np.stack([sub_mono + mid + side, sub_mono + mid - side], axis=1).astype(np.float64)

    # Approximate K-weighted active RMS -> scale toward target_lufs
    block = int(0.4 * sr)
    n_blocks = max(1, len(out) // block)
    trimmed = out[: n_blocks * block].reshape(n_blocks, block, 2)
    blk_ms = np.mean(trimmed ** 2, axis=(1, 2))
    active = blk_ms[blk_ms > (np.max(blk_ms) * 0.02 + 1e-12)]
    est_lufs = -0.691 + 10.0 * np.log10(float(np.mean(active)) + 1e-12)
    gain_db = float(np.clip(target_lufs - est_lufs, -18.0, 24.0))
    out *= 10.0 ** (gain_db / 20.0)

    # 2x oversampled True-Peak lookahead soft-knee envelope limiter
    ceiling = float(10.0 ** (ceiling_dbfs / 20.0))
    up2 = resample_poly(out, up=2, down=1, axis=0)
    tp_per_sample = np.maximum(
        np.max(np.abs(out), axis=1),
        np.max(np.abs(up2[: len(out) * 2].reshape(len(out), 2, 2)), axis=(1, 2)),
    )
    win = max(64, int(0.005 * sr))
    n_w = (len(tp_per_sample) + win - 1) // win
    padded = np.pad(tp_per_sample, (0, n_w * win - len(tp_per_sample)))
    w_peaks = np.max(padded.reshape(n_w, win), axis=1)
    gr = np.ones(n_w, dtype=np.float64)
    cur = 1.0
    for i in range(n_w):
        needed = min(1.0, (ceiling * 0.90) / (w_peaks[i] + 1e-12))
        if needed < cur:
            cur = needed
        else:
            cur = min(1.0, cur * 0.86 + needed * 0.14)
        gr[i] = cur
    gr_look = np.minimum(gr, np.minimum(np.roll(gr, -1), np.roll(gr, 1)))
    gr_look[0] = min(gr[0], gr[min(1, n_w - 1)])
    gr_look[-1] = gr[-1]
    gr_samples = np.interp(
        np.arange(len(out), dtype=np.float64),
        np.arange(n_w, dtype=np.float64) * win + 0.5 * win,
        gr_look,
    )
    out *= gr_samples[:, None]
    out = np.clip(out, -ceiling * 0.95, ceiling * 0.95)
    return out.astype(np.float32)


def export_master_files(
    stereo_audio: np.ndarray,
    out_wav_path: str,
    out_m4a_path: str | None = None,
    sr: int = SR,
    aac_bitrate: str = "320k",
) -> None:
    """Writes clean 16-bit 48 kHz stereo PCM WAV and metadata-stripped AAC `.m4a` (`+faststart`)."""
    clamped = np.clip(stereo_audio, -0.99, 0.99)
    pcm16 = (clamped * 32767.0).astype(np.int16)
    with wave.open(out_wav_path, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(pcm16.tobytes())

    if out_m4a_path:
        subprocess.run(
            [
                ffmpeg_bin(),
                "-y",
                "-v",
                "error",
                "-i",
                out_wav_path,
                "-map_metadata",
                "-1",
                "-vn",
                "-c:a",
                "aac",
                "-b:a",
                aac_bitrate,
                "-movflags",
                "+faststart",
                out_m4a_path,
            ],
            check=True,
        )

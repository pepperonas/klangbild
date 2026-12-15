"""
Commandment 1: 100 % Band-Limited Harmonic & FM Oscillators (Zero Nyquist Aliasing).

Never use modulo sawtooth `((f * t) % 1.0)`, `np.sign(np.sin(...))`, or hard phase resets.
Every periodic waveform is strictly band-limited to harmonics below `MAX_HARM_HZ` (12.8 kHz).
"""

from __future__ import annotations
import numpy as np

SR: int = 48000
MAX_HARM_HZ: float = 12800.0

NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
FLAT_MAP = {
    "DB": "C#",
    "EB": "D#",
    "GB": "F#",
    "AB": "G#",
    "BB": "A#",
}


def midi_to_hz(midi_note: float) -> float:
    return float(440.0 * (2.0 ** ((float(midi_note) - 69.0) / 12.0)))


def midi_to_name(midi_note: int) -> str:
    m = int(round(midi_note))
    return f"{NOTE_NAMES[m % 12]}{m // 12 - 1}"


def note_to_midi(name: str) -> int:
    s = name.strip().upper()
    if len(s) >= 2 and s[1] in ("#", "B"):
        pitch, oct_str = s[:2], s[2:]
        pitch = FLAT_MAP.get(pitch, pitch)
    else:
        pitch, oct_str = s[:1], s[1:]
    octave = int(oct_str) if oct_str else 4
    idx = NOTE_NAMES.index(pitch)
    return (octave + 1) * 12 + idx


def _max_harmonics(freq_hz: float, max_cap: int = 64) -> int:
    if freq_hz <= 1e-3:
        return 1
    return max(1, min(max_cap, int(MAX_HARM_HZ // freq_hz)))


def bandlimited_saw(
    freq_hz: float,
    dur_sec: float,
    brightness: float = 0.85,
    phase_offset: float = 0.0,
    sr: int = SR,
) -> np.ndarray:
    """Pure additive band-limited sawtooth wave (`f0 * h < 12.8 kHz`)."""
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    ph = 2.0 * np.pi * freq_hz * t + phase_offset
    max_h = _max_harmonics(freq_hz)
    roll = np.clip(1.65 - 0.72 * brightness, 0.88, 1.85)
    sig = np.zeros(n, dtype=np.float64)
    for h in range(1, max_h + 1):
        # Lanczos-style gentle top rolloff near MAX_HARM_HZ prevents Gibbs ringing
        gibbs = np.cos(0.5 * np.pi * (h - 1) / max(max_h, 2)) ** 0.35
        amp = ((-1.0) ** (h + 1)) * gibbs / (h ** roll)
        sig += amp * np.sin(h * ph)
    peak = np.max(np.abs(sig)) + 1e-9
    return (sig / peak).astype(np.float32)


def bandlimited_square(
    freq_hz: float,
    dur_sec: float,
    brightness: float = 0.85,
    pulse_width: float = 0.5,
    phase_offset: float = 0.0,
    sr: int = SR,
) -> np.ndarray:
    """Band-limited variable-width pulse / square wave via difference of two shifted band-limited saws."""
    pw = float(np.clip(pulse_width, 0.08, 0.92))
    s1 = bandlimited_saw(freq_hz, dur_sec, brightness=brightness, phase_offset=phase_offset, sr=sr)
    s2 = bandlimited_saw(
        freq_hz,
        dur_sec,
        brightness=brightness,
        phase_offset=phase_offset + 2.0 * np.pi * pw,
        sr=sr,
    )
    sig = s1 - s2
    sig -= np.mean(sig)
    peak = float(np.max(np.abs(sig))) + 1e-9
    return (sig / peak).astype(np.float32)


def bandlimited_supersaw(
    freq_hz: float,
    dur_sec: float,
    voices: int = 5,
    detune_cents: float = 14.0,
    brightness: float = 0.82,
    stereo_spread: float = 0.72,
    seed: int = 1984,
    sr: int = SR,
) -> np.ndarray:
    """Lush stereo unison supersaw — 100 % alias-free across all octaves."""
    n = max(1, int(round(dur_sec * sr)))
    out = np.zeros((n, 2), dtype=np.float32)
    rng = np.random.default_rng(seed)
    v = max(1, int(voices))
    offsets = np.linspace(-1.0, 1.0, v) if v > 1 else np.array([0.0])
    for idx, pos in enumerate(offsets):
        cents = pos * detune_cents
        f_v = freq_hz * (2.0 ** (cents / 1200.0))
        ph = float(rng.uniform(0.0, 2.0 * np.pi))
        wave = bandlimited_saw(f_v, dur_sec, brightness=brightness, phase_offset=ph, sr=sr)
        weight = 1.0 if abs(pos) < 0.05 else 0.68
        pan = float(pos * stereo_spread)
        angle = (pan + 1.0) * (np.pi / 4.0)
        out[:, 0] += wave * weight * float(np.cos(angle))
        out[:, 1] += wave * weight * float(np.sin(angle))
    peak = float(np.max(np.abs(out))) + 1e-9
    return (out / peak).astype(np.float32)


def analytical_sync_lead(
    freq_hz: float,
    dur_sec: float,
    sync_ratio_start: float = 3.2,
    sync_ratio_end: float = 1.35,
    sweep_decay: float = 0.075,
    vibrato_hz: float = 5.4,
    vibrato_cents: float = 9.0,
    sr: int = SR,
) -> np.ndarray:
    """
    Tearing classic analog hard-sync lead WITHOUT phase-reset Nyquist aliasing:
    sweeps an analytical Gaussian harmonic formant bell over strictly band-limited partials.
    """
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    vib = (2.0 ** ((vibrato_cents * np.sin(2.0 * np.pi * vibrato_hz * t) * np.clip(t / 0.18, 0.0, 1.0)) / 1200.0))
    ph = 2.0 * np.pi * np.cumsum(freq_hz * vib) / sr
    ratio_t = sync_ratio_end + (sync_ratio_start - sync_ratio_end) * np.exp(-t / max(0.008, sweep_decay))
    max_h = _max_harmonics(freq_hz, max_cap=48)
    sig = np.zeros(n, dtype=np.float64)
    for h in range(1, max_h + 1):
        sync_env = 0.26 + 1.48 * np.exp(-0.5 * (((h - ratio_t) / 1.15) ** 2))
        sig += (1.0 / (h ** 0.74)) * sync_env * np.sin(h * ph)
    peak = float(np.max(np.abs(sig))) + 1e-9
    return (sig / peak).astype(np.float32)


def fm_operator_pair(
    freq_hz: float,
    dur_sec: float,
    mod_ratio: float = 2.0,
    mod_index_start: float = 3.0,
    mod_decay: float = 0.085,
    amp_attack: float = 0.0025,
    amp_decay: float = 0.35,
    sustain_level: float = 0.18,
    sr: int = SR,
) -> np.ndarray:
    """
    Band-guarded 2-operator FM synthesizer (TX81Z bass, DX7 electric piano/bell, tonal pick chirps).
    Automatically clamps modulation index at high carrier pitches so Bessel sidebands never fold over Nyquist.
    """
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    mod_freq = freq_hz * mod_ratio
    # Guard Bessel sideband bandwidth: f_c + (beta + 2) * f_m <= MAX_HARM_HZ
    max_beta = max(0.0, (MAX_HARM_HZ - freq_hz) / max(mod_freq, 1.0) - 1.5)
    beta_start = min(float(mod_index_start), max_beta)
    beta_env = beta_start * np.exp(-t / max(0.003, mod_decay))
    mod_sig = beta_env * np.sin(2.0 * np.pi * mod_freq * t)
    carrier = np.sin(2.0 * np.pi * freq_hz * t + mod_sig)

    atk = np.clip(t / max(0.0008, amp_attack), 0.0, 1.0)
    dec = sustain_level + (1.0 - sustain_level) * np.exp(-t / max(0.008, amp_decay))
    rel_len = min(int(0.015 * sr), max(1, n // 4))
    env = atk * dec
    env[-rel_len:] *= np.linspace(1.0, 0.0, rel_len)
    sig = carrier * env
    peak = float(np.max(np.abs(sig))) + 1e-9
    return (sig / peak).astype(np.float32)

"""
Studio Instrument Patches built strictly on the 5 Zero-Noise Commandments.
"""

from __future__ import annotations
import numpy as np
from .oscillators import (
    SR,
    midi_to_hz,
    bandlimited_saw,
    bandlimited_square,
    bandlimited_supersaw,
    analytical_sync_lead,
    fm_operator_pair,
)
from .spatial_mastering import (
    biquad_lp,
    biquad_hp,
    biquad_bp,
    oversample_2x_saturate,
    stereo_chorus,
)


def synth_kick(
    style: str = "punch_909", dur_sec: float = 0.28, tune_hz: float = 49.0, sr: int = SR
) -> np.ndarray:
    """Punchy, phase-locked studio kick drum with tonal FM beater click (zero white noise)."""
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    if style == "tight_metal":
        f_env = tune_hz + 155.0 * np.exp(-t / 0.011)
        amp = np.exp(-t / 0.105)
        click = 0.26 * np.sin(2.0 * np.pi * 2400.0 * t) * np.exp(-t / 0.0028)
    elif style == "warm_disco":
        f_env = tune_hz + 95.0 * np.exp(-t / 0.022)
        amp = np.exp(-t / 0.165)
        click = 0.14 * np.sin(2.0 * np.pi * 1150.0 * t) * np.exp(-t / 0.004)
    else:  # punch_909
        f_env = tune_hz + 128.0 * np.exp(-t / 0.016)
        amp = np.exp(-t / 0.145)
        click = 0.19 * np.sin(2.0 * np.pi * 1650.0 * t) * np.exp(-t / 0.0035)

    ph = 2.0 * np.pi * np.cumsum(f_env) / sr
    body = (np.sin(ph) + 0.18 * np.sin(2.0 * ph) * np.exp(-t / 0.035)) * amp
    fade = min(int(0.012 * sr), max(1, n // 4))
    sig = body + click
    sig[-fade:] *= np.linspace(1.0, 0.0, fade)
    return (sig / (np.max(np.abs(sig)) + 1e-9)).astype(np.float32)


def synth_snare_clap(
    style: str = "crisp_snare", dur_sec: float = 0.22, seed: int = 909, sr: int = SR
) -> np.ndarray:
    """
    Commandment 4: Linear-filtered snare / clap — NEVER passes drum noise through `np.tanh`!
    """
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    rng = np.random.default_rng(seed)
    raw_noise = rng.standard_normal(n).astype(np.float32)

    if style == "club_clap":
        # Classic 4-microburst handclap envelope on linear bandpass noise
        burst = (
            0.70 * np.exp(-np.maximum(0.0, t - 0.000) / 0.007) * (t >= 0.000)
            + 0.80 * np.exp(-np.maximum(0.0, t - 0.009) / 0.007) * (t >= 0.009)
            + 0.90 * np.exp(-np.maximum(0.0, t - 0.018) / 0.008) * (t >= 0.018)
            + 1.00 * np.exp(-np.maximum(0.0, t - 0.028) / 0.068) * (t >= 0.028)
        )
        air = biquad_bp(raw_noise, 1850.0, q=1.1, sr=sr) + 0.55 * biquad_hp(raw_noise, 5200.0, sr=sr)
        sig = air * burst.astype(np.float32)
    else:
        f1 = 188.0 + 90.0 * np.exp(-t / 0.012)
        f2 = 332.0 + 110.0 * np.exp(-t / 0.010)
        tonal = (
            0.62 * np.sin(2.0 * np.pi * np.cumsum(f1) / sr) * np.exp(-t / 0.055)
            + 0.34 * np.sin(2.0 * np.pi * np.cumsum(f2) / sr) * np.exp(-t / 0.038)
        )
        wires = (
            0.55 * biquad_bp(raw_noise, 2600.0, q=0.95, sr=sr)
            + 0.65 * biquad_hp(raw_noise, 6200.0, sr=sr)
        ) * np.exp(-t / 0.078)
        sig = tonal.astype(np.float32) + wires.astype(np.float32)

    fade = min(int(0.015 * sr), max(1, n // 4))
    sig[-fade:] *= np.linspace(1.0, 0.0, fade, dtype=np.float32)
    return (sig / (float(np.max(np.abs(sig))) + 1e-9)).astype(np.float32)


def synth_hat(open_hat: bool = False, seed: int = 808, sr: int = SR) -> np.ndarray:
    """Crisp > 8.2 kHz metallic hi-hat using inharmonic band-limited square partials + linear air."""
    dur = 0.24 if open_hat else 0.058
    n = max(1, int(round(dur * sr)))
    t = np.arange(n, dtype=np.float32) / sr
    rng = np.random.default_rng(seed)
    # 6 metallic cymbal ratios strictly below 12.5 kHz + clean > 8.5 kHz air
    metallic = np.zeros(n, dtype=np.float32)
    for f_m in (3120.0, 4290.0, 5680.0, 7310.0, 9140.0, 11220.0):
        metallic += np.sin(2.0 * np.pi * f_m * t + float(rng.uniform(0, 6.28))).astype(np.float32)
    air = biquad_hp(rng.standard_normal(n).astype(np.float32), 8600.0, order=3, sr=sr)
    decay = 0.095 if open_hat else 0.019
    env = np.exp(-t / decay) * np.clip(t / 0.0012, 0.0, 1.0)
    sig = (0.35 * biquad_hp(metallic, 7200.0, sr=sr) + 0.65 * air) * env
    sig[-min(256, n):] *= np.linspace(1.0, 0.0, min(256, n), dtype=np.float32)
    return (sig / (float(np.max(np.abs(sig))) + 1e-9)).astype(np.float32)


def synth_tom(freq_hz: float = 130.0, dur_sec: float = 0.24, sr: int = SR) -> np.ndarray:
    """Classic pitched disco / studio tom."""
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    f_env = freq_hz * (1.0 + 0.85 * np.exp(-t / 0.028))
    ph = 2.0 * np.pi * np.cumsum(f_env) / sr
    sig = (np.sin(ph) + 0.22 * np.sin(2.0 * ph) * np.exp(-t / 0.045)) * np.exp(-t / 0.11)
    return (sig / (np.max(np.abs(sig)) + 1e-9)).astype(np.float32)


def synth_bass_note(
    midi_note: int,
    dur_sec: float,
    style: str = "analog_sub_saw",
    cutoff_hz: float = 950.0,
    sr: int = SR,
) -> np.ndarray:
    """Punchy band-limited bass synth (`analog_sub_saw`, `fm_lately`, `picked_rock`)."""
    f0 = midi_to_hz(midi_note)
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float32) / sr

    if style == "fm_lately":
        core = fm_operator_pair(
            f0, dur_sec, mod_ratio=1.0, mod_index_start=2.8, mod_decay=0.075, amp_decay=0.26, sr=sr
        )
        sub = np.sin(2.0 * np.pi * f0 * t).astype(np.float32) * np.exp(-t / 0.38)
        sig = 0.68 * core + 0.48 * sub
    elif style == "picked_rock":
        saw = bandlimited_saw(f0, dur_sec, brightness=0.88, sr=sr)
        pick = fm_operator_pair(f0 * 3.0, min(0.03, dur_sec), mod_ratio=2.5, mod_index_start=2.2, mod_decay=0.008, amp_decay=0.012, sr=sr)
        raw = saw.copy()
        raw[: len(pick)] += 0.28 * pick
        sig = oversample_2x_saturate(raw, drive=1.9, post_lp_hz=cutoff_hz * 1.8, sr=sr)
    else:  # analog_sub_saw
        saw = bandlimited_saw(f0, dur_sec, brightness=0.78, sr=sr)
        sq = bandlimited_square(f0, dur_sec, pulse_width=0.36, brightness=0.72, sr=sr)
        sub = np.sin(2.0 * np.pi * f0 * t).astype(np.float32)
        sig = biquad_lp(0.55 * saw + 0.30 * sq, cutoff_hz, order=2, sr=sr) + 0.55 * sub

    env = np.clip(t / 0.003, 0.0, 1.0) * (0.25 + 0.75 * np.exp(-t / max(0.09, dur_sec * 0.85)))
    rel = min(int(0.012 * sr), max(1, n // 4))
    env[-rel:] *= np.linspace(1.0, 0.0, rel, dtype=np.float32)
    sig = sig * env
    return (sig / (float(np.max(np.abs(sig))) + 1e-9)).astype(np.float32)


def synth_piano_chord(
    midi_notes: list[int],
    dur_sec: float,
    style: str = "m1_house",
    sr: int = SR,
) -> np.ndarray:
    """Zero-noise stereo electric / house piano chord (`m1_house`, `warm_rhodes`, `grand_felt`)."""
    n = max(1, int(round(dur_sec * sr)))
    mix = np.zeros(n, dtype=np.float32)
    t = np.arange(n, dtype=np.float32) / sr

    for idx, m in enumerate(midi_notes):
        f0 = midi_to_hz(m)
        if style == "warm_rhodes":
            tine = fm_operator_pair(f0, dur_sec, mod_ratio=7.0, mod_index_start=1.3, mod_decay=0.09, amp_decay=0.9, sustain_level=0.25, sr=sr)
            body = fm_operator_pair(f0, dur_sec, mod_ratio=1.0, mod_index_start=0.85, mod_decay=0.28, amp_decay=1.1, sustain_level=0.35, sr=sr)
            voice = 0.75 * body + 0.25 * tine
        else:  # m1_house / grand_felt
            harm = bandlimited_saw(f0, dur_sec, brightness=0.76 if style == "m1_house" else 0.52, sr=sr)
            hammer = fm_operator_pair(f0 * 2.0, dur_sec, mod_ratio=3.0, mod_index_start=2.1, mod_decay=0.032, amp_decay=0.45, sustain_level=0.12, sr=sr)
            cutoff = 4600.0 if style == "m1_house" else 2300.0
            voice = biquad_lp(0.62 * harm + 0.45 * hammer, cutoff, sr=sr) * np.exp(-t / 0.65)
        # Subtle 4ms human chord strum
        strum = min(n - 1, idx * int(0.0035 * sr))
        if strum > 0:
            mix[strum:] += voice[: n - strum]
        else:
            mix += voice

    st = stereo_chorus(mix, depth_ms=1.9 if style == "warm_rhodes" else 1.2, mix=0.36, sr=sr)
    return (st / (float(np.max(np.abs(st))) + 1e-9)).astype(np.float32)


def synth_guitar(
    midi_notes: list[int],
    dur_sec: float,
    style: str = "stadium_power",
    sr: int = SR,
) -> np.ndarray:
    """
    Commandment 2: 2x oversampled (96 kHz) electric guitar (`palm_mute`, `stadium_power`, `twin_lead`, `clean_jangle`)
    with pure-tonal FM pick transient (ZERO white noise before high-gain distortion!).
    """
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float32) / sr
    string_bus = np.zeros(n, dtype=np.float32)

    for m in midi_notes:
        f0 = midi_to_hz(m)
        s_a = bandlimited_saw(f0, dur_sec, brightness=0.86, sr=sr)
        s_b = bandlimited_square(f0 * 1.0018, dur_sec, pulse_width=0.33, brightness=0.80, sr=sr)
        pick = fm_operator_pair(
            min(f0 * 4.0, 3200.0),
            min(0.025, dur_sec),
            mod_ratio=2.4,
            mod_index_start=2.4,
            mod_decay=0.006,
            amp_decay=0.009,
            sustain_level=0.0,
            sr=sr,
        )
        raw = 0.62 * s_a + 0.38 * s_b
        raw[: len(pick)] += 0.32 * pick
        if style == "palm_mute":
            raw = biquad_lp(raw, 950.0, sr=sr) * np.exp(-t / 0.095)
        string_bus += raw

    string_bus = biquad_hp(string_bus, 145.0, sr=sr)
    if style == "clean_jangle":
        shaped = oversample_2x_saturate(string_bus, drive=1.25, post_lp_hz=8500.0, sr=sr)
        st = stereo_chorus(shaped, depth_ms=2.6, mix=0.48, rate_hz=0.72, sr=sr)
    else:
        drive = 3.6 if style in ("stadium_power", "twin_lead") else 2.8
        amp = oversample_2x_saturate(string_bus, drive=drive, asym=0.14, post_lp_hz=5400.0, sr=sr)
        # Dual-mic cabinet contour (4x12 resonance around 110 Hz & 2.4 kHz presence, steep 5.6 kHz rolloff)
        cab = biquad_lp(amp, 5600.0, order=3, sr=sr)
        st = stereo_chorus(cab, depth_ms=1.1, mix=0.28, rate_hz=0.42, sr=sr)

    rel = min(int(0.015 * sr), max(1, n // 4))
    st[-rel:] *= np.linspace(1.0, 0.0, rel, dtype=np.float32)[:, None]
    return (st / (float(np.max(np.abs(st))) + 1e-9)).astype(np.float32)


def synth_string_pad(midi_notes: list[int], dur_sec: float, brightness: float = 0.72, sr: int = SR) -> np.ndarray:
    """Sweeping French symphonic / synth string ensemble — zero bow noise."""
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float32) / sr
    bus = np.zeros((n, 2), dtype=np.float32)
    for idx, m in enumerate(midi_notes):
        bus += bandlimited_supersaw(
            midi_to_hz(m), dur_sec, voices=5, detune_cents=11.0, brightness=brightness, seed=700 + idx, sr=sr
        )
    atk = np.clip(t / min(0.22, max(0.04, dur_sec * 0.25)), 0.0, 1.0)
    rel_n = min(int(0.18 * sr), max(1, n // 3))
    env = atk.copy()
    env[-rel_n:] *= np.linspace(1.0, 0.0, rel_n, dtype=np.float32)
    bus = biquad_lp(bus, 6800.0, sr=sr) * env[:, None]
    return (bus / (float(np.max(np.abs(bus))) + 1e-9)).astype(np.float32)


def synth_brass_stab(midi_notes: list[int], dur_sec: float, sr: int = SR) -> np.ndarray:
    """Triumphant Oberheim / JD-800 analog stereo brass hook."""
    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float32) / sr
    bus = np.zeros((n, 2), dtype=np.float32)
    for idx, m in enumerate(midi_notes):
        f0 = midi_to_hz(m)
        lead = analytical_sync_lead(f0, dur_sec, sync_ratio_start=2.4, sync_ratio_end=1.18, sweep_decay=0.06, sr=sr)
        uni = bandlimited_supersaw(f0, dur_sec, voices=3, detune_cents=9.0, brightness=0.84, seed=300 + idx, sr=sr)
        bus[:, 0] += 0.5 * lead + 0.6 * uni[:, 0]
        bus[:, 1] += 0.5 * lead + 0.6 * uni[:, 1]
    env = np.clip(t / 0.014, 0.0, 1.0) * (0.45 + 0.55 * np.exp(-t / max(0.14, dur_sec * 0.7)))
    rel = min(int(0.025 * sr), max(1, n // 4))
    env[-rel:] *= np.linspace(1.0, 0.0, rel, dtype=np.float32)
    bus *= env[:, None]
    return (bus / (float(np.max(np.abs(bus))) + 1e-9)).astype(np.float32)


def synth_formant_choir(
    midi_notes: list[int], dur_sec: float, vowel: str = "A", sr: int = SR
) -> np.ndarray:
    """
    Band-limited 3-formant Gaussian vocal/choir synthesis ('A', 'O', 'E') —
    delivers warm human soul/stadium vocal presence with ZERO TTS speech static!
    """
    formants = {
        "A": [(730.0, 95.0, 1.0), (1090.0, 110.0, 0.65), (2440.0, 160.0, 0.32)],
        "O": [(570.0, 85.0, 1.0), (840.0, 100.0, 0.55), (2410.0, 150.0, 0.22)],
        "E": [(530.0, 80.0, 1.0), (1840.0, 130.0, 0.58), (2480.0, 160.0, 0.30)],
    }.get(vowel.upper(), [(730.0, 95.0, 1.0), (1090.0, 110.0, 0.65), (2440.0, 160.0, 0.32)])

    n = max(1, int(round(dur_sec * sr)))
    t = np.arange(n, dtype=np.float64) / sr
    mono = np.zeros(n, dtype=np.float64)

    for idx, m in enumerate(midi_notes):
        f0 = midi_to_hz(m)
        vib = 2.0 ** ((7.5 * np.sin(2.0 * np.pi * (5.1 + 0.2 * idx) * t + idx)) / 1200.0)
        ph = 2.0 * np.pi * np.cumsum(f0 * vib) / sr
        max_h = max(1, min(42, int(9000.0 // max(f0, 1.0))))
        for h in range(1, max_h + 1):
            fh = h * f0
            w = sum(g * np.exp(-0.5 * (((fh - fc) / bw) ** 2)) for fc, bw, g in formants)
            if w > 1e-4:
                mono += w * np.sin(h * ph)

    atk = np.clip(t / min(0.14, max(0.03, dur_sec * 0.22)), 0.0, 1.0)
    rel = min(int(0.12 * sr), max(1, n // 3))
    env = atk.copy()
    env[-rel:] *= np.linspace(1.0, 0.0, rel)
    st = stereo_chorus((mono * env).astype(np.float32), depth_ms=2.3, mix=0.52, rate_hz=0.48, sr=sr)
    return (st / (float(np.max(np.abs(st))) + 1e-9)).astype(np.float32)

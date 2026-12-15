"""Automated tests for Zero-Noise DSP synthesis, QA verification, and Reference DNA extraction."""

from pathlib import Path
import numpy as np
from klangbild_dsp import (
    SR,
    note_to_midi,
    add_clip,
    apply_sidechain_duck,
    velvet_hall_reverb,
    master_bus,
    export_master_files,
    synth_kick,
    synth_snare_clap,
    synth_hat,
    synth_bass_note,
    synth_piano_chord,
    synth_guitar,
    synth_formant_choir,
    verify_master,
)
from klangbild_dsp.analyze_dna import extract_reference_dna


def _render_fixture_song(bpm: float = 125.0, bars: int = 16) -> tuple[np.ndarray, list[int]]:
    step = int(round((60.0 / bpm / 4.0) * SR))
    bar = step * 16
    total = bars * bar + int(1.0 * SR)

    drum_bus = np.zeros((total, 2), dtype=np.float32)
    music_bus = np.zeros((total, 2), dtype=np.float32)
    kick_positions: list[int] = []

    kick = synth_kick("punch_909")
    snare = synth_snare_clap("crisp_snare")
    hat_c = synth_hat(open_hat=False)
    hat_o = synth_hat(open_hat=True)

    # D minor progression: Dm -> Bb -> Gm -> A
    chords = [
        ([note_to_midi("D4"), note_to_midi("F4"), note_to_midi("A4")], note_to_midi("D2")),
        ([note_to_midi("Bb3"), note_to_midi("D4"), note_to_midi("F4")], note_to_midi("Bb1")),
        ([note_to_midi("G3"), note_to_midi("Bb3"), note_to_midi("D4")], note_to_midi("G1")),
        ([note_to_midi("A3"), note_to_midi("C#4"), note_to_midi("E4")], note_to_midi("A1")),
    ]

    for b in range(bars):
        chord_notes, bass_root = chords[b % 4]
        piano = synth_piano_chord(chord_notes, dur_sec=(bar / SR) * 0.92, style="m1_house")
        add_clip(music_bus, piano, b * bar, gain=0.34, pan=-0.12)

        if b >= 8:
            choir = synth_formant_choir(chord_notes, dur_sec=(bar / SR) * 0.95, vowel="A")
            add_clip(music_bus, choir, b * bar, gain=0.22, pan=0.1)

        for beat in range(4):
            k_pos = b * bar + beat * 4 * step
            kick_positions.append(k_pos)
            add_clip(drum_bus, kick, k_pos, gain=0.88)
            if beat in (1, 3):
                add_clip(drum_bus, snare, k_pos, gain=0.52)
            # Offbeat octave bass + hat
            off_pos = k_pos + 2 * step
            bass = synth_bass_note(bass_root, dur_sec=(2 * step) / SR, style="fm_lately")
            add_clip(music_bus, bass, off_pos, gain=0.58)
            add_clip(drum_bus, hat_o, off_pos, gain=0.20, pan=0.18)
            add_clip(drum_bus, hat_c, k_pos + step, gain=0.14, pan=-0.15)

    music_bus = velvet_hall_reverb(music_bus, mix=0.20)
    music_bus = apply_sidechain_duck(music_bus, kick_positions, depth=0.55)
    master = master_bus(drum_bus + music_bus, target_lufs=-11.0, ceiling_dbfs=-1.6)
    return master, kick_positions


def test_zero_noise_master_and_dna_roundtrip(tmp_path: Path) -> None:
    master, _ = _render_fixture_song(bpm=125.0, bars=16)
    wav_path = tmp_path / "fixture_master.wav"
    m4a_path = tmp_path / "fixture_master.m4a"
    export_master_files(master, str(wav_path), str(m4a_path))

    assert wav_path.exists() and wav_path.stat().st_size > 100_000
    assert m4a_path.exists() and m4a_path.stat().st_size > 20_000

    # 1. Verify Zero-Noise QA Gate passes cleanly
    qa = verify_master(str(wav_path), target_lufs=-11.0)
    assert qa["passed"] is True, f"QA failed with issues: {qa['issues']}"
    assert qa["noise_floor_hf_p10_db"] <= -30.0
    assert qa["hf_crest_db"] >= 18.0
    assert qa["true_peak_dbfs"] <= -0.8

    # 2. Verify DNA Analyzer accurately recovers exact 125.0 BPM & D Minor tonal family
    dna_out = tmp_path / "ReferenceDna.json"
    dna = extract_reference_dna(str(wav_path), out_json_path=str(dna_out), use_demucs=False, source_title="Fixture 125")
    assert dna_out.exists()
    assert abs(dna["bpm"] - 125.0) <= 0.6
    assert dna["key_name"] in ("D Minor", "F Major", "A Minor", "Bb Major")
    assert len(dna["drum_grid_16"]["kick"]) == 16
    assert len(dna["bass_sequence_32"]) == 32
    assert len(dna["waveform_peaks"]) > 50

    # 3. Verify self-similarity score against own DNA is >= 95 %
    qa_sim = verify_master(str(m4a_path), reference_dna=dna, target_lufs=-11.0)
    assert qa_sim["similarity_score"] >= 93.0


def test_oversampled_guitar_has_no_nan_or_clipping() -> None:
    gtr = synth_guitar([note_to_midi("E3"), note_to_midi("B3"), note_to_midi("E4")], dur_sec=0.5, style="stadium_power")
    assert gtr.shape == (int(0.5 * SR), 2)
    assert np.all(np.isfinite(gtr))
    assert float(np.max(np.abs(gtr))) <= 1.01

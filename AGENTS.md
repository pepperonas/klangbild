# klangbild — Agent & Craftsmanship Guide

**klangbild** is a native macOS creative studio desktop application (Tauri v2 + Rust workspace + React 19 / TypeScript + `uv` Python Zero-Noise 48/96 kHz DSP & Demucs Stem-DNA engine) powered by the local **Antigravity CLI (`agy` Neon subscription + Nano Banana `generate_image` / `image-generator`)**.

## Core Principles

1. **Clean-Room Reference Orientation ("Stark am Original orientieren, mit eigenem Charme"):**
   - Demucs stems (`drums`, `bass`, `other`, `vocals`) and `yt-dlp` downloads live strictly in the local git-ignored cache and are used **100 % for numeric DNA extraction** (BPM, swing, key/chroma, 32-step pitch contour, 4-bar energy map, 10-band octave spectrum, LUFS/LRA).
   - Never sample, slice, or mix reference audio into generated works, and strip all third-party metadata (`ffmpeg -map_metadata -1`) on export.
2. **Zero-Noise Audiophile Standard (48 / 96 kHz):**
   - 100 % band-limited harmonic/FM synthesis (`f0 * h < 12_800 Hz`, zero naive modulo saw/square/hard-sync aliasing).
   - 2× oversampling (`96 kHz`) for tube/guitar saturation + pure-tonal FM pick/hammer transients (zero white noise before nonlinear stages).
   - Discrete multi-tap velvet reflections instead of Gaussian white-noise reverb IRs.
   - Zero `tanh` distortion on broadband drum noise; mono sub `< 130 Hz`; mandatory QA gate (`> 2.5 kHz` noise floor `p10 <= -32 dB`, `Crest >= 20 dB`, `ebur128` LUFS & True Peak).
3. **Antigravity Neon CLI (`agy`):**
   - Orchestrated via `crates/klangbild-agy` calling `~/.local/bin/agy --output-format stream-json --model gemini-4-neon-high` (and `--resume <conversation_id>` for iterative refinement).

## Commands

```bash
pnpm install
cd dsp && uv sync && uv run pytest
cargo test --workspace
pnpm check
pnpm tauri dev
```

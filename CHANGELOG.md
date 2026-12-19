# Changelog

All notable changes to **klangbild** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- **Work title is optional:** leave *Werktitel* empty and Antigravity invents an original title (written to `title.txt` in the take folder and adopted as the project title, also used for cover typography). A title you type is used as-is.
- **Artist is remembered:** the last *Artist / Signatur* is stored locally and restored on the next start.
- **Readable error messages:** every error shown in the app is now a plain German sentence that says what went wrong and what to do, instead of raw tool output. An exhausted Antigravity quota reads e.g. *„Dein Antigravity-Kontingent ist aufgebraucht. Es wird in 13 Std. 22 Min. zurückgesetzt (ca. 13:22 Uhr).“* Also covered: not signed in (`agy login`), no access to the model, service overloaded, no connection, missing `yt-dlp`/`ffmpeg`/`uv`, private/unavailable/age-restricted links, unreadable audio, Demucs running out of memory, a locked or damaged library and failed exports. Unknown failures keep one short *Details* line; the full raw output goes to the log. Stopping a generation is noted in the live log instead of a red banner.

## [0.1.0] - 2026-12-15

### Added

- **Native macOS Tauri v2 Desktop Application (`io.celox.klangbild`):** Three-workspace studio UI (*Klang & Bild Studio*, *Bild-Atelier*, *Archiv*) with macOS overlay titlebar, Finder file drag-and-drop, and `scripts/install-macos.sh` installer for `/Applications/klangbild.app`.
- **Universal Reference Ingest (`klangbild-ingest`):** Local audio (`.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`, `.aac`, `.aiff`), local reference images (`.png`, `.jpg`, `.webp`), embedded cover-art extraction, and YouTube / SoundCloud / Bandcamp URL ingest via `yt-dlp` and `ffmpeg`.
- **Clean-Room Deep Stem-DNA Engine (`dsp/klangbild_dsp/analyze_dna.py`):** In-memory Demucs `htdemucs` 4-stem separation (`drums`, `bass`, `other`, `vocals`) on Apple Silicon MPS / CPU strictly for numeric blueprint extraction (BPM, beat phase, odd-16th swing, log-magnitude harmonic chroma, Krumhansl key & Camelot code, 4-bar chord turnarounds, 16-step drum matrix, 32-step bass & lead contours, 4-bar section dramaturgy, 10-band octave spectrum, and `ebur128` loudness).
- **Zero-Noise 48/96 kHz Procedural Synthesis Engine (`dsp/klangbild_dsp/`):** Band-limited harmonic & FM oscillators (`< 12.8 kHz`), 2× oversampled (`96 kHz`) saturation with pure-tonal FM pick/hammer transients, discrete prime-tap velvet hall reflections, linear drum noise filtering, mono sub crossover (`< 130 Hz`), kick sidechain ducking, 2× oversampled True-Peak lookahead mastering limiter, and automated post-render QA gate (`qa_verify.py`).
- **Antigravity CLI (`agy` Neon Subscription) Orchestrator (`klangbild-agy`):** Streaming `agy --output-format stream-json` integration supporting `gemini-4-neon-high`, `xhigh`, `medium`, and `low`, native Nano Banana artwork generation (`1:1`, `16:9`, `9:16`), live subscription quota badge (`agy usage`), and non-destructive multi-take refinement via `agy --resume <conversation_id>`.
- **Synchronized A/B Reference-vs-New Player & Bundle Exporter (`klangbild-library`):** Equal-power WebAudio A/B crossfader, dual 10-band spectrum overlay, SQLite project/take archive, and one-click `.wav` + `.m4a` (with embedded `1:1` cover artwork) + `.png` bundle export.

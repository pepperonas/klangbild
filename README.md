<div align="center">

<a href="https://github.com/pepperonas/klangbild"><img src="docs/banner.png" alt="klangbild — native macOS studio for reference-guided zero-noise music synthesis and visual artwork powered by Antigravity Neon" width="100%"></a>

# 🎛️ klangbild

**English** · [Deutsch](README.de.md)

**A native macOS creative studio that analyzes reference tracks & images in a clean room and crafts original 48/96 kHz zero-noise music and visual artwork suites via Antigravity CLI (Neon + Nano Banana).**

<p>
  <a href="https://www.paypal.com/donate/?business=martin.pfeffer@celox.io&currency_code=EUR&item_name=klangbild"><img alt="Donate with PayPal" height="46" src="https://img.shields.io/badge/%E2%98%95_Donate-via_PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white"></a>
  &nbsp;
  <a href="https://g.page/r/CXgdRV3QysvxEBM/review"><img alt="Rate celox.io on Google Maps" height="46" src="https://img.shields.io/badge/%E2%AD%90_Rate_celox.io-on_Google_Maps-4285F4?style=for-the-badge&logo=googlemaps&logoColor=white"></a>
</p>

<!-- BADGES:BIG — computed by tools/stats.mjs -->
[![version](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/version.json&style=for-the-badge)](CHANGELOG.md)
[![unit tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/unit-tests.json&style=for-the-badge)](#-testing)
[![lines of code](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc.json&style=for-the-badge)](#%EF%B8%8F-project-structure)
[![test code](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/test-code.json&style=for-the-badge)](#-testing)

</div>

<!-- Live numbers -->
[![Rust tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-rust.json)](crates)
[![DSP tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-python.json)](dsp)
[![UI tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-frontend.json)](src)
[![Rust LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-rust.json)](crates)
[![Python DSP LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-python.json)](dsp)
[![TypeScript LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-ts.json)](src)
[![CSS LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-css.json)](src)

<!-- Project status -->
[![CI](https://img.shields.io/github/actions/workflow/status/pepperonas/klangbild/ci.yml?branch=main&label=CI&logo=githubactions&logoColor=white)](https://github.com/pepperonas/klangbild/actions/workflows/ci.yml)
[![Last commit](https://img.shields.io/github/last-commit/pepperonas/klangbild?logo=git&logoColor=white)](https://github.com/pepperonas/klangbild/commits/main)
[![Repo size](https://img.shields.io/github/repo-size/pepperonas/klangbild?logo=github&logoColor=white)](https://github.com/pepperonas/klangbild)
[![Top language](https://img.shields.io/github/languages/top/pepperonas/klangbild?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Stars](https://img.shields.io/github/stars/pepperonas/klangbild?logo=github&logoColor=white)](https://github.com/pepperonas/klangbild/stargazers)
[![License: MIT](https://img.shields.io/github/license/pepperonas/klangbild?color=blue)](LICENSE)
[![Made by celox.io](https://img.shields.io/badge/made%20by-celox.io-5B4BFF)](https://celox.io)

<!-- Platform, Audio & AI Stack -->
[![Platform](https://img.shields.io/badge/platform-macOS%2013%2B-000000?logo=apple&logoColor=white)](#-getting-started)
[![Apple Silicon](https://img.shields.io/badge/Apple%20Silicon-MPS%20%2B%20arm64-000000?logo=apple&logoColor=white)](#-getting-started)
[![DSP](https://img.shields.io/badge/DSP-48%20%2F%2096%20kHz%20Zero--Noise-F59E0B)](#-zero-noise-4896-khz-dsp-standard)
[![Demucs](https://img.shields.io/badge/stems-Demucs%20htdemucs-22D3EE)](#-clean-room-deep-stem-dna)
[![AI Backend](https://img.shields.io/badge/AI-Antigravity%20CLI%20(Neon%20%2B%20Nano%20Banana)-0891B2)](#%EF%B8%8F-architecture)

<!-- Language, build & toolchain -->
[![Rust](https://img.shields.io/badge/Rust-1.82%2B%20%C2%B7%20unsafe%20forbid-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri](https://img.shields.io/badge/Tauri-2.13-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![TypeScript](https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org)
[![Python](https://img.shields.io/badge/Python%20DSP-3.12%20via%20uv-3776AB?logo=python&logoColor=white)](dsp)
[![PyTorch](https://img.shields.io/badge/PyTorch-2.15%20MPS-EE4C2C?logo=pytorch&logoColor=white)](dsp)
[![SQLite](https://img.shields.io/badge/SQLite-rusqlite%20bundled-003B57?logo=sqlite&logoColor=white)](crates/klangbild-library)
[![Clippy](https://img.shields.io/badge/clippy-%E2%80%91D%20warnings-DEA584?logo=rust&logoColor=white)](.github/workflows/ci.yml)
[![SemVer](https://img.shields.io/badge/SemVer-2.0.0-303030?logo=semver&logoColor=white)](https://semver.org)
[![Keep a Changelog](https://img.shields.io/badge/changelog-Keep%20a%20Changelog-E05735?logo=keepachangelog&logoColor=white)](CHANGELOG.md)

---

## Table of contents

- [📸 Screenshots](#-screenshots)
- [✨ Features](#-features)
- [🧬 Clean-room Deep Stem-DNA](#-clean-room-deep-stem-dna)
- [🔊 Zero-Noise 48/96 kHz DSP standard](#-zero-noise-4896-khz-dsp-standard)
- [🏛️ Architecture](#%EF%B8%8F-architecture)
- [🚀 Getting started](#-getting-started)
- [🧪 Testing](#-testing)
- [🗂️ Project structure](#%EF%B8%8F-project-structure)
- [🤝 Contributing](#-contributing)
- [📄 License](#-license)

---

## 📸 Screenshots

| **Klang & Bild Studio** (Reference DNA → Song + Artwork Suite) | **Bild-Atelier** (Standalone Reference Image & Visual Studio) |
|---|---|
| ![Klang & Bild Studio](docs/screenshots/studio.png) | ![Bild-Atelier](docs/screenshots/atelier.png) |

---

## ✨ Features

- **Universal Reference Ingest:** Drop local audio files (`.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`, `.aac`, `.aiff`), reference images (`.png`, `.jpg`, `.webp`), or paste **YouTube / SoundCloud / Bandcamp URLs** (`yt-dlp` + `ffmpeg` 48 kHz PCM + high-resolution thumbnail extraction).
- **Twin-Fidelity Dial (`Original-Nähe`, Default `85 %` — *Close Studio Twin*):** Anchors BPM, Camelot key/mode, odd-16th swing pocket, 4-bar section dramaturgy, and 10-band spectral warmth tightly to the reference while composing an independent sibling melody with unmistakable charm of its own.
- **Music + Artwork Suite & Standalone *Bild-Atelier*:** Generates cohesive `1:1` Album Covers, `16:9` Stage/YouTube Backdrops, and `9:16` Story Cards via Antigravity's native Nano Banana image generator — either coupled to the song's sonic DNA & reference thumbnail or standalone in the *Bild-Atelier* tab.
- **Zero Extra API Keys (`agy` Neon Subscription):** Streams real-time NDJSON thoughts, tool execution, and subscription quota (`agy usage`) directly through your local `~/.local/bin/agy` CLI (`gemini-4-neon-high` / `xhigh` / `medium` / `low`).
- **Beat-Synced A/B Crossfader & `agy --resume` Refinement:** Equal-power WebAudio crossfader (`[A: Original] ◄━━●━━► [B: New Work]`) with dual overlaid 10-band octave spectrum analyzer, non-destructive take history (`Take 1 → Take 2`), and one-click `.wav` + `.m4a` (with embedded `1:1` cover art) + `.png` bundle export.

---

## 🧬 Clean-room Deep Stem-DNA

`klangbild` separates reference audio locally in a temporary cache via **Demucs (`htdemucs`, Apple Silicon MPS)** into `drums`, `bass`, `other`, and `vocals` **exclusively for mathematical blueprint extraction** (`ReferenceDna.json`):

1. **Drums Stem:** 16- & 64-beat onset autocorrelation BPM, kick phase offset (`ms`), odd-16th swing (`ms` & `%`), and a 16-step `[kick, snare, hat]` velocity matrix.
2. **Bass Stem:** Loop-averaged 32-step (2-bar) fundamental root sequence (`MIDI` + `Hz` + energy).
3. **Harmony (`other`) Stem:** Log-magnitude harmonic chroma (above sub-kick fundamentals), Krumhansl-Kessler key & Camelot code (`1A–12B`), 4-bar chord turnarounds, and 32-step lead contour.
4. **Full Mix:** 4-bar structural section map (`intro`, `verse_groove`, `build_transition`, `drop`, `breakdown`, `outro`), 10-band octave spectrum (`25 Hz – 20 kHz`), and `ebur128` Integrated LUFS, LRA, and True Peak.

Zero raw audio samples from the reference ever enter the generated track, and all exported files strip third-party metadata (`ffmpeg -map_metadata -1`).

---

## 🔊 Zero-Noise 48/96 kHz DSP standard

Procedural Python synthesis often suffers from subtle metallic Nyquist foldback or stochastic hiss. `dsp/klangbild_dsp/` enforces five physical guarantees:

1. **100 % Band-Limited Oscillators (`< 12.8 kHz`):** Additive harmonic & band-guarded FM oscillators plus analytical Gaussian sync-formant bells — zero modulo saw/square or hard-sync phase-reset aliasing.
2. **2× Oversampling (`96 kHz`) & Tonal FM Transients:** Guitar/tube saturation runs at `96 kHz` with polyphase anti-aliasing filters and pure-tonal FM pick/hammer chirps (zero white noise before high-gain distortion).
3. **Discrete Velvet Reflections:** Prime-spaced decorrelated stereo delay taps with progressive high damping — zero Gaussian white-noise reverb IRs.
4. **Linear Drum Filtering & Formant Choirs:** Crisp `> 8.2 kHz` linear-filtered hats/snares (never `tanh` on broadband noise) and 3-vowel Gaussian formant vocal harmonies (zero TTS speech static).
5. **Automated Post-Render QA Gate (`qa_verify.py`):** Verifies `> 2.5 kHz` 50-ms noise-floor percentiles (`p10 <= -29 dB`, `Crest >= 17.5 dB`), `ebur128` LUFS, and `2×`-oversampled True Peak (`<= -0.8 dBFS`).

---

## 🏛️ Architecture

```text
┌────────────────────────────────────────────────────────────────────────────┐
│  React 19 + TypeScript Studio GUI (src/)                                   │
│  • Klang & Bild Studio  • Bild-Atelier  • Equal-Power A/B Crossfader       │
└───────────────────────────────────┬────────────────────────────────────────┘
                                    │ Tauri v2 IPC + Streaming Events
┌───────────────────────────────────▼────────────────────────────────────────┐
│  Rust Workspace (src-tauri/ + crates/) — #![forbid(unsafe_code)]           │
│  • klangbild-core    Domain types & Twin-Fidelity clean-room prompt engine │
│  • klangbild-ingest  yt-dlp, ffmpeg 48 kHz PCM & uv Python runtime manager │
│  • klangbild-agy     Async tokio NDJSON runner (agy stream-json & --resume)│
│  • klangbild-library Bundled SQLite archive, take history & M4A art muxer  │
└───────────────┬───────────────────────────────────────────┬────────────────┘
                │                                           │
┌───────────────▼───────────────────────┐   ┌───────────────▼────────────────┐
│  dsp/klangbild_dsp (uv Python 3.12)   │   │  ~/.local/bin/agy (Neon CLI)   │
│  • Demucs htdemucs MPS Stem-DNA       │◄──┤  • gemini-4-neon-high / xhigh  │
│  • 48/96 kHz Zero-Noise Synth & QA    │   │  • Nano Banana generate_image  │
└───────────────────────────────────────┘   └────────────────────────────────┘
```

---

## 🚀 Getting started

### Prerequisites (macOS 13+ · Apple Silicon recommended)

- **Antigravity CLI (`agy`)** signed into your Neon subscription (`agy login`)
- **ffmpeg** & **yt-dlp** (`brew install ffmpeg yt-dlp`)
- **uv** (`brew install uv`), **Rust** (`1.82+`), **Node.js** (`22+`), and **pnpm** (`10+`)

### Build & install into `/Applications/klangbild.app`

```bash
git clone https://github.com/pepperonas/klangbild.git
cd klangbild
pnpm install
bash scripts/install-macos.sh
```

`scripts/install-macos.sh` provisions `dsp/.venv` via `uv`, builds the release macOS bundle, verifies `codesign --verify --deep --strict`, installs `/Applications/klangbild.app` via `ditto`, clears Gatekeeper quarantine attributes, and launches the app.

### Run in live development mode

```bash
pnpm tauri dev
```

---

## 🧪 Testing

```bash
pnpm check                                            # tsc + vitest + vite build + cargo test
cargo clippy --workspace --all-targets -- -D warnings # strict zero-warning Rust lints
(cd dsp && uv run pytest -v)                          # Zero-Noise QA + DNA roundtrip tests
node tools/stats.mjs                                  # refresh .github/badges/*.json
```

---

## 🗂️ Project structure

```text
klangbild/
├── crates/
│   ├── klangbild-core/       # Domain types, Twin-Fidelity tiers & prompt compiler
│   ├── klangbild-ingest/     # yt-dlp, ffmpeg, cover extraction & uv bootstrapper
│   ├── klangbild-agy/        # Streaming agy CLI (stream-json, --resume, usage quota)
│   └── klangbild-library/    # SQLite project/take store & export bundler
├── dsp/
│   ├── klangbild_dsp/        # 48/96 kHz Zero-Noise oscillators, instruments, QA & Demucs DNA
│   └── tests/                # Pytest audio & DNA roundtrip verification
├── src/                      # React 19 + TypeScript Studio GUI & A/B WebAudio player
├── src-tauri/                # Tauri v2 macOS shell, capabilities & sealed bundle config
├── scripts/install-macos.sh  # One-command macOS release builder & /Applications installer
└── tools/stats.mjs           # Measured SLOC & test badge generator
```

---

## 🤝 Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## 📄 License

[MIT](LICENSE) © 2026 [Martin Pfeffer](https://celox.io)

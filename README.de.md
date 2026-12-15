<div align="center">

<a href="https://github.com/pepperonas/klangbild"><img src="docs/banner.png" alt="klangbild — natives macOS-Studio für referenzgeleitete Zero-Noise-Musiksynthese und visuelle Artworks via Antigravity Neon" width="100%"></a>

# 🎛️ klangbild

[English](README.md) · **Deutsch**

**Ein natives macOS-Kreativstudio, das Referenz-Songs & Bilder im Clean-Room analysiert und daraus mittels Antigravity CLI (Neon + Nano Banana) eigenständige, 100 % rauschfreie 48/96-kHz-Musikwerke und passende Bild-Suites erschafft.**

<p>
  <a href="https://www.paypal.com/donate/?business=martin.pfeffer@celox.io&currency_code=EUR&item_name=klangbild"><img alt="Spenden via PayPal" height="46" src="https://img.shields.io/badge/%E2%98%95_Kaffeekasse-Spenden_via_PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white"></a>
  &nbsp;
  <a href="https://g.page/r/CXgdRV3QysvxEBM/review"><img alt="celox.io auf Google Maps bewerten" height="46" src="https://img.shields.io/badge/%E2%AD%90_celox.io_bewerten-auf_Google_Maps-4285F4?style=for-the-badge&logo=googlemaps&logoColor=white"></a>
</p>

<!-- BADGES:BIG — berechnet von tools/stats.mjs -->
[![version](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/version.json&style=for-the-badge)](CHANGELOG.md)
[![unit tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/unit-tests.json&style=for-the-badge)](#-tests)
[![lines of code](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc.json&style=for-the-badge)](#%EF%B8%8F-projektstruktur)
[![test code](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/test-code.json&style=for-the-badge)](#-tests)

</div>

[![Rust tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-rust.json)](crates)
[![DSP tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-python.json)](dsp)
[![UI tests](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/tests-frontend.json)](src)
[![Rust LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-rust.json)](crates)
[![Python DSP LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-python.json)](dsp)
[![TypeScript LoC](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/pepperonas/klangbild/main/.github/badges/loc-ts.json)](src)
[![CI](https://img.shields.io/github/actions/workflow/status/pepperonas/klangbild/ci.yml?branch=main&label=CI&logo=githubactions&logoColor=white)](https://github.com/pepperonas/klangbild/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/pepperonas/klangbild?color=blue)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-macOS%2013%2B-000000?logo=apple&logoColor=white)](#-installation--start)
[![DSP](https://img.shields.io/badge/DSP-48%20%2F%2096%20kHz%20Zero--Noise-F59E0B)](#-der-4896-khz-zero-noise-standard)
[![Demucs](https://img.shields.io/badge/Stems-Demucs%20htdemucs-22D3EE)](#-clean-room-stem-dna)
[![AI Backend](https://img.shields.io/badge/KI-Antigravity%20CLI%20(Neon%20%2B%20Nano%20Banana)-0891B2)](#%EF%B8%8F-architektur)
[![Made by celox.io](https://img.shields.io/badge/made%20by-celox.io-5B4BFF)](https://celox.io)

<sub>Die vollständige Badge-Übersicht steht im [englischen README](README.md).</sub>

> **Leitidee:** *Klang rein. Klang & Bild raus — im Zweifel eng an der Seele, dem Groove und der Harmonie des Originals orientiert, aber 100 % neu synthetisiert, frei von Rauschen und mit eigenem handwerklichem Charme.*

---

## Inhalt

- [📸 Screenshots](#-screenshots)
- [✨ Funktionen](#-funktionen)
- [🧬 Clean-Room Stem-DNA](#-clean-room-stem-dna)
- [🔊 Der 48/96-kHz Zero-Noise-Standard](#-der-4896-khz-zero-noise-standard)
- [🏛️ Architektur](#%EF%B8%8F-architektur)
- [🚀 Installation & Start](#-installation--start)
- [🧪 Tests](#-tests)
- [🗂️ Projektstruktur](#%EF%B8%8F-projektstruktur)
- [📄 Lizenz](#-lizenz)

---

## 📸 Screenshots

| **Klang & Bild Studio** (Referenz-DNA → Song + Artwork-Suite) | **Bild-Atelier** (Eigenständiges Referenz-Bildstudio) |
|---|---|
| ![Klang & Bild Studio](docs/screenshots/studio.png) | ![Bild-Atelier](docs/screenshots/atelier.png) |

---

## ✨ Funktionen

- **Universeller Vorlagen-Ingest:** Lokale Audiodateien (`.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`, `.aac`, `.aiff`), Referenzbilder (`.png`, `.jpg`, `.webp`) per Finder-Drag-&-Drop oder **YouTube / SoundCloud / Bandcamp Links** (`yt-dlp` + `ffmpeg` 48 kHz PCM + High-Res-Thumbnail).
- **Original-Nähe (`Twin-Fidelity`, Default `85 %` — *Enger Stil- & Groove-Zwilling*):** Hält BPM, Tonart/Camelot, Swing-Pocket, 4-Takt-Dramaturgie und 10-Band-Klangfarbe eng am Original und komponiert darüber eine eigenständige Geschwister-Melodie mit eigenem Charme.
- **Musik + Artwork-Suite & eigenständiges *Bild-Atelier*:** Erzeugt parallel passende `1:1`-Cover, `16:9`-Stage-/YouTube-Visuals und `9:16`-Story-Cards über den in Antigravity integrierten Nano-Banana-Generator — gekoppelt an Song-DNA & Referenz-Thumbnail oder separat im Tab *Bild-Atelier*.
- **Keine zusätzlichen API-Kosten (`agy` Neon Subscription):** Nutzt direkt deine bestehende `~/.local/bin/agy`-Anmeldung (`gemini-4-neon-high` / `xhigh` / `medium`) inkl. Live-Streaming des Protokolls und Quota-Anzeige (`agy usage`).
- **Synchronisierter A/B-Crossfader & `agy --resume` Nachschärfen:** Gleichleistungs-Überblendung (`[A: Original] ◄━━●━━► [B: Neues Werk]`) mit Dual-10-Band-Spektrum, verlustfreier Take-Historie (`Take 1 → Take 2`) und 1-Klick-Export (`.wav` + `.m4a` mit eingebettetem `1:1`-Cover + `.png`).

---

## 🧬 Clean-Room Stem-DNA

`klangbild` zerlegt Referenz-Songs lokal im temporären Cache mittels **Demucs (`htdemucs`, Apple Silicon MPS)** in `drums`, `bass`, `other` und `vocals` — **ausschließlich zur mathematischen Merkmalsextraktion** (`ReferenceDna.json`):

- **Drums:** Exakte BPM (16- & 64-Beat-Autokorrelation), Kick-Phasenversatz, Swing (`ms` & `%`) und 16-Step-Anschlagsmatrix.
- **Bass & Harmonie:** 32-Step-Grundtonsequenz, logarithmisches Harmonie-Chroma, Krumhansl-Tonart + Camelot-Code (`1A–12B`) und 4-Takt-Akkord-Turnaround.
- **Gesamtmix:** 4-Takt-Dramaturgie (`Intro`, `Groove`, `Build`, `Drop`, `Breakdown`, `Outro`), 10-Band-Oktavspektrum und `ebur128`-Lautheit (`LUFS`, `LRA`, `True Peak`).

Kein einziges Sample des Originals landet im neuen Werk; alle Exporte werden sauber ohne Fremd-Metadaten geschrieben (`ffmpeg -map_metadata -1`).

---

## 🔊 Der 48/96-kHz Zero-Noise-Standard

`dsp/klangbild_dsp/` eliminiert die fünf typischen Rausch- und Aliasing-Quellen prozeduraler Audio-Synthese:

1. **100 % bandbegrenzte Oszillatoren (`< 12.8 kHz`):** Additive Harmonische, bandgeschützte FM-Operatoren und analytische Gaußsche Sync-Formant-Glocken (null Modulo-Sägezahn-/Hard-Sync-Aliasing).
2. **2×-Oversampling (`96 kHz`) & tonale FM-Transienten:** Röhren-/Gitarren-Sättigung auf `96 kHz` mit Polyphasen-Anti-Aliasing und rein tonalen FM-Plektrum-/Hammer-Chirps.
3. **Diskrete Velvet-Reflexionen:** Primzahl-gestaffelte Stereo-Tap-Reflexionen statt verrauschter White-Noise-Hall-IRs.
4. **Lineare Drum-Filterung & Vokal-Formant-Chöre:** Kein `tanh` auf Drum-Rauschen; warme 3-Vokal-Formant-Chöre ohne TTS-Sprachartefakte.
5. **Automatisches Post-Render QA-Gate (`qa_verify.py`):** Prüft `> 2.5 kHz` Noise-Floor (`p10 <= -29 dB`, `Crest >= 17.5 dB`), `ebur128`-LUFS und `2×`-Oversampled True Peak (`<= -0.8 dBFS`).

---

## 🏛️ Architektur

Details und Diagramme siehe [englisches README](README.md#%EF%B8%8F-architecture).

---

## 🚀 Installation & Start

### Komplett bauen & nach `/Applications/klangbild.app` installieren

```bash
git clone https://github.com/pepperonas/klangbild.git
cd klangbild
pnpm install
bash scripts/install-macos.sh
```

Das Skript synchronisiert `dsp/.venv` via `uv`, baut das signierte Release-Bundle (`klangbild.app`), prüft `codesign --verify --deep --strict`, installiert die App per `ditto` nach `/Applications/klangbild.app` und startet sie.

### Entwicklungsmodus

```bash
pnpm tauri dev
```

---

## 🧪 Tests

```bash
pnpm check                                            # tsc + vitest + vite build + cargo test
cargo clippy --workspace --all-targets -- -D warnings # strikte Rust-Lints ohne Warnungen
(cd dsp && uv run pytest -v)                          # Zero-Noise-QA & DNA-Roundtrip-Tests
node tools/stats.mjs                                  # .github/badges/*.json aktualisieren
```

---

## 🗂️ Projektstruktur

Siehe [Projektstruktur im englischen README](README.md#%EF%B8%8F-project-structure).

## 📄 Lizenz

[MIT](LICENSE) © 2026 [Martin Pfeffer](https://celox.io)

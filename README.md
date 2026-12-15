# klangbild

> **Klang rein. Klang & Bild raus — nah an der Seele des Originals, mit eigenem handwerklichem Charme und null Rauschen.**

`klangbild` ist eine native macOS-Desktop-Studioanwendung (**Tauri v2 · Rust · React 19 · isolierte `uv` Python/PyTorch/Demucs 48/96 kHz DSP-Engine**), angetrieben über deine lokale **Antigravity CLI (`agy` Neon Subscription: `gemini-4-neon-high` / `xhigh` / `medium` + integrierter `generate_image` / Nano-Banana-Generator)** ohne zusätzliche API-Keys.

---

## Highlights

- **Universeller Referenz-Ingest:** Lokale Audio-Dateien (`.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`), Referenzbilder (`.png`, `.jpg`, `.webp`) per Drag & Drop oder **YouTube / SoundCloud / Bandcamp Links** (`yt-dlp` + `ffmpeg` 48 kHz PCM + High-Res-Thumbnail).
- **Clean-Room Deep Stem-DNA (`Demucs htdemucs` + 48 kHz FFT-Grid):** Trennt das Original lokal *ausschließlich zur mathematischen Analyse* in `Drums`, `Bass`, `Harmonie` und `Vocals` — kein Sampling, kein Kopieren von Roh-Audio. Extrahiert BPM, Swing-Pocket (`ms` & `%`), Tonart & Camelot-Code, 4-Takt-Akkord-Turnarounds, 16-Step-Drum-Matrix, 32-Step-Bass-/Lead-Kontur, 4-Takt-Dramaturgie, 10-Band-Oktavspektrum und `ebur128`-Lautheit.
- **Original-Nähe (`Twin-Fidelity`, Default `85 %` — *Enger Stil- & Groove-Zwilling*):** Orientiert Tempo, Tonart, Swing, Dramaturgie und spektrale Wärme im Zweifel eng am Original und komponiert darüber eine eigenständige Geschwister-Melodie mit eigenem Charme.
- **Zero-Noise 48/96 kHz Audiophile DSP (`dsp/klangbild_dsp`):** 100 % bandbegrenzte Oszillatoren (`< 12.8 kHz`), 2×-Oversampling (`96 kHz`) für Gitarren-/Röhren-Sättigung mit tonalen FM-Transienten, rauschfreie diskrete Velvet-Hall-Reflexionen, Mono-Sub (`< 130 Hz`), samplegenaues Kick-Sidechain-Ducking und 2×-Oversampled True-Peak-Mastering-Limiter inkl. automatischem **Zero-Noise QA-Gate**.
- **Musik + Bild-Suite & eigenständiges Bild-Atelier:** Erzeugt parallel passende Artworks (`1:1 Cover`, `16:9 Stage / YouTube`, `9:16 Story`) via Antigravity Nano Banana — oder arbeitet im Tab **Bild-Atelier** als eigenständiges Referenz-Bildstudio.
- **Synchronisierter A/B-Crossfader & `agy --resume` Nachschärfen:** Nahtloses Überblenden zwischen `[A: Original]` und `[B: Neues Werk]` inkl. 10-Band-Spektrum-Overlay sowie verlustfreies Verfeinern (`Take 1 → Take 2 → …`) in derselben Antigravity-Neon-Session.

---

## Start & Entwicklung

```bash
cd /Users/martin/claude/klangbild

# 1. Einmalig Abhängigkeiten prüfen
pnpm install
(cd dsp && uv sync --extra dev)

# 2. Native macOS Desktop-App im Dev-Modus starten
pnpm tauri dev

# 3. Vollständige Qualitätsprüfung (TypeScript + Vitest + Pytest + Rust Tests & Clippy)
pnpm check
(cd dsp && uv run pytest)
cargo clippy --workspace --all-targets -- -D warnings

# 4. Fertiges macOS .app / .dmg Bundle bauen
pnpm tauri build
```

# Contributing to klangbild

Contributions, bug reports, and DSP/UI improvements are welcome.

## Development Setup

1. Install **Rust** (`1.82+`), **Node.js** (`22+`), **pnpm** (`10+`), **uv**, **ffmpeg**, **yt-dlp**, and the **Antigravity CLI (`agy`)**.
2. Clone and bootstrap dependencies:
   ```bash
   pnpm install
   (cd dsp && uv sync)
   ```
3. Run the full quality gate before opening a pull request:
   ```bash
   pnpm check
   cargo clippy --workspace --all-targets -- -D warnings
   (cd dsp && uv run pytest)
   node tools/stats.mjs
   ```

## Clean-Room & Zero-Noise Rules

- Never copy, slice, or mix reference audio into generated works; reference files and Demucs stems are used strictly for numeric feature extraction.
- Every periodic oscillator in `dsp/klangbild_dsp/` must remain strictly band-limited below `12.8 kHz`, nonlinear stages must run 2× oversampled (`96 kHz`), and every change to DSP code must pass `dsp/tests/test_dsp_and_dna.py`.
- Follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`).

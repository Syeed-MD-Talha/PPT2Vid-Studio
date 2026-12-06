# PPT2Vid Studio

**Turn a PowerPoint or PDF into a narrated MP4, locally on Windows.**

PPT2Vid Studio reads your slides, writes a narration script with a vision-capable AI model you choose, speaks it with the local KittenTTS Mini 0.8 engine, and exports a 1080p/720p H.264/AAC video with optional SRT captions.

## Demo video

[![Watch the 1-minute PPT2Vid Studio demo](docs/media/demo-poster.png)](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/raw/main/docs/media/ppt2vid-studio-demo.mp4)

*Click the image to open the demo video (56 seconds, 1080p, with sound). The voiceover was made with the app's own offline voice.*

## Download

[![Download for Windows](https://img.shields.io/badge/Download-Windows%20installer%20v0.3.1-2ea44f?style=for-the-badge&logo=windows)](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/releases/download/v0.3.1/PPT2Vid.Studio.Setup.exe)

- **[PPT2Vid.Studio.Setup.exe](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/releases/download/v0.3.1/PPT2Vid.Studio.Setup.exe)**: Windows 10/11 (64-bit), 372 MB. All releases are on the [Releases page](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/releases).
- You need your own AI provider API key. Enter it in **Settings** (the gear icon, bottom-left). It is stored in Windows Credential Manager on your PC.
- The installer is not code-signed yet, so Windows SmartScreen may warn you. Click **More info**, then **Run anyway**.
- To check the download, run `Get-FileHash .\PPT2Vid.Studio.Setup.exe` in PowerShell. The SHA-256 should be `33178B444902EC0DA93CAF51E4BA43F450DFF1FABD782130BADC9DAD79F5F593`.

## Highlights

- Import PPTX or PDF. Text and speaker notes are used first; slide images are sent only when needed.
- Bring your own provider: OpenAI, Gemini, Anthropic, OpenRouter, Together, Fireworks, Vultr, or any OpenAI-compatible endpoint. Keys stay in Windows Credential Manager.
- Offline speech with KittenTTS; unchanged audio is cached when you edit.
- Edit narration per slide, preview the measured timeline, and reveal slide objects step by step with progressive objects.
- Fast rendering with bundled FFmpeg, and Remotion for advanced animation.

*Status: development beta (v0.3.1), not a finished release.*

## Screenshots

**Home: start a project or open your workspace**

![PPT2Vid Studio home screen](docs/screenshots/home.png)

**Editor: slides, narration script and voice timeline**

![PPT2Vid Studio project editor](docs/screenshots/editor.png)

## Overview

Version 0.3.1 adds a dark Windows title bar and scrollbars, with one bottom-left Settings gear for provider setup, voice/video preferences and local resources.

A Windows desktop development beta built with Tauri 2, React, TypeScript and Rust. Import a PowerPoint or PDF, generate narration with your saved AI settings and local KittenTTS **Mini 0.8**, preview the measured timeline, and save an H.264/AAC MP4 plus optional SRT. Version 0.3.0 renders ordinary slides directly with bundled FFmpeg; advanced animation uses Remotion with private Node and Chrome runtimes. Python is not used in the production path.

Version 0.3.0 uses up to three parallel AI requests and two speech workers, bounded by available RAM. Unchanged exports reuse a checksum-verified MP4. Generate video already includes export; the Video folder button opens the result. Completed jobs show stage timings, with diagnostic JSON under the project's performance folder. See [performance review](benchmarks/optimization_review.md).

## Run this workspace

The prepared assets and native runtime are present on this machine. Build prerequisites are documented in [Windows setup](docs/DEV_SETUP_WINDOWS.md).

```powershell
npm.cmd ci
npm.cmd run build
npm.cmd run worker:bundle
npm.cmd run prepare:runtime
npm.cmd run tauri -- dev
```

For a production installer, run `npm.cmd run desktop:build`. If a running development executable locks the normal output, set `$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target\shipping'` before building/bundling. The final delivery build uses this separate directory.

## Use the app

1. Choose **Start with your presentation**, or **Take a look around** for the included original five-slide sample.
2. Import a PDF directly. PPTX fidelity rendering needs an installed LibreOffice. Open **Diagnostics → Choose LibreOffice executable** to select `soffice.exe` from a nonstandard installation. Missing converters produce an actionable PDF fallback.
3. Review speaker notes and edit narration for each slide. Save edits before switching slides. Each sentence becomes a measured audio segment.
4. Choose a voice/speed, then **Generate all narration**. Changing text preserves unchanged cached audio; changing voice/speed invalidates affected speech.
5. Select **Preview** to play and seek the compiled timeline. Export supports 1080p/720p, 30 FPS, H.264 yuv420p, AAC 48 kHz, and optional burned-in captions/SRT.
6. For supported PPTX objects, open **Visuals → Progressive objects** and assign the first appearance of objects to narration segments. Build clean states, then preview/export. Future selected objects are physically absent from prior raster states. Groups and complex objects remain flat. Initial bounds: eight stages, ten-slide source deck.

For automatic conversion, set up **Studio settings** once: choose a provider, API base URL, key and vision model, allow slide-image uploads, then **Test vision & save**. Presets include Vultr, OpenAI, Gemini, Fireworks, OpenRouter, Together and Anthropic, plus a custom OpenAI-compatible endpoint. Keys stay in Windows Credential Manager. A synthetic-image probe must pass before generation; models declared text-only are excluded from catalogs.

After setup: **Import → Generate video**. Extracted text/notes are used first; screenshots are sent for images, diagrams, unreadable text or uncertain content, so image-only slides work too. The app writes scripts, generates local speech, compiles captions, and saves an MP4 automatically. Source IDs are assigned locally instead of generated by the model. Completed vision drafts are reused on retry; old text-only drafts are regenerated. Files go to a unique filename in the project exports folder or the saved output folder; **Video folder** opens the result. Manual narration, preview, export and progressive-object tools remain available.

See [automatic video and provider settings](docs/AUTOMATIC_VIDEO.md) for setup, privacy, recovery and compatibility details.

## Storage and recovery

Projects, SQLite metadata, original imports, voice cache, compiled timelines and export history live under `%LOCALAPPDATA%\studio.ppt2vid.desktop`. Original presentations are copied and never rewritten. One processing job runs at a time. Completed speech is saved incrementally; after an interrupted launch, retry the operation to reuse valid cache files. Cancellation stops renderer process trees and stops speech between model chunks.

## Verification

```powershell
cargo test -p studio-core --locked --offline
cargo test -p rust-kitten-tts --locked --offline -- --include-ignored
npm.cmd test
cargo clippy -p studio-core -p rust-kitten-tts --all-targets --locked --offline -- -D warnings
cargo run --release -p studio-core --bin offline-smoke --locked
node scripts/create-workflow-fixture.mjs
cargo run --release -p studio-core --bin reveal-smoke --locked
cargo test -p studio-core --test reveal_pixels -- --include-ignored
```

Measured evidence: [test report](docs/TEST_REPORT.md), [Mini benchmarks](benchmarks/tts_win11.md), [engineering decisions](docs/DECISIONS.md). The five-slide offline test generated a real 46-second 1080p video, preserved unaffected audio during selective regeneration, and reopened saved edits. The six-node workflow test generated genuine progressive states and checked first/last pixels against the source.

This is a development beta, **not a completed commercial release**. Live provider validation requires a user-entered key. A fresh Windows VM test, low-memory hardware baseline, signing, complete distribution/license audit, broader deck compatibility, and all remaining acceptance items are tracked in [the release checklist](docs/RELEASE_CHECKLIST.md). Terminal typewriter effects and full vector reconstruction are not implemented.

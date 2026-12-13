# Engineering decisions

2026-11-08. Windows x64. The supplied blueprint remains the target specification; this document describes the delivered development beta and its deliberate boundaries.

## Selected dependencies

Exact transitive versions are pinned in Cargo.lock and package-lock.json. Important selections: Tauri core 2.12.5, Tauri JS/CLI 2.12.4, dialog 2.8.4, single-instance 2.5.5, React 19.3.1, TypeScript 5.9.3, Vite 8.3.6, Remotion 4.0.541, ort 2.0.0-rc.10, ZIP 2.6.1, roxmltree 0.21.2, rusqlite 0.37.0, pdf-extract 0.12.1 and keyring 3.6.3. No Python process is used in the shipped path.

## Speech

The inspected sibling Rust ONNX2 engine was copied and explicitly adapted to **KittenTTS Mini 0.8**. Nano and KittenTTS 2 were not substituted. Mini revision: `c02725660cea441db4c383af69f1f26f5cd00947`. All three downloaded model/config/voice files have pinned SHA-256 checks in scripts/fetch-model.ps1. The original sibling project is unchanged.

ONNX Runtime and eSpeak NG are loaded dynamically. eSpeak performs phonemization; Kitten produces audio. A serialized warm engine is reused across requests. Segment cache keys include text, voice, speed, revision and preprocessing version. Sample count and SHA-256 validate reused audio. Speech cancellation is checked before writing and between completed model chunks; inference itself cannot be interrupted safely.

## Presentation import

Direct ZIP/XML extraction preserves presentation order, notes, stable shape IDs and simple normalized geometry. Group transforms are not guessed: grouped geometry has no targeting box and stays flattened. The initial parser rejects traversal, macros, DTD/entity declarations, external linked media, oversized parts and excessive archive size/ratio/count. Hyperlinks are retained as source content but never followed.

LibreOffice 26.2.7.3 is the tested optional fidelity converter. A signed official MSI was extracted under ignored vendor/ for development, without installing Office globally. The installed app detects normal LibreOffice paths or accepts a user-selected soffice.exe. The synchronous console entry point and a short disposable profile avoid the Windows deep-profile-path failure found in integration. PowerPoint COM is not implemented. Missing converters produce a PDF fallback instead of a fake reconstruction.

PDF rasterization uses the existing Windows Poppler adapter. Native Rust pdf-extract supplies available page text; raster-only/unsupported text remains editable manually. This replaced the blueprint's suggested Pdfium boundary after the actual Windows feasibility test, avoiding an additional unverified native ABI. Poppler's distribution obligations remain a release gate.

## Rendering and timing

One fixed Remotion composition is prebundled at build time. Export ships a private Node 24.20.0 runtime, Chrome Headless Shell 158.0.8127.2 and the Remotion Windows compositor/FFmpeg n7.1 files. The compositor's encoder and probe also validate output, avoiding two redundant 227 MB binaries. The worker never invokes npm or globally installed Node. Rust removes Windows extended-path prefixes at the Node process boundary; this fixed a reproduced release-only startup failure.

The renderer accepts validated data, never generated JS/HTML/FFmpeg flags. Asset references resolve within the project and are allowlisted by a temporary loopback server. Its inherited environment is cleared except selected Windows runtime variables; provider keys are not passed. Rendering concurrency is one.

Integer cumulative 24 kHz samples control the timeline. Audio is concatenated without per-segment frame rounding, then padded at the final ceiling frame boundary. Captions and scenes derive from the same sample positions. The React preview and export use the same composition; preview maps assets through Tauri's asset protocol. Output uses PNG frame capture and BT.709 conversion to obtain H.264 yuv420p, with AAC at 48 kHz.

## Genuine reveals

Flat motion is explicitly distinct from staged raster mode. Users assign supported top-level shapes/text/images/connectors to narration segments. Temporary PPTX copies physically remove future selected objects, then render clean states. The original file is never modified. Initial limits are eight stages and a ten-slide source deck. Groups and complex objects remain flat. A six-node/five-connector proof exported a real MP4; pixel tests verified hidden future nodes and an exact final-raster match. Full vector reconstruction and terminal typewriter effects are not implemented.

AI scene direction can only choose existing element/segment IDs for focus outlines. Rust supplies measured timing and bounds the focus region away from caption space. Live provider acceptance remains pending a user-entered API key.

## Storage, security and packaging

Typed versioned project documents live in SQLite, with separate job/export metadata and atomic portable JSON snapshots. This first vertical slice uses typed document JSON instead of prematurely normalizing every slide/audio field into separate tables. Completed WAVs are persisted incrementally. Interrupted jobs become retryable; valid cache remains available. A global processing lock bounds work and prevents edits during jobs. The final app uses single-instance protection.

Keys use Windows Credential Manager, never project JSON, SQLite, localStorage, renderer arguments or logs. A temporary dummy-key round trip was tested and cleaned up. OpenAI/Gemini requests require explicit text consent. Screenshot upload is not implemented. Manual narration is protected from AI overwrite.

The final NSIS installer was installed under artifacts/installed-app with shortcuts disabled. That installed executable successfully rendered with Node, Rust and Python absent from PATH. This is a developer-machine installed-bundle test, not a fresh Windows VM guarantee. The final build uses target/shipping so an earlier running test app need not be forcibly closed. Release compilation disables LTO for practical iteration; the initial speech benchmark was captured during the earlier build and is reported as an observed, non-isolated baseline.

License texts and npm/Rust inventories are included. Inventory is not commercial clearance. eSpeak, Poppler, encoder codecs, Chromium and Remotion eligibility require completion of the release checklist before public distribution. No proprietary Office binary or user font is bundled.

## Vision workflow update (2026-11-08)

Automatic narration now always sends the rendered slide PNG, with source text/notes as supplemental context. This removes text extraction as a prerequisite for AI narration. The model returns only spoken segments and review flags; Rust assigns slide/evidence IDs locally, rather than trusting invented object references. JSON/schema formatting is optional per provider, but local validation always applies.

Provider configuration is stored once outside projects. Keys remain in Windows Credential Manager; custom endpoint keys are hashed to separate credential slots. A six-digit synthetic-image challenge must pass before automatic generation. The verified fingerprint includes provider, endpoint, model, format and a hash of the key, so changing them invalidates approval. Public model metadata excludes declared text-only models; unknown model capabilities are resolved by the image test.

Presets implement native Responses (OpenAI), generateContent (Gemini), Messages (Anthropic), and image_url Chat Completions (Vultr, Fireworks, OpenRouter, Together, custom). Compatible endpoints use bearer authentication. This is protocol compatibility, not a claim of support for every provider's proprietary auth extension. Output is named automatically and saved to the configured/project export folder. Existing manual tools remain available.

## Text-first routing (0.2.1)

Narration input now uses extracted text/notes as the primary source. A per-slide nullable visual-content hint records whether a screenshot is needed. PPTX parsing checks pictures, graphics and layout/master inheritance. PDF parsing conservatively identifies image/drawing operators; unknown content and missing extracted text retain screenshot fallback. Local rasters remain necessary for the video itself, regardless of AI input mode.

The same configured vision-capable model receives text-only requests for text-only slides and text-plus-image requests for visual slides. Source IDs remain assigned locally. Speech continues to use sentence clips for measured subtitle timing, but user-facing progress reports actual slide indices rather than audio-clip counts.

## Threading and elapsed time (0.2.2)

The UI labels elapsed time on a separate row in larger tabular digits. This is total time already spent, not an ETA. The workflow caption and slide count are separate blocks.

The current pipeline runs on a background Rust worker and proceeds through script drafting, speech and video in sequence. AI requests are one slide at a time. Speech clips are processed one at a time using one retained ONNX session configured with two intra-operation threads and one inter-operation thread. The Remotion worker reuses a browser and captures up to four frames concurrently, bounded by available CPU and total RAM; encoding also has its own internal work. Thus rendering is parallel, while the application does not yet generate several speech clips or AI scripts concurrently.

## Performance architecture (0.3.0)

Supersedes the sequential task scheduling above. The phases remain scripting → speech → export, while independent AI requests run in a bounded pool of three and speech uses up to two two-thread sessions if free memory permits. One coordinator owns project writes and job progress. Completed work survives errors; equal speech hashes are scheduled once. Model initialization is skipped for fully cached speech, and only one warm session remains during export.

Ordinary static/fade scenes render through a separate full FFmpeg build with libass; rasters are decoded/scaled once and looped, avoiding browser capture per frame. Advanced scenes retain Remotion. Subtitle timing derives from the same integer frame/sample timeline; native subtitle wrapping and box corners can differ from CSS preview. The full encoder adds package size and retains its own actual upstream license/configuration manifest. Private Node/Chrome and the existing compositor remain available for advanced scenes.

A verified video cache hashes timeline data and actual image/audio bytes with a renderer revision. Re-export copies verified bytes only when the fingerprint and checksum match. New settings/content or a changed file invalidates reuse. Stage timings are stored per job and summarized in completion feedback. No provider credentials or slide text enter performance records. Cross-phase scheduling and GPU encoding are deferred until these changes have broader real-deck measurements.

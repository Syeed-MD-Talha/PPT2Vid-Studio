# Windows validation report

Date: 2026-11-08. Environment: Windows x64, AMD64 Family 23 Model 104 Stepping 1, 16 logical processors reported. Worker counts vary by release, phase and available memory as recorded below. This is the developer machine, not a physical 8 GB acceptance system or fresh Windows VM.

## Delivered build

### 0.3.1 — dark Windows chrome and unified settings

- Windows theme is explicitly Dark, with a matching WebView background and dark native form controls. Thin custom dark scrollbars cover the slide list, inspector, text area and dialogs; white tracks/arrows/corners are removed.
- One cog button at the bottom left opens Settings. The avatar, separate voice navigation button, duplicate AI/provider settings shortcuts, voice-card settings button and top-level diagnostics shortcut are removed.
- The Settings dialog groups AI provider, Voice & video and Local resources. Provider form edits remain mounted when switching sections. Voice/video controls are available from the home screen and editor, with an explicit Save action; converter selection and diagnostics remain accessible under Local resources.
- Saved voice/speed/resolution/caption preferences become defaults for new projects. Saving from an open project also applies them to that project; other existing projects keep their choices. Voice changes invalidate audio while preserving narration, and generation blocks concurrent settings writes.
- All 40 backend tests passed with native/mock integrations enabled. New tests cover preference persistence, new-project inheritance, existing-project protection, script preservation and busy-state rejection. All five JavaScript tests, TypeScript/React production build and Rust static checks passed. The native rendering architecture from 0.3.0 remains in use.
- Native Windows inspection confirmed the dark title bar/scrollbars, reduced sidebar and all three Settings sections. Voice/video preferences loaded through the new desktop commands. No user settings or narration were saved during the visual inspection; the preview was closed afterward.

### 0.3.0 — parallel generation and native video export

- Three bounded AI request workers with a reused HTTP client and Retry-After handling. A single coordinator saves completed drafts, including in-flight successes after a failure, and preserves manual narration and slide order.
- Up to two independent Mini sessions, each with two inference threads, according to CPU count/free RAM. Identical sentences are deduplicated, temporary filenames are unique, and cached retries do not load model assets. The extra session is dropped before rendering.
- Ordinary fade/static slides use bundled FFmpeg 8.1.1, decoding/scaling each raster once and looping it, with native subtitles, progress indication and narration. Pan/zoom, focus and progressive states use Remotion. Native filter/codec failures fall back to Remotion except during cancellation. Native caption boxes/line wrapping can differ slightly from the React preview.
- Content-based, checksum-verified MP4 caching avoids repeated rendering for unchanged exports. Tests cover caption/effect/image/audio invalidation and modified output files. Completion notices show stage timings; performance/<job-id>.json records worker/cache/timing metadata without scripts or credentials.
- Same 15.6-second 1080p/30 FPS timeline: native **6.7407 s**, Remotion **31.3953 s** (78.5% less render time). Native output: 468 frames, H.264 yuv420p, AAC, 1920×1080 at 30 FPS. Full decode passed; an exported subtitle frame was visually inspected. Short synthetic benchmark, not an end-to-end guarantee for a user's deck.
- An unchanged export copied the same MP4 bytes in about 0.34 seconds in an observed integration run. A 15-second six-node progressive animation rendered via Remotion and fully decoded.
- All **37 backend tests** passed with ignored native/mock tests enabled. All **5 JavaScript tests**, React production build and Clippy passed. There are environment warnings about incremental hard-link fallback and existing frontend bundle-size/use-client messages; no failing checks.
- Packaged native encoder source/build URL and SHA-256 are recorded in runtime/flat-ffmpeg.json; the actual upstream license is retained in notices/native/ffmpeg-native-LICENSE.txt. Independent AI, speech and rendering phases remain sequential.

Version 0.3.0 installer: `PPT2Vid Studio Setup.exe`, 390399081 bytes. SHA-256: `A50FFD4B1F81920FAEDC5168CA0D9744DC4A76181D65036212CD61010D62B69C`. Canonical root application and installer both report ProductVersion 0.3.0.

Earlier build details follow.

### 0.2.2 — readable elapsed time

- Progress workflow text, elapsed time and slide progress now occupy separate rows. The timer has an explicit **Elapsed time** label, larger tabular digits and spacing; it cannot run into the MP4 workflow label.
- Threading audit: one background job thread; KittenTTS uses two ONNX intra-operation threads with one clip at a time; AI slide requests are sequential; video capture/rendering uses up to four concurrent frames bounded by CPU/RAM, plus the encoder's own work. The pipeline is not fully parallel across all stages.
- The running process observed for this report was the older `artifacts/installed-app/ppt2vid-studio-0.2.exe`; opening a newer executable while it remains running focuses the old single instance. The active user job was left alone.
- This change is limited to layout/version metadata. React/TypeScript production build is used for verification; the previous backend/native tests remain applicable without repeating media inference for a CSS change.

Version 0.2.2 installer: `PPT2Vid Studio Setup.exe`, 303660661 bytes. SHA-256: `DB8B7BB34E23E21D8ED29C4907885B76FA83EF67238CA15F286DC2659C91DC93`. The consistently named workspace-root executable is also updated.

Earlier build details follow.

### 0.2.1 — text-first inputs and slide-based progress

- The 66-item counter was the speech-sentence count, not the presentation's slide count. Voiceover stages now name the actual slide (`Voiceover · slide N of 13`); the interface does not show raw speech-clip totals as slide progress. Import/render counters carry explicit units.
- Automatic narration uses extracted text and notes first. Screenshots are attached for pictures, charts, tables/SmartArt, diagrams, unreadable text or uncertain content. PPTX routing checks slide/layout/master content; PDF routing conservatively checks page drawing/image operators. Simple text-only pages omit image input. Every slide still has its local raster for video rendering.
- A nullable visual-content hint is persisted per slide. Existing projects acquire hints from their copied source when generation starts; script/audio data is retained. Unknown content keeps visual fallback. The inspected 13-slide imports on this machine were PDFs.
- Request tests verify image parts are absent for text-only input for all eight provider formats. The localhost integration sends a text-only request without image filesystem access, then an image-bearing request. PPTX inheritance and PDF text-versus-graphics routing have tests.
- All 28 Rust tests passed with native checks enabled, including real MP4 export; all 5 JavaScript contract/progress tests passed. React build and Clippy passed. Provider inference in these tests remains simulated.
- The editor refreshes saved scripts/audio during a running job. Starting a job clears stale success notices, avoiding the misleading earlier “project ready” toast during voice generation.

Current 0.2.1 installer: `PPT2Vid Studio Setup.exe`, 303666466 bytes. SHA-256: `8E6581EE9767CE81C7F8648B8D2D72D6196552DD0B23792C73995B8FC667E95B`. A consistently named executable is available at the workspace root as `PPT2Vid Studio.exe`, alongside its resources. The existing running app was not interrupted.

Version 0.2.2 installer: `PPT2Vid Studio Setup.exe`, 303660661 bytes. SHA-256: `DB8B7BB34E23E21D8ED29C4907885B76FA83EF67238CA15F286DC2659C91DC93`. The consistently named workspace-root executable is also updated.

Earlier build details follow.

### 0.2 — saved setup, project Trash and rendering performance

- Generate uses the saved setup and never opens an API-key dialog. A persistent status strip identifies readiness or the exact missing step; Settings has a visible header button. Saved keys are shown as stored credentials with an explicit Change key action, rather than an empty password box. Save verifies a new model automatically; existing approvals are reused.
- Existing v1 vision approvals are accepted and migrated on save. Re-entering the identical key, changing output preferences/JSON mode, or returning to an already tested model preserves approval. An actual credential-store read failure is reported as such instead of being treated as a missing/deleted key.
- Projects have Delete actions in the workspace and editor, with confirmation. They move to a database-backed Trash with Restore. Assets, original presentations and exports are retained. Tests verified hiding/reopening/restoring without deleting files or affecting another project.
- The worker reuses one Chrome instance, renders up to four frames concurrently (bounded by CPU/RAM), uses JPEG quality 95 frame capture and the veryfast H.264 preset at the existing CRF 20. Rust now streams worker progress into the job panel, which also shows elapsed time.
- Same 15.616-second, 1080p/30 fixture: baseline 56.6525 seconds; optimized 33.5255 seconds (40.82% less render time). Output size 1,039,541 → 1,090,105 bytes (about 4.9% larger). Both used the same scene/audio/caption timeline. These are developer-machine runs with other development work present, not a guarantee for every video/hardware. JPEG capture/encoding are lossy; the extracted text frame was visually reviewed and the optimized file fully decoded.
- All 24 Rust tests passed with native checks explicitly enabled, including real MP4 export through the mock vision endpoint, live progress observed before worker exit, legacy/same-key/restart persistence, and Trash/restore. React build passed. Native credential tests require access outside the restricted execution sandbox; Windows error 5 inside it is now correctly surfaced rather than suppressed.
- The observed user job was cancelled at the rendering stage after 595 seconds. This update preserves its saved scripts and audio. Long videos and cloud/model latency still take time; no instant-generation claim is made.

Version 0.2 installer: `PPT2Vid Studio Setup.exe`, 303,666,637 bytes. SHA-256: `5F71A4C6B187EE2786E473DC868B5C1B389923EFB50840A090EBE17736631FD9`. The running minimized app could not be restarted by Windows automation because it reported active user input. The renderer resource was updated, and the 0.2 executable was staged for reopening; the new UI was not claimed as visually verified in that running process.

Older sections below describe earlier builds.

### Vision and persistent settings update

The current automatic workflow is **Import → Generate video**. Settings persist provider, endpoint, model, JSON mode, output folder, narration replacement and screenshot-upload consent. Keys remain in Credential Manager, with custom endpoint keys scoped separately. Generation is gated by a synthetic-image OCR probe and a configuration/key fingerprint. Each slide PNG is submitted, including slides without extracted text. The app assigns source IDs locally, eliminating the prior model-generated evidence-ID failure path.

- Provider presets: Vultr, OpenAI, Gemini, Fireworks, OpenRouter, Together and Anthropic, plus a custom bearer-authenticated OpenAI-compatible Chat Completions endpoint with image input.
- 20 regular Rust unit tests passed; 2 native/integration tests were explicitly included and passed. Payload coverage includes all eight formats; image-only narration parsing, local source IDs, path confinement, endpoint validation and persistence are covered.
- The localhost provider fixture decoded six digits from the actual PNG request, while a text-only fixture was rejected. Changing the saved model invalidated verification. Dummy test credentials were isolated and removed.
- The full native test removed extracted text, notes, object data and narration from all five fixture slides. It sent five distinct screenshots over real HTTP after the vision probe, used the saved settings gate, generated real Mini speech, and exported a verified MP4/SRT with no filename dialog. Passed in 82.69 seconds. Evidence: `artifacts/vision-video-smoke/report.json`.
- The first integration attempt exposed inherited nonblocking mode on the local test server's accepted Windows sockets; the fixture was corrected and rerun successfully. This was a test fixture failure.
- React/TypeScript production build passed; Clippy passed with `-D warnings` (environment hard-link fallback notices remain).
- These tests simulate provider inference. Live image analysis against each cloud provider still requires a configured account/model and is not claimed by this report.
- Independent media probe confirmed H.264/AAC, 1920×1080 at 30 FPS, 15.616 seconds; the file decoded completely and a frame was visually reviewed. The installed app was updated and its persistent Settings screen, stored-key detection and visible vision gate were checked with the saved user projects preserved.

- Current vision/settings installer: `PPT2Vid Studio Setup.exe`, 303613781 bytes. SHA-256: `86F051B05C9732CC24B3927763D643D55555514505A5BD66249F72BBDEAC4032`. Packaging completed successfully.

Earlier delivery sections below are historical.

### Automatic video / Vultr update

Added a toolbar **Generate video with AI** flow with Vultr Inference, OpenAI and Gemini support. One Rust job tests provider/model access, drafts the deck, generates local Mini speech and exports the MP4. Keys remain in Windows Credential Manager. Project backups precede narration replacement; manual scripts and completed AI drafts are preserved by default. Obsolete object stages/focus cues are cleared when scripts change.

- Public Vultr catalog checked against the live API: 13 text model IDs returned. The installed app's model picker also loaded all 13 successfully. Live paid narration/authentication still needs a user-entered Inference API key.
- Rust core: 15 unit tests passed, plus 1 explicitly run native workflow integration test. New coverage checks Vultr request/schema/auth construction, response truncation/refusal handling, all-slide drafting, incremental persistence/retry, manual protection/replacement, consent, empty text, invalid paths and cancellation.
- Clippy for core/all targets passed with `-D warnings`. React/TypeScript production build passed with the existing upstream bundle advisories.
- The full automatic workflow generated a real five-slide MP4 and SRT through native Mini speech and the production renderer; cloud narration alone was stubbed. MP4 passed the application's H.264/AAC/timing verification. Independent probe: 1920×1080, 30 FPS, H.264/AAC, 10.112 seconds. Full decode passed using explicit rawvideo/PCM codecs (the trimmed bundled FFmpeg omits the null format's default wrapped-avframe encoder). A frame was extracted for visual review. Evidence: `artifacts/auto-video-smoke/report.json`.
- The renderer test initially stalled inside the restricted execution sandbox. Its isolated process tree was stopped and the same test passed outside the sandbox in 40.23 seconds. This is an execution-environment limitation, not a successful sandbox test.
- Updated executable copied into the installed app directory after closing the saved app normally. Its 13-slide user project reopened intact. The new toolbar button and Vultr automatic settings dialog were visually checked.

Updated root installer: `PPT2Vid Studio Setup.exe`, 303,524,429 bytes. SHA-256: `2A1E20CA249B4887C1009847ED7D9946F7EA359F94EAE4360C0730BD9F436587`. Packaging completed successfully. The updated executable was verified in the existing installed resource layout; the original installer smoke results below are historical and were not repeated for this incremental package.

### Original offline beta delivery

- Installer: `PPT2Vid Studio Setup.exe`, 303,471,048 bytes (289.41 MiB).
- SHA-256: `DB35437A86F396E1A6462A3A7F4E9D7510F4F6196F6B54B58275E94F54AA5161`.
- Final executable: `target/shipping/release/ppt2vid-studio.exe`.
- Installed smoke location: `artifacts/installed-app/ppt2vid-studio.exe`.
- Installer exited 0. Installed app smoke exited 0.
- Installed app resources resolved inside `artifacts/installed-app/resources`, not the source checkout or global node_modules.

## Automated results

| Check | Observed result |
|---|---|
| Rust core unit tests | 10 passed: archive paths, relationships, malformed XML/archive rejection, token/frame timing, provider envelope/schema/evidence validation, persistent projects/job recovery, removal of future shapes |
| Five-slide extraction fixture | 1 passed: stable IDs, source order, text, notes, explicit group/chart fallback |
| Native speech suite | 5 passed including phoneme/token reference parity, actual Mini inference in two voices, invalid inputs, reused engine; cancellation-before-output assertion added and passed in the native integration check |
| Genuine reveal pixel test | 1 passed when explicitly including ignored tests: future nodes absent; final pixels exactly match original raster |
| Windows Credential Manager | 1 passed using a temporary dummy account; retrieved value matched, entry removed, absence confirmed; real provider entries untouched |
| Worker trust-boundary tests | 3 passed: valid timeline, rejection of remote/traversal assets, executable effects, broken timing and unknown fields |
| Rust Clippy | Passed with `-D warnings` for core/TTS and all targets. Environment still reports non-code incremental hard-link fallback warnings. |
| React/TypeScript production build | Passed. Vite reports a large-bundle advisory and the upstream Remotion `use client` directive advisory. |

## Real media evidence

### Mini feasibility benchmark

Jasper and Luna each synthesized exact 15/150/500-word fixtures. One engine was retained across all six requests. Cold load was 3.94 seconds; observed RTF ranged 0.416–0.793. Peak process working set reached 426.39 MiB. Runs overlapped the initial Tauri compilation and are not an isolated performance promise. Full numbers: [benchmarks](../benchmarks/tts_win11.md).

### PPTX and PDF feasibility

An original five-slide PPTX includes fonts, Unicode, speaker notes, a genuine grouped pair and a chart. Rust extracted all five slides in order with text/notes. LibreOffice produced a faithful PDF and five nonempty 1920-wide rasters; direct import of that PDF produced the same page count. Title and chart rasters were visually inspected. This is one representative fixture, not all compatibility families requested by the full blueprint.

### Complete offline vertical slice

`cargo run --release -p studio-core --bin offline-smoke --locked` completed successfully:

- Five PPTX slides imported and rasterized.
- Manual narration saved and synthesized locally with one warm Mini engine.
- One slide edited/regenerated; another slide's WAV hash stayed unchanged.
- 11 final sentence captions derived from 46.0083 seconds of measured speech.
- 1,381 output frames, 46.037-second container duration, within the 200 ms tolerance.
- H.264, yuv420p, 1920×1080, 30/1 FPS, AAC 48 kHz verified; full decode passed.
- SQLite reopen retained edited scripts and export history.
- Total observed test time: 320.62 seconds, including import, speech, regeneration and render.

Video: `artifacts/offline-smoke/five-slides.mp4`. SRT: `artifacts/offline-smoke/five-slides.srt`. Machine-readable evidence: [offline-pipeline.json](validation/offline-pipeline.json). Exported frames were visually inspected, including the middle process slide and its captions.

### True progressive workflow

`reveal-smoke` generated six independent clean states from a one-slide PPTX, with six source nodes and five connectors. It synthesized six local speech segments and exported a 450-frame, 15.019-second H.264/AAC MP4. Full decode passed. The first state visually contains only the clinician node; later nodes/connectors are physically absent. The final stage is pixel-identical to the original raster. Source SHA-256 stayed unchanged.

Video: `artifacts/reveal-smoke/six-node-reveal.mp4`. Evidence: [progressive-reveal.json](validation/progressive-reveal.json).

### Installed production-bundle smoke

The actual generated NSIS installer was installed into the workspace with `/S /NS`. The installed executable ran `--packaged-smoke` with PATH restricted to Windows/System32 and Windows. It used its private Node, Chromium, native speech and compositor files and generated a ten-second clip without globally resolving Node, Rust or Python. The result was H.264 yuv420p 1920×1080 30 FPS, AAC 48 kHz; full decode passed; duration 10.005 seconds. This test uses a separate smoke data directory.

Evidence: [installed-smoke.json](validation/installed-smoke.json). This proves the installed resource/process boundary on this development machine; it does not prove a clean VM has every VC/WebView prerequisite.

### Desktop interaction

The Windows app was opened and inspected through native Computer Use. The included PDF sample imported with five visible thumbnails and editable scripts. Generate-all started the real speech job; a desktop export completed. The installed final build reopened the saved sample. Its Remotion Player advanced from 0:00 through later slides with matching captions; a frame at 0:13 showed slide 2 and its narration caption. Playback was paused after the check. Sidebar/editor selection remains independent of the preview playhead.

## Milestone status and remaining gates

| Milestone | Status |
|---|---|
| M0 feasibility | Native Mini, five-slide rasterization, real installed-bundle ten-second render passed on this Windows machine; PDF adapter decision recorded |
| M1 foundation | Implemented and persistence-tested |
| M2 import | Five-slide PPTX/PDF path and honest fallback verified; broader deck families/font compatibility remain |
| M3 AI | Credential storage and typed adapters/validation implemented; live OpenAI/Gemini generation not tested without a user-entered key; full HTTP mock matrix/usage reporting remain |
| M4 speech/timing | Offline five-slide voice/cache/SRT route passed |
| M5 video | Offline MP4, installed smoke, shared preview playback passed at 1080p; 720p control exists but was not separately media-validated |
| M6 reliability | Cache preservation, reopen/recovery and initial cancellation covered; full kill/restart/cancel/resume acceptance matrix remains |
| M7 directing | Validated target-only focus direction implemented; live AI direction, terminal typewriter and counter/chart templates remain |
| M8 reveals | Six-node signature proof and pixel acceptance passed for supported simple objects; wider compatibility is experimental |
| M9 release | Installer test passed here. Fresh Windows VM, physical low-memory baseline, signing, complete privacy/security/license release review remain open |

The complete blueprint is not marked finished. This is a working development beta with real exported media and documented remaining release work.

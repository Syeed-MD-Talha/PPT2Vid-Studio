# Milestone Checklist — Presentation-to-Video Studio

- [ ] **M0 Feasibility:** Rust Mini ONNX works on Windows; PPTX rasterization verified; release-packaged Tauri/Remotion/FFmpeg exports 10-second MP4.
- [ ] **M1 Foundation:** Tauri + React + Rust workspace; project CRUD; SQLite migration; typed contracts; errors, logs, tests.
- [ ] **M2 Import:** PPTX/PDF import, slides/images/notes/geometry, preview thumbnails, warnings, file-safety checks.
- [ ] **M3 AI:** secure API keys; OpenAI/Gemini adapters; validated grounded scripts; editable segments; offline manual mode.
- [ ] **M4 TTS:** Rust KittenTTS Mini ONNX; model manager; voice preview; audio segment cache; exact duration and SRT.
- [ ] **M5 Video:** deterministic Remotion player/worker; flat-slide effects; measured timing; captions; 1080p MP4 export + ffprobe validation.
- [ ] **M6 Reliability:** edit/regenerate one segment; cancellation; recovery; caching; installer smoke test.
- [ ] **M7 Smart directing:** AI produces schema-validated choreography; only valid element refs and grounded facts.
- [ ] **M8 True reveals:** actual six-node workflow progressive reveal, no ghost objects; robust fallback.
- [ ] **M9 Release:** clean Windows install, no runtime tool prerequisites; privacy, model license, Remotion, FFmpeg compliance; benchmark and test report.

## Stop conditions

Do not claim a milestone completed if its exit gate in `IMPLEMENTATION_BLUEPRINT.md` is unmet. Especially do not claim object-level reveals if all objects are already visible in a flattened source image. For missing PPTX conversion tools, show an honest fallback instead of silently dropping pages. Test and report any compatibility problems on Windows, not just macOS/Linux.

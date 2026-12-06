# Start Here — AI Coding Agent Execution Prompt

Implement the repository described in `IMPLEMENTATION_BLUEPRINT.md`.

## Your first task

1. Read the entire blueprint, especially §§0, 4, 5, 6, 11 and 16.
2. Perform **Milestone 0** *before* building a full UI or introducing unrelated features:
   - Rust KittenTTS Mini 0.8 on Windows x64, end-to-end WAV output + measured benchmarks.
   - PPTX/PDF extraction/rendering and fidelity on a 5-slide test file.
   - Production-bundled Tauri + Remotion/Node + FFmpeg rendering of a 10-second 1080p clip.
3. Create `docs/DECISIONS.md` and record exact selected libraries, versions, distribution/licensing caveats, and why alternatives were rejected.
4. Deliver runnable proof of all three capabilities; if one fails, adapt only the affected boundary, record it, and retry.
5. Continue through Milestones 1–9, **one milestone at a time**. Do not implement the V1 AI object-reveal feature until the full MVP export passes.

## Tech constraints

- Windows 11 x64, Tauri 2, React, TypeScript, Rust, SQLite.
- KittenTTS Mini 0.8, ONNX Runtime via Rust; no Python in shipped runtime.
- OpenAI/Gemini BYOK; AI returns validated JSON, never executable code.
- Remotion worker + FFmpeg with an actual Windows installer packaging strategy.
- Local-first and offline manual-script export with no AI provider required.
- Separate flattened-slide animations from genuine object-level reveals.
- Key security and license auditing are release blockers.

## How to report after each milestone

```markdown
### Milestone N — Result
**Implementation:** list of changed modules/files and notable design decisions
**Run:** exact commands on Windows
**Tested:** tests run, pass/fail counts, demo file/media output, hardware baseline
**Known issues:** precise blockers and limitations
**Next:** narrow next milestone with checklist
```

**First acceptance target:** a clean Windows release build can load a five-slide deck, narrate manually entered slide scripts with local KittenTTS, show timed captions, and export valid 1920×1080 30fps MP4 without a Python, Node.js, or Rust installation on the end-user machine.

When creating repository files, use clear typed contracts and tests. Prefer a working narrow vertical slice over elaborate untested architecture. Do not claim completion without actually opening/validating the exported video.

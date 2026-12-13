# Generation and export performance review

2026-11-08. Initial investigation and subsequent 0.3.0 implementation.

## Implemented in 0.3.0

- Up to three concurrent slide-drafting requests, a shared HTTP connection pool and numeric Retry-After handling. One coordinator preserves completed drafts, manual work, ordering and cancellation behavior.
- A memory-aware pool of up to two speech workers with two inference threads each. Equal narration cache keys are deduplicated; unique temporary paths prevent write collisions. Valid cached speech does not load ONNX, and the extra model is released before export.
- Native FFmpeg rendering for ordinary slides with fade/no transition. Images are decoded and scaled once, then looped with libass captions, audio and the progress indicator. Advanced motion/reveals/focus use Remotion; native execution failures can fall back to Remotion. Remotion concurrency also considers free memory.
- A checksum-verified MP4 cache keyed by actual assets, timeline/captions, output settings and renderer revision. Repeated exports copy the verified video; altered/missing cache files cause a render.
- Script, speech and export timings appear in the completed-job notice. Per-job diagnostic JSON records cache use, worker counts and phase durations without source text or credentials.

The phases still run in sequence, with parallel tasks inside scripting and speech. Cross-phase pipelining and hardware encoding remain future opportunities. Native subtitle wrapping/box styling can vary slightly from the React preview.

On the same local 15.6-second 1080p/30 FPS timeline, native rendering took **6.7407 seconds** versus **31.3953 seconds** through Remotion (78.5% less rendering time). Both routes retained H.264/AAC; the native output has 468 frames and passed full decode. A six-node progressive fixture successfully used the Remotion fallback and passed full decode. The unchanged export integration copied the same verified bytes in approximately 0.34 seconds in an observed run. These short-fixture results are not a guarantee for a full 13-slide deck.

Validation: all 37 backend tests, including native models, local mock-provider transport, real MP4 export, cache reuse, partial failures, worker limits and no-model cached speech, passed. Five JavaScript tests, the React production build and Clippy passed. New code introduced no additional Rust/npm package versions; the native encoder and its actual license are included in resources.

## Findings before implementation

- Automatic generation runs three sequential phases: draft all slides, synthesize all narration, render the video.
- Drafting makes one blocking provider request at a time. Independent slides do not currently overlap their network waits.
- Speech holds one reusable Mini ONNX session and processes clips serially. The session uses two intra-operation threads and one inter-operation thread. Parallel operators inside one inference do not mean parallel narration clips.
- Two saved 13-slide projects contain 61 and 66 clips, totaling 447.21 and 513.97 seconds of speech. At 30 FPS, approximately 13,400–15,400 frames must be produced. Slide count alone is a poor predictor of processing time.
- The inspected projects use fade transitions. The renderer nevertheless captures each video frame through Chromium, including long periods showing the same slide and caption.
- Remotion already uses adaptive frame concurrency up to four and the veryfast H.264 preset. An existing 15.616-second fixture improved from 56.65 to 33.53 seconds after those changes. That comparison does not establish the speed of a complete user presentation.
- Scripts and speech already have caches. Export has no content-based result cache: another export compiles and renders again. Generate video already includes an MP4 export; a later manual export repeats rendering.
- Existing job records store total elapsed time and latest stage, not accumulated duration for each stage. They cannot reliably split a historical 20-minute run into provider, speech and rendering time.
- At inspection, the OS reported 16 available logical processors, approximately 19 GiB total RAM and 2 GiB free RAM. This is a momentary measurement. Worker limits must consider available memory, not only installed memory.

## Recommended order

1. Record stage wall times, AI retry counts, generated versus cached clips, audio duration, render throughput and chosen concurrency. Keep credentials and presentation content out of performance logs.
2. Cache completed exports by a fingerprint of slide assets, narration audio hashes, timing, captions, effects, output settings and renderer version. Saving an unchanged export to another destination should copy a verified existing MP4. Invalidate for every relevant edit and for missing or altered output files.
3. Use a small bounded pool for independent AI requests, initially two or three. Reuse an HTTP client, respect provider limits, back off on throttling and preserve each completed draft. Persist results through one coordinator; preserve slide order and existing edits.
4. Tune speech using measured throughput. Compare one session with different thread counts against two independent sessions. Deduplicate equal audio cache keys, use unique temporary paths, preserve cancellation and measured subtitle timing, and serialize project writes. Cap workers according to available memory. Do not hold the phonemizer's global FFI lock during ONNX inference.
5. Overlap drafting later slides with speech for earlier completed slides. Bound the queues and share the CPU/RAM budget with rendering rather than running every stage at its maximum concurrency.
6. Add a native FFmpeg rendering path for flat slides, captions and supported transitions, with Remotion retained for complex animation. Avoid browser capture for thousands of unchanged frames. The bundled trimmed FFmpeg currently lacks fade, zoompan, overlay and subtitle/drawtext filters, so this requires a suitable packaged build or equivalent precomposition. Preserve 1080p/30 FPS, caption appearance, narration alignment, cancellation and verification.
7. Add hardware H.264 encoding only after runtime capability checks and a CPU fallback. Hardware encoding accelerates encoding, but does not remove Chromium frame capture or hosted provider latency.

## Acceptance for production changes

Compare the same presentation, script, voice and output settings before and after changes. Measure cold generation separately from cached repeat exports. Verify slide order, complete and intelligible audio, caption timing, transitions, duration, codecs and full MP4 decode. Record peak memory alongside wall time. Do not present speed targets as measured results.

## Local speech probe

`cargo build --release -p studio-core --bin tts_throughput --offline --locked`

Run `target/release/tts_throughput.exe <workers> <threads-per-worker>` from the repository root. It synthesizes eight fixed synthetic sentences using Jasper at speed 1.0, validates WAV sample rate and sample counts, and writes its recordings and JSON report under `artifacts/performance/tts-<workers>x<threads>`. Each configuration should run in a fresh process; the probe does not read user projects or provider credentials. Loading time is reported separately from generation time. Repeat configurations to assess machine-load variance; this is a short throughput probe, not a quality or long-form acceptance test.

### Measured results

All configurations produced eight valid 24 kHz mono WAVs totaling 47.583 seconds. Generation times include saving the WAVs but exclude model initialization. These are observed measurements under normal development-machine load, not isolated performance guarantees.

| Workers | Inference threads per worker | First generation seconds | Repeat seconds |
|---|---:|---:|---:|
| 1 | 1 | 42.26 | — |
| 1 | 2 (previous application setting) | 32.63 | 24.31 |
| 1 | 4 | 19.44 | — |
| 1 | 8 | 19.79 | — |
| 2 | 2 | 15.40 | 15.42 |

Two workers with two threads each reduced generation time by 52.8% in the first comparison and 36.6% in the repeated comparison. Two model initializations took about 5.3 seconds in the first run versus 2.7 seconds for one. The variation in the baseline is a reason to avoid promising a fixed speedup for a complete presentation. Peak memory, narration listening quality and full application integration still require validation before shipping parallel synthesis. More threads in one session were not uniformly better: eight was slightly slower than four in this sample.

Raw summary: `artifacts/performance/tts-comparison.json`. First and repeated reports are retained separately for the baseline and two-worker configurations. The standalone probe compiled in release mode and all seven configuration runs completed successfully. These initial diagnostic runs preceded the 0.3.0 application implementation described above.

## Primary references

- [ONNX Runtime threading](https://onnxruntime.ai/docs/performance/tune-performance/threading.html): operator/session threading controls and thread-pool contention.
- [Remotion performance](https://www.remotion.dev/docs/performance): benchmark concurrency rather than assuming higher values improve throughput.

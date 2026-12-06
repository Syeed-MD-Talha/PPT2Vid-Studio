# Import → Generate video

## Set up once

In version 0.3.1 the bottom-left **gear** is the single Settings entry point. **AI provider** contains API/model and output-folder setup; **Voice & video** contains the voice, speed, resolution and caption defaults; **Local resources** contains model/converter status and converter selection. Saving voice/video choices from an open project applies them there and to new-project defaults. Existing projects retain their saved choices until explicitly updated.

Open **Studio settings** using the left-rail gear. Choose Vultr Inference, OpenAI, Gemini, Fireworks AI, OpenRouter, Together AI, Anthropic, or an **OpenAI-compatible provider**. Set the key, vision model and API base URL (custom endpoints). Keys remain in Windows Credential Manager; custom endpoints use separate key slots. Remote endpoints require HTTPS; localhost HTTP is supported.

**Load models** uses the provider catalog. Models declared text-only are excluded. Unknown capabilities must pass the image test. Private catalogs can use a key entered in the form before saving it. If a provider has no compatible model-list route, enter the model ID manually.

**Save settings** sends a synthetic PNG containing six random digits. The expected answer is not included as text. The model must read the image correctly before automatic generation is enabled. This test incurs provider API usage but does not upload a user slide. It checks image input, not factual accuracy on every slide. Vultr models declared without native image input are excluded.

Allow slide screenshots, text, notes and narration to be sent to this provider. This choice is saved. Changing a provider/custom endpoint clears consent in the form. A new endpoint/model/key needs a vision test on Save. Re-saving the same key, changing output preferences, or returning to an already verified setup does not repeat the test. Generate never opens Settings automatically; its status strip shows any missing setup step.

Settings and the verified configuration fingerprint are stored in `%LOCALAPPDATA%\studio.ppt2vid.desktop\ai-settings.json`, with no API key. Optional per-provider form preferences in WebView storage also contain no keys.

## Generate

Import a PPTX or PDF and click **Generate video**. The app reads extracted text/notes first and attaches a screenshot only for pictures, charts, diagrams, unreadable text or uncertain content. It then validates narration, assigns source IDs locally, creates local KittenTTS Mini speech, compiles captions and renders a verified MP4. Local slide images are retained for video rendering even when no image is sent to the AI.

Image-only slides are supported. Narration does not depend on text extraction. Screenshots must be PNGs inside the project, under 12 MB and at most 4096 pixels per side. No Python is used.

Results are saved automatically with unique filenames in the project's `exports` folder, or the output folder chosen in Settings. **Video folder** opens the result location. Manual export remains available for choosing a filename/resolution explicitly.

Completed vision drafts and audio are saved incrementally and reused on retry. Earlier text-only AI drafts are regenerated through vision. Manual scripts are preserved unless **Regenerate existing narration each time** is enabled in advanced settings. A project backup is saved in `history/before-ai-<job-id>.json`; updated narration clears obsolete object states and focus cues.

Cancellation can wait for a provider request to return, up to its 120-second timeout. Provider errors stop the pipeline and preserve completed work. Strict schema, JSON and prompt-only modes are supported. Endpoints rejecting JSON formatting are retried without that parameter; local output validation remains enforced.

## Validation and limits

Provider payload formats have local tests. An HTTP mock decodes the synthetic image to exercise vision verification, rejects a text-only implementation, and checks that configuration changes invalidate approval. The native workflow test clears extracted text/notes from five fixture slides, sends five distinct screenshots over HTTP, then produces real local speech, captions and MP4. Model inference is simulated; this is not live paid validation against every provider.

Official protocol references: [OpenAI vision](https://developers.openai.com/api/docs/guides/images-vision), [Fireworks vision](https://docs.fireworks.ai/guides/querying-vision-language-models), [Vultr media](https://api.vultrinference.com/docs/concepts/documents), [Gemini images](https://ai.google.dev/gemini-api/docs/image-understanding), [Anthropic vision](https://platform.claude.com/docs/en/build-with-claude/vision).

## Project deletion

Use **Delete project** on a workspace card or in the editor, then **Move to Trash**. The workspace **Trash** button lists deleted projects with Restore. This hides the project without erasing its assets or external files; Trash does not currently free disk space.

## Rendering speed

Version 0.3.0 processes up to three independent AI requests and up to two speech recordings concurrently. Speech workers each use two ONNX inference threads; systems with fewer CPU resources or insufficient free memory use one worker. Identical sentences share recordings, and cached recordings do not require loading the model. One warm model is retained; the additional session is released before video rendering.

Ordinary slides with fade/no transition render directly through a private full FFmpeg build. Slide images are decoded/scaled once and looped as frames, with captions, narration and the progress indicator composed natively. Pan/zoom, focus outlines and progressive object states use Remotion. A native tool failure falls back to Remotion unless cancelled. Native captions use libass text boxes; line wrapping and box corners may differ slightly from the React preview.

An unchanged export reuses a verified, checksum-checked MP4. The fingerprint includes timeline data, image/audio bytes, captions, motion settings, resolution and renderer version. Changes invalidate the cached video. Generate video already creates an MP4; choosing another destination afterward copies the verified result rather than rendering again.

The same 15.6-second 1080p/30 FPS fixture took 6.74 seconds with native rendering versus 31.40 seconds through Remotion in a local comparison. This is a short developer-machine observation, not an end-to-end promise for a 13-slide deck. Live percentages and elapsed time remain visible; completed-job notices show script, voiceover and export times. More detailed metadata is saved in the project's performance/<job-id>.json, without scripts or credentials.

The phases still proceed through scripting, speech and export in order; independent tasks within the first two phases run in parallel. Actual duration depends on audio length, machine resources, provider latency and rate limits.

## Slide count and speech progress

A 13-slide presentation remains 13 slides. Each slide's script can contain multiple spoken sentences, which are synthesized as separate cached audio clips for timing and captions. A total such as 66 therefore referred to speech clips, not extra slides. Version 0.2.1 reports **Slide N of 13** while generating voiceover. Scripts become visible during generation; stale ready notices are cleared at job start.

PPTX visual detection includes inherited layout/master pictures. PDF detection treats image draws, complex paths and uncertain page content conservatively as visual. Image-only pages always keep screenshot analysis. Existing projects are classified from their copied source without re-importing or discarding saved audio.

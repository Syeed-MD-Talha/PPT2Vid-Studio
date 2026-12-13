<div align="center">

<img src="src-tauri/icons/128x128.png" alt="PPT2Vid Studio logo" width="96" height="96">

# PPT2Vid Studio

### Give your slides a voice.

**Turn a PowerPoint or PDF into a narrated MP4 video, right on your Windows PC.**
The script can be written by a built-in offline AI model, with no account and no API key, or by your own cloud AI key.

<br>

[![Download for Windows](https://img.shields.io/badge/%E2%AC%87%20Download-Windows%20installer-2ea44f?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/releases/latest/download/PPT2Vid-Studio-Setup.exe)

![Version](https://img.shields.io/badge/version-0.4.0%20beta-c1ed95?labelColor=171b1d)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20(64--bit)-0078D4?logo=windows&logoColor=white)
![Offline](https://img.shields.io/badge/works-offline-2ea44f)
![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)

<br>

<img src="docs/screenshots/home.png" alt="PPT2Vid Studio home screen" width="900">

</div>

---

## ✨ What it does

1. **Import** a `.pptx` or `.pdf` (up to 50 slides).
2. **Generate video.** The app reads every slide's text and speaker notes, looks at the slide picture when it has to (charts, diagrams, image-only slides), writes a narration script, and speaks it with an offline voice.
3. **Share.** You get a 1080p or 720p MP4 with optional captions, plus an `.srt` subtitle file.

Everything after the script, which means the voice, the timing and the video rendering, always runs on your own computer.

## 📸 Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/settings-local.png" alt="Settings: On this PC"><br><sub><b>Choose where scripts are written.</b> On this PC is free and private. No key needed.</sub></td>
    <td width="50%"><img src="docs/screenshots/settings-cloud.png" alt="Settings: Cloud AI provider"><br><sub><b>…or use your own cloud AI key</b> for the fastest scripts.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/generating.png" alt="Generating a video"><br><sub><b>One click: Generate video.</b> Read slides → write scripts → voiceover → MP4.</sub></td>
    <td width="50%"><img src="docs/screenshots/editor.png" alt="Editor with narration"><br><sub><b>Edit anything.</b> Each sentence becomes a timed voice segment. Here the built-in model read the chart's values.</sub></td>
  </tr>
</table>

## 🧠 Two ways to write the script

| | 🖥️ **On this PC** | ☁️ **Cloud AI provider** |
|---|---|---|
| **Cost** | Free | Your provider's API charges |
| **Setup** | One 2.7 GB model download, then no key and no account | Paste your API key |
| **Privacy** | Slides never leave your computer | Slide text and screenshots are sent to the provider you choose, only after you allow it |
| **Speed** | Slower: slides with speaker notes are instant, other slides take roughly 15 seconds to 3 minutes each on a laptop CPU | Seconds per slide |
| **Quality** | Accurate at reading text and chart values; simpler wording | Best |
| **Model** | [Qwen3.5 2B](https://huggingface.co/Qwen/Qwen3.5-2B) (Apache-2.0) running in a bundled [llama.cpp](https://github.com/ggml-org/llama.cpp) engine | OpenAI, Gemini, Anthropic, OpenRouter, Together, Fireworks, Vultr, or any OpenAI-compatible endpoint |

**How the script is built** (both modes):

- 📝 **Speaker notes win.** Notes that cover a slide are used as the script, in your own words.
- 🧭 **Slides know their place in the talk.** The model gets the deck outline and where the slide sits: the first slide greets and introduces the talk, middle slides introduce their own topic and never greet or say goodbye, and the last slide wraps up with one thank-you.
- 🔍 **It reads the picture only when needed.** Slides with real text are written from the text; charts, diagrams and image-only slides are sent as an image.
- ✋ **You stay in control.** Every sentence is editable, and your manual edits are kept unless you choose to regenerate the narration.

## 🚀 Getting started

### 1. Install

[**Download `PPT2Vid-Studio-Setup.exe`**](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/releases/latest/download/PPT2Vid-Studio-Setup.exe) (about 392 MB) and run it.

> The installer is not code-signed yet, so Windows SmartScreen may warn you. Click **More info → Run anyway**.
> To verify the download, run `Get-FileHash .\PPT2Vid-Studio-Setup.exe` in PowerShell. The SHA-256 should be:
> `83DDEF31F6D69FF56ABD3F235B3D8CD059C0734760D06678D9F7E1343F881939`

### 2. Choose how scripts are written

Open **Settings** (the gear at the bottom left):

- **On this PC:** click **Download the model** (about 2.7 GB, once, resumable and checksum-verified), then **Save settings**.
- **Cloud AI provider:** pick a provider, paste your API key, choose a vision-capable model, and click **Save settings**. The app tests the model on a generated image before it lets you generate.

### 3. Import and generate

1. Click **Start with your presentation** and pick a `.pptx` or `.pdf`.
2. Click **Generate video**.
3. Click **Video folder** to open your finished MP4.

> **About `.pptx` files:** PowerPoint slides are rendered with [LibreOffice](https://www.libreoffice.org/). You don't have to install it yourself: the first time you import a `.pptx`, click **Download PowerPoint converter** on the import screen (a one-time, checksum-verified download of about 373 MB, kept inside the app, no admin rights needed). If you already have LibreOffice installed, the app uses it. PDFs need no converter at all, so you can also export from PowerPoint with **File → Save As → PDF** and import the PDF.

### Requirements

- Windows 10 or 11, 64-bit
- About 4 GB of free disk space, plus about 1.5 GB if you download the PowerPoint converter (and more for your projects and videos)
- 8 GB of RAM recommended. The built-in model uses roughly 3 to 4 GB while it is running.
- An internet connection only for the one-time downloads (AI model, PowerPoint converter) or if you use a cloud provider

## 🔒 Privacy

- Projects, voice and rendering stay on your PC, under `%LOCALAPPDATA%\studio.ppt2vid.desktop`. Your original presentation is copied, never modified.
- API keys are stored in **Windows Credential Manager**, not in a file.
- In cloud mode, slide content is sent to your provider **only after you allow it in Settings**.
- There is no telemetry or analytics code. The only network connections are to the AI provider you choose, to Hugging Face for the one-time model download, and to The Document Foundation for the optional one-time PowerPoint converter download.

## 🎬 Features

- Import PPTX or PDF, with text and speaker notes extracted first
- Built-in offline vision model, or bring your own provider
- Offline text-to-speech with [KittenTTS Mini 0.8](https://huggingface.co/KittenML/kitten-tts-mini-0.8); choose a voice and speed
- Unchanged audio is cached, so edits regenerate only what changed
- Per-slide narration editor with a measured, seekable timeline and preview
- Progressive object reveals for supported PPTX slides (**Visuals → Progressive objects**)
- Export **1080p or 720p**, 30 FPS, H.264 + AAC, with optional burned-in captions and SRT
- Fast direct rendering with a bundled FFmpeg, and [Remotion](https://www.remotion.dev/) for advanced animation
- Cancel at any time; completed slides are saved and a retry continues where it stopped

## 🛠️ How it works

```mermaid
flowchart LR
    A["PPTX / PDF"] --> B["Import<br/>text · notes · slide images"]
    B --> C{"Script writer"}
    C -->|On this PC| D["Qwen3.5 2B<br/>(llama.cpp)"]
    C -->|Cloud| E["Your AI provider"]
    D --> F["Narration script"]
    E --> F
    F --> G["KittenTTS<br/>offline voice"]
    G --> H["Remotion + FFmpeg<br/>render"]
    H --> I["MP4 + SRT"]
```

A **React** editor talks to a **Rust** core through narrow **Tauri** commands. The Rust core owns importing, script generation, speech and project storage. A private **Node + Remotion** worker renders the video. Node, Chrome, Poppler, FFmpeg and llama.cpp are packaged inside the installer, so users don't install anything else. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/AUTOMATIC_VIDEO.md](docs/AUTOMATIC_VIDEO.md).

## 🧰 Build from source

You need Rust (stable), the MSVC C++ Build Tools, Node 24 LTS and WebView2, plus a full FFmpeg build (with libass and libx264) and Poppler on your `PATH`. LibreOffice is optional.

```powershell
git clone https://github.com/Syeed-MD-Talha/PPT2Vid-Studio.git
cd PPT2Vid-Studio

npm.cmd ci
.\scripts\fetch-model.ps1          # KittenTTS voice model
# also stage onnxruntime.dll and espeak-ng in resources\models\mini (see docs\DEV_SETUP_WINDOWS.md)
npm.cmd run worker:bundle
npm.cmd run prepare:runtime        # Node, FFmpeg, Poppler, Chrome Headless Shell, llama.cpp

npm.cmd run tauri -- dev           # run the app
npm.cmd run desktop:build          # build the installer
```

Run the tests with `cargo test -p studio-core` and `npm.cmd test`. Full details are in [docs/DEV_SETUP_WINDOWS.md](docs/DEV_SETUP_WINDOWS.md).

## 📁 Project layout

```
crates/studio-core   Rust core: import, scripts, speech, storage, local AI engine
crates/kitten-tts    Rust port of the KittenTTS inference pipeline
src-tauri            Tauri desktop shell
src                  React + TypeScript editor
video-worker         Remotion composition and renderer
scripts              Setup scripts (model, runtime, llama.cpp, converter)
resources            Bundled runtime assets and third-party notices
docs                 Architecture, setup and design notes
```

## 🙏 Credits

PPT2Vid Studio is built on wonderful open-source projects: [Tauri](https://tauri.app/), [React](https://react.dev/), [Remotion](https://www.remotion.dev/), [FFmpeg](https://ffmpeg.org/), [llama.cpp](https://github.com/ggml-org/llama.cpp), [Qwen](https://github.com/QwenLM), [KittenTTS](https://github.com/KittenML/KittenTTS), [ONNX Runtime](https://onnxruntime.ai/), [eSpeak NG](https://github.com/espeak-ng/espeak-ng), [Poppler](https://poppler.freedesktop.org/) and [LibreOffice](https://www.libreoffice.org/). Their licences and notices are listed in [LICENSES-THIRD-PARTY.md](LICENSES-THIRD-PARTY.md) and `resources/notices`.

## 📌 Status

This is a **beta (v0.4.0)**. Please review generated narration before sharing a video, especially numbers read from charts and images. Bug reports and ideas are welcome in [Issues](https://github.com/Syeed-MD-Talha/PPT2Vid-Studio/issues).

---

<div align="center">

Made by [**Syeed-MD-Talha**](https://github.com/Syeed-MD-Talha)

</div>

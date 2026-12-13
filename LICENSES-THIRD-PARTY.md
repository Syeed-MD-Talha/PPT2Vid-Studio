# Third-party dependency inventory

This is a development build. Attribution inventory does not constitute a completed distribution or commercial-use audit. The release checklist remains authoritative.

| Component | Selected version/source | Conditions / inventory |
|---|---|---|
| KittenTTS Mini | 0.8, pinned Hugging Face revision c02725660cea441db4c383af69f1f26f5cd00947 | Upstream KittenML Apache-2.0; retain model and code attribution. Do not substitute KittenTTS 2. |
| Rust Kitten port | Adapted from the author's rust_kitten_tts project | Source retained under crates/kitten-tts. |
| llama.cpp | Release b13171, Windows x64 CPU build, SHA-256 pinned in scripts/fetch-llama.ps1 and bundled in resources/runtime/llama | MIT. Licence text: resources/notices/native/llama-cpp-LICENSE.txt. Runs as a private local server (127.0.0.1) for the built-in vision model. |
| Qwen3.5 2B | unsloth/Qwen3.5-2B-GGUF at a pinned revision (Q8_0 model + F16 image projector, SHA-256 verified) | Apache-2.0. Licence text: resources/notices/native/qwen3.5-LICENSE.txt. Not bundled: downloaded by the user inside the app, on demand. |
| ONNX Runtime | Local Windows x64 dynamic runtime copied from validated source | MIT and third-party notices in resources/models/mini/notices. |
| eSpeak NG | Local Windows x64 build and matching data | GPL-3.0-or-later. Source: https://github.com/espeak-ng/espeak-ng . Shipping DLL/data has distribution obligations. |
| Remotion | 4.0.541 | Remotion license/eligibility and automation terms: https://www.remotion.dev/docs/license/pricing . npm notices are inventoried by collect-notices.mjs. |
| FFmpeg/compositor | Remotion Windows compositor package 4.0.541; FFmpeg n7.1 | Build enables GPL and additional codecs. Record actual configuration and review source/distribution obligations. The compositor's encoder and probe are reused to avoid shipping two redundant large binaries. |
| Native FFmpeg (`flat-ffmpeg.exe`) | gyan.dev full build 8.1.1 (the build the installer was made with; libass and libx264 required), SHA-256 in resources/runtime/flat-ffmpeg.json | GPL-3.0 build. Licence text: resources/notices/native/ffmpeg-native-LICENSE.txt. Source: https://ffmpeg.org/ and https://www.gyan.dev/ffmpeg/builds/ . |
| Node | 24.20.0, copied private runtime | Node license/third-party notices required. https://github.com/nodejs/node/blob/v24.20.0/LICENSE |
| Chrome Headless Shell | 158.0.8127.2 pinned by Remotion | Chromium and third-party notices; copied with runtime files. Source: https://chromium.googlesource.com/chromium/src/ |
| Poppler | Existing bundled Windows PDF tools and DLLs | GPL; source/distribution review required. https://poppler.freedesktop.org/ |
| LibreOffice | 26.2.7.3, official signed MSI from The Document Foundation, pinned by SHA-256 in crates/studio-core/src/converter_download.rs | Not bundled in the installer. Downloaded on demand by the app (one click, no admin rights) and unpacked into the app's own data folder, or an existing installation is used. LibreOffice is licensed under the MPL 2.0 and other open-source licences: https://www.libreoffice.org/about-us/licenses/ . It is only run as a separate converter process. |
| pdf-extract / lopdf | 0.12.1 / lockfile version | Native Rust PDF text extraction; Cargo package licenses apply. |
| Tauri / React / Rust crates | Exact versions in package-lock.json and Cargo.lock | Preserve their package license/notice files. Full cargo-license inventory is a release gate. |

Original generated fixtures in tests/fixtures contain only project-authored sample content. User slides, fonts, notes and media remain the user's responsibility and are not included as redistributable application assets.

No release is represented as commercially cleared. Before public distribution, finish docs/RELEASE_CHECKLIST.md, provide required notices and corresponding source access/offers, and verify company-specific Remotion terms.

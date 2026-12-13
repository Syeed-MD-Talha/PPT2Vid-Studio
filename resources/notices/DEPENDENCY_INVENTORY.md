# Third-party dependency inventory

This is a development build. Attribution inventory does not constitute a completed distribution or commercial-use audit. The release checklist remains authoritative.

| Component | Selected version/source | Conditions / inventory |
|---|---|---|
| KittenTTS Mini | 0.8, pinned Hugging Face revision c02725660cea441db4c383af69f1f26f5cd00947 | Upstream KittenML Apache-2.0; retain model and code attribution. Do not substitute KittenTTS 2. |
| Rust Kitten port | Adapted from the user's sibling rust_kitten_tts project | Source retained under crates/kitten-tts; original project unchanged. |
| ONNX Runtime | Local Windows x64 dynamic runtime copied from validated source | MIT and third-party notices in resources/models/mini/notices. |
| eSpeak NG | Local Windows x64 build and matching data | GPL-3.0-or-later. Source: https://github.com/espeak-ng/espeak-ng . Shipping DLL/data has distribution obligations. |
| Remotion | 4.0.541 | Remotion license/eligibility and automation terms: https://www.remotion.dev/docs/license/pricing . npm notices are inventoried by collect-notices.mjs. |
| FFmpeg/compositor | Remotion Windows compositor package 4.0.541; FFmpeg n7.1 | Build enables GPL and additional codecs. Record actual configuration and review source/distribution obligations. The compositor's encoder and probe are reused to avoid shipping two redundant large binaries. |
| Native slide FFmpeg | Gyan full build 8.1.1; SHA-256 in resources/runtime/flat-ffmpeg.json | Separate bundled encoder for native image-loop, fades, libass captions and H.264/AAC. GPL/version3-enabled configuration; actual upstream LICENSE retained as native/ffmpeg-native-LICENSE.txt. Source/build information: https://www.gyan.dev/ffmpeg/builds/ . No separate full ffprobe is shipped. |
| Node | 24.20.0, copied private runtime | Node license/third-party notices required. https://github.com/nodejs/node/blob/v24.20.0/LICENSE |
| Chrome Headless Shell | 158.0.8127.2 pinned by Remotion | Chromium and third-party notices; copied with runtime files. Source: https://chromium.googlesource.com/chromium/src/ |
| Poppler | Existing bundled Windows PDF tools and DLLs | GPL; source/distribution review required. https://poppler.freedesktop.org/ |
| LibreOffice | 26.2.7.3 project-local optional converter | Not bundled. Users may use an installed copy; local feasibility extraction is under ignored vendor/. https://www.libreoffice.org/about-us/licenses/ |
| pdf-extract / lopdf | 0.12.1 / lockfile version | Native Rust PDF text extraction; Cargo package licenses apply. |
| Tauri / React / Rust crates | Exact versions in package-lock.json and Cargo.lock | Preserve their package license/notice files. Full cargo-license inventory is a release gate. |

Original generated fixtures in tests/fixtures contain only project-authored sample content. User slides, fonts, notes and media remain the user's responsibility and are not included as redistributable application assets.

No release is represented as commercially cleared. Before public distribution, finish docs/RELEASE_CHECKLIST.md, provide required notices and corresponding source access/offers, and verify company-specific Remotion terms.

# Windows development setup

Requirements for development only: Rust 1.94 or compatible stable, MSVC C++ Build Tools, Node 24 LTS, WebView2, FFmpeg and Poppler. Optional LibreOffice for PPTX fidelity conversion. None of Node, Rust or Python should be needed by the installed user build.

Run in this repository using PowerShell:

```powershell
npm.cmd ci
.\scripts\fetch-model.ps1
node scripts/create-fixture.mjs
# Optional project-local extraction, no global Office installation:
.\scripts\fetch-converter.ps1
npm.cmd run worker:bundle
npm.cmd run prepare:runtime
cargo test -p studio-core
cargo test -p rust-kitten-tts -- --include-ignored
npm.cmd test
cargo run --release -p studio-core --bin feasibility -- tts
cargo run --release -p studio-core --bin feasibility -- import
# Copy the first successfully rasterized image for the installed feasibility test:
New-Item -ItemType Directory resources\demo -Force
Copy-Item artifacts\m0\slides\page-1.png resources\demo\slide.png
cargo run --release -p studio-core --bin feasibility -- render
.\scripts\validate-video.ps1 -Path artifacts\m0\ten-seconds.mp4 -ExpectedSeconds 10
npm.cmd run build
npm.cmd run tauri -- build
```

`npm.cmd run prepare:runtime` also stages the built-in local vision engine by running `scripts/fetch-llama.ps1` (pinned llama.cpp b13171 CPU build, SHA-256 verified, into `resources/runtime/llama`). The Qwen3.5 2B model itself is not bundled; the app downloads it on first use.

The native ONNX Runtime and eSpeak NG files must also be staged in `resources/models/mini` (next to the Mini model that `fetch-model.ps1` downloads). `onnxruntime.dll` and `onnxruntime_providers_shared.dll` come from the `onnxruntime` Python wheel (`pip download onnxruntime --no-deps --only-binary=:all: --platform win_amd64`, then unzip the wheel and take both files from `onnxruntime/capi/`). `espeak-ng.dll` and the `espeak-ng-data` folder come from the `espeakng-loader` wheel (same way, from the `espeakng_loader/` folder). Setup is not yet a self-contained dependency downloader. The installed end-user build already includes these assets.

To run the app against a throwaway data folder (for tests or screenshots), set `PPT2VID_DATA_DIR` to an empty folder before `npm.cmd run tauri -- dev`. Projects, settings and downloaded models then live there instead of in `%LOCALAPPDATA%\studio.ppt2vid.desktop`.

Resources include a private Node executable, fixed JS worker, prebuilt composition, compositor native binaries, pinned Chrome Headless Shell, PDF tools and Mini assets. The optional LibreOffice test extraction is not bundled. Installed applications use a LibreOffice they downloaded themselves (the **Download PowerPoint converter** button, which unpacks the pinned official MSI into `%LOCALAPPDATA%\studio.ppt2vid.desktop\converter`), then a system LibreOffice, and otherwise ask for PDF input. Diagnostics can select a nonstandard soffice.exe. For development, `scripts/fetch-converter.ps1` extracts LibreOffice into the git-ignored `vendor/libreoffice` folder, which is detected automatically. Do not distribute a development bundle before the release checklist and dependency notices are complete.

The installer is produced at `target/release/bundle/nsis/` (or under `target/shipping/` when `CARGO_TARGET_DIR` is set). Installed smoke mode (`--packaged-smoke`) uses a separate `smoke-test` app-data directory, so normal project data is not changed by the smoke render.

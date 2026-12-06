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

The native ONNX Runtime and eSpeak files must be staged in resources/models/mini. In this workspace they were copied from the previously validated sibling Nano engine. A separate development machine must supply Windows x64 ONNX Runtime and eSpeak NG plus matching data, as explained in that engine's third-party notices. Setup is not yet a self-contained public dependency downloader. The installed end-user build already includes these assets.

Resources include a private Node executable, fixed JS worker, prebuilt composition, compositor native binaries, pinned Chrome Headless Shell, PDF tools and Mini assets. The optional LibreOffice test extraction is not bundled. Installed applications detect a system LibreOffice path and otherwise ask for PDF input. Diagnostics can select a nonstandard soffice.exe. On this machine the tested converter is `C:\==Projects==\PPT2Vid Studio\vendor\libreoffice\program\soffice.exe`. Do not distribute a development bundle before the release checklist and dependency notices are complete.

The final delivery installer is copied to `PPT2Vid Studio Setup.exe`. The test-installed app is `artifacts/installed-app/ppt2vid-studio.exe`. Its installed smoke mode uses a separate `smoke-test` app-data directory, so normal project data is not changed by the smoke render.

# Third-party components

This project reimplements the Kitten 0.8 inference pipeline in Rust. Its model
vocabulary, voice aliases, per-voice speed priors, style selection and decoder
padding convention follow the KittenML reference implementation.

- KittenML code and Nano 0.8 model: https://github.com/KittenML/KittenTTS and
  https://huggingface.co/KittenML/kitten-tts-nano-0.8-fp32 (Apache-2.0; retain
  upstream license and attribution with redistributed copies).
- ONNX Runtime: https://github.com/microsoft/onnxruntime (MIT plus bundled
  third-party notices). `setup.ps1` copies available notices from the installed
  runtime into `assets/notices/`.
- eSpeak NG: https://github.com/espeak-ng/espeak-ng (GPL-3.0-or-later). It is
  dynamically loaded to produce phonemes. Its redistribution terms apply to
  shipped binaries and data; a Rust implementation does not remove them.
- Rust dependencies have their own licenses, recorded by their Cargo packages.

The local setup copies already-installed development assets. It is not a
complete redistributable installer or a license audit.

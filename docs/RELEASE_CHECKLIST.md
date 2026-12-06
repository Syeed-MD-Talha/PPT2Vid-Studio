# Release gates

- [ ] All milestone exit criteria have evidence in TEST_REPORT.md.
- [ ] Fresh Windows 11 VM installer launch, offline manual five-slide export, no development tools on PATH.
- [ ] Uninstall/upgrade preserves projects intentionally; recovery and cancellation tested.
- [ ] Exact model, Node, Chromium, ORT, eSpeak, Poppler, Remotion and FFmpeg license/notice bundle complete.
- [ ] Confirm Remotion eligibility/automation license for the shipping organization.
- [ ] Review FFmpeg and Poppler distribution obligations; include required notices and source offer/source access as applicable.
- [ ] Mini model attribution and revision included. Do not silently substitute KittenTTS 2.
- [ ] Code signing and installer reputation checked.
- [ ] Provider keys use Windows Credential Manager; deletion works; secrets excluded from logs, environment, projects and worker inputs.
- [ ] Explicit content-upload consent tested for both providers. Screenshot upload requires separate opt-in.
- [ ] Five representative deck families, malformed files, font substitution, unsupported shapes and PDF fallback tested.
- [ ] Caption timing, visual fidelity, audio quality and 1080p H.264/AAC output accepted.
- [ ] Physical low-memory Windows baseline measured separately from developer machine.

Unchecked gates are unfinished work, not implied approval to release.

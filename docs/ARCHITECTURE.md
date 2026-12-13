# Architecture

React editor → narrow Tauri invoke commands → Rust domain/orchestration → native Kitten Mini and local file adapters → private Node/Remotion worker → MP4.

The Rust core and feasibility CLI share code. Source imports are copied and never rewritten. OOXML extraction is independent from original-slide rasterization. Only supported simple geometry is exposed; grouped geometry remains unavailable for targeting until transforms are tested. Flat mode cannot hide objects already baked into a slide.

Audio sample counts are authoritative. Concatenate PCM without intermediate frame rounding, then pad the final master to the ceiling frame boundary. Captions and scenes use cumulative sample positions. Preview and render consume the same compiled timeline and the same fixed React composition.

The renderer accepts a versioned, strictly validated JSON contract. Asset references must be relative, resolve within a project directory, and be explicitly allowlisted in a temporary loopback asset server. It cannot consume arbitrary code, URLs or FFmpeg arguments. Its process receives a reduced environment, with no inherited API-key variables.

Installed resources are immutable inputs. All generated output belongs in application-local data or the user-selected export path. Node, Chrome, Poppler and encoder/compositor binaries are packaged privately. LibreOffice remains an optional detected system conversion dependency, with an actionable PDF fallback.

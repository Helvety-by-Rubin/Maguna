# Maguna

Lightweight, model-agnostic desktop harness by [Helvety](https://helvety.com) for running open-weight LLMs locally on your device via `llama.cpp`.

**License:** [GNU Affero General Public License v3.0 or later](LICENSE) (`AGPL-3.0-or-later`). You may use, copy, and modify this software if derivative works and network use stay under the same license.

## Features

- **100% on-device inference:** Managed `llama.cpp` (`llama-server`) sidecar—no Python, no Docker, no cloud APIs.
- **Hardware-aware model library:** Detects your GPU VRAM, Apple Silicon unified memory, and system RAM to recommend models that fit your machine (from 8 GB Macs to RTX 3080+ and 24 GB+ GPUs).
- **Open-weight catalog + Hugging Face downloads:** Curated GGUF models (Qwen 4 35B-A3B MoE, Qwen 3.5, Gemma 4) with resumable multi-shard downloads, custom Hugging Face URLs, and local `.gguf` import.
- **Presets & reasoning control:** Dedicated Chat, Translate, Q&A, and Code modes with per-conversation `reasoning_effort` control (Direct / Low / High) and collapsible thought traces.
- **Scoped local projects:** Attach local folders to a project with explicit approval before tool actions run.

## Install

Download the build for your platform from [GitHub Releases](https://github.com/Helvety-by-Rubin/Maguna/releases):

| Channel | Platform | Notes |
| --- | --- | --- |
| NSIS installer | Windows | Per-user install under `%LOCALAPPDATA%`. Does not require Administrator. |
| Portable ZIP | Windows | Extract anywhere and run `maguna.exe`. Uses the OS WebView2 runtime. |
| DMG | macOS | Open and copy to Applications (macOS 12+). |
| AppImage | Linux | `chmod +x` and run. No root required. |

## Development

Requirements: Node 22+, Rust stable, platform WebView (WebView2 / WebKitGTK / WKWebView).

```powershell
npm install
npm run tauri dev
```

### Verification

```powershell
npm run typecheck
npm run build
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Links

- Product page: [helvety.com/store/products/maguna](https://helvety.com/store/products/maguna)
- Releases: [GitHub Releases](https://github.com/Helvety-by-Rubin/Maguna/releases)
- Website: [helvety.com](https://helvety.com)
- Legal: [Privacy Policy](https://helvety.com/privacy) · [Terms of Service](https://helvety.com/terms) · [Impressum](https://helvety.com/impressum)
- Contact: [contact@helvety.com](mailto:contact@helvety.com)

---

`private · simple · clean`

Engineered, Designed & Made in Switzerland. Copyright (C) 2026 Helvety by Rubin.

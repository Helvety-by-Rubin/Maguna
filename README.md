# Maguna

Lightweight, model-agnostic desktop harness by [Helvety](https://helvety.com) for running open-weight Chat, Code, Image, and Speech models locally on your device.

**License:** [GNU Affero General Public License v3.0 or later](LICENSE) (`AGPL-3.0-or-later`). You may use, copy, and modify this software if derivative works and network use stay under the same license.

## Features

- **100% on-device inference:** Managed `llama.cpp` (`llama-server` / `llama-tts`) and optional `stable-diffusion.cpp` (`sd-cli`) sidecars—no Python, no Docker, no cloud APIs.
- **Hardware-aware model library:** Detects your GPU VRAM, Apple Silicon unified memory, and system RAM to recommend models that fit your machine (from 8 GB Macs to RTX 3080+ and 24 GB+ GPUs).
- **Open-weight catalog + Hugging Face downloads:** Curated Apache 2.0 / open-weight GGUF models for Chat & Code (Qwen 4 35B-A3B MoE, Qwen 3.5, Gemma 4), Image Generation (Z-Image-Turbo), and Text-to-Speech (Kokoro 82M, Qwen3-TTS 1.7B) with resumable multi-shard downloads, custom Hugging Face URLs, and local `.gguf` import.
- **Chat, Code, Image & Speech workspaces:** Dedicated Chat/Translate/Q&A/Code modes with `reasoning_effort` control, local image generation with aspect presets and history, and local text-to-speech with preset voices, 10 languages, and optional reference-clip voice cloning.
- **Scoped local projects:** Attach local folders to a project. File tools stay inside those folders, and every write, edit, and command needs your approval. Approved commands are not sandboxed and run with your user permissions.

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

- Product page: [helvety.com/solutions/maguna](https://helvety.com/solutions/maguna)
- Releases: [GitHub Releases](https://github.com/Helvety-by-Rubin/Maguna/releases)
- Website: [helvety.com](https://helvety.com)
- Legal: [Privacy Policy](https://helvety.com/privacy) · [Terms of Service](https://helvety.com/terms) · [Impressum](https://helvety.com/impressum)
- Contact: [contact@helvety.com](mailto:contact@helvety.com)

---

`private · simple · clean`

Engineered, Designed & Made in Switzerland. Copyright (C) 2026 Helvety by Rubin.

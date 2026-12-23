# Maguna

Lightweight, model-agnostic desktop harness by [Helvety](https://helvety.com) for running open-weight Chat, Code, Image, and Speech models locally on your device.

**License:** [GNU Affero General Public License v3.0 or later](LICENSE) (`AGPL-3.0-or-later`). You may use, copy, and modify this software if derivative works and network use stay under the same license.

## Features

- **100% on-device inference:** Managed `llama.cpp` (`llama-server` / `llama-tts`) and optional `stable-diffusion.cpp` (`sd-cli`) sidecars—no Python, no Docker, no cloud APIs.
- **Hardware-aware model library:** Detects NVIDIA GPU VRAM, Apple Silicon unified memory, and system RAM to recommend models that fit your machine (from 8 GB Macs to RTX 3080+ and 24 GB+ GPUs). Other GPUs are detected on Windows only, and their VRAM can be under-reported.
- **Open-weight catalog + Hugging Face downloads:** Curated Apache 2.0 / open-weight GGUF models for Chat & Code (Muse Glimmer 1.5 30B, Qwen 4 35B-A3B MoE, Qwen 3.5, Gemma 4), Image Generation (Z-Image-Turbo), Text-to-Speech (Kokoro 82M, Qwen3-TTS 1.7B), and Speech-to-Text (Cohere Transcribe 2.0) with resumable multi-shard downloads, custom Hugging Face URLs, and local `.gguf` import.
- **Chat, Code, Image & Speech workspaces:** Dedicated Chat/Translate/Q&A/Code modes with `reasoning_effort` control, local image generation with aspect presets and history, and local text-to-speech with preset voices, 10 languages, and optional reference-clip voice cloning.
- **Image input:** Attach or paste up to 4 images in a chat when the loaded model can read them. Models you already have need one extra file, offered in the model library.
- **Speech to text:** Transcribe recordings in 14 languages with automatic language detection. Long recordings are split at pauses.
- **Faster replies where they fit:** Speculative decoding turns on by itself for Qwen 4 and Muse Glimmer when the model fits in GPU memory with room to spare.
- **Scoped local projects:** Attach local folders to a project. File tools stay inside those folders, and every write, edit, and command needs your approval. Approved commands are not sandboxed and run with your user permissions.
- **In-app updates:** Maguna checks GitHub for a new version after launch and every six hours, and shows a button in the sidebar when there is one. Click it to download, install, and restart. No chats, prompts, or files are sent, nothing is downloaded or installed until you click, and automatic checks can be turned off in Settings. Portable copies link to the download page instead. Once the local engine is installed, opening the model library also checks GitHub for a newer engine.

## Install

Download the build for your platform from [GitHub Releases](https://github.com/Helvety-by-Rubin/Maguna/releases):

| Channel | Platform | Notes |
| --- | --- | --- |
| NSIS installer | Windows (x64) | Per-user install under `%LOCALAPPDATA%`. Does not require Administrator. |
| Portable ZIP | Windows (x64) | Extract anywhere and run `maguna.exe`. Uses the OS WebView2 runtime. |
| DMG | macOS 12+ (Apple Silicon) | Open and copy to Applications. |
| AppImage | Linux (x64) | `chmod +x` and run. No root required. |

Versions without the update button (0.2.6 and earlier) need one manual install to get it.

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

### Releases

Pushing a `v*` tag builds every platform and publishes `latest.json`, which installed copies read to find updates. Every update is signed with a Tauri updater key:

1. Generate the key pair once, with a password, outside the repository:

   ```powershell
   npx tauri signer generate -w <path outside the repository>/maguna-updater.key
   ```

2. Put the content of the `.pub` file in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`.
3. Add the GitHub Actions secrets `TAURI_SIGNING_PRIVATE_KEY` (content of the private key file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Back up the private key and password. Without them, installed copies can never be updated again.

The workflow stops before building if the key is missing or the tag does not match the app version.

## Links

- Product page: [helvety.com/solutions/maguna](https://helvety.com/solutions/maguna)
- Releases: [GitHub Releases](https://github.com/Helvety-by-Rubin/Maguna/releases)
- Website: [helvety.com](https://helvety.com)
- Legal: [Privacy Policy](https://helvety.com/privacy) · [Terms of Service](https://helvety.com/terms) · [Impressum](https://helvety.com/impressum)
- Contact: [contact@helvety.com](mailto:contact@helvety.com)

---

`private · simple · clean`

Engineered, Designed & Made in Switzerland. Copyright (C) 2026 Helvety by Rubin.

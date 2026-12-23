use crate::hardware::{HardwareProfile, HardwareTier, ModelFit, evaluate_model_fit};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModelCapability {
    #[default]
    Chat,
    Image,
    Speech,
    Transcription,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFileSpec {
    /// Local filename saved inside the model directory
    pub filename: String,
    /// Full download URL (Hugging Face resolve/main URL)
    pub url: String,
    /// Expected size in bytes (approximate, for UI display before HEAD)
    pub size_bytes: u64,
    /// Optional component role for multi-file models ("model", "mmproj", "draft", "diffusion", "llm", "vae")
    #[serde(default)]
    pub role: Option<String>,
    /// The model works without this file; it only adds image input or speed.
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    pub family: String,
    #[serde(default)]
    pub capability: ModelCapability,
    pub quantization: String,
    pub parameters: String,
    pub license: String,
    #[serde(default)]
    pub release_date: Option<String>,
    pub description: String,
    pub tags: Vec<String>,
    pub tier: HardwareTier,
    pub min_vram_mb: u64,
    pub min_ram_mb: u64,
    pub supports_hybrid_ram: bool,
    pub supports_reasoning: bool,
    pub default_ctx_size: u32,
    pub repo_id: String,
    pub files: Vec<ModelFileSpec>,
    pub is_custom: bool,
    /// llama-server `--spec-type` for faster replies. Without a "draft" file, the draft layer is in the model itself.
    #[serde(default)]
    pub speculative: Option<String>,
    /// The model cannot answer without thinking first, so "Direct" uses the lowest effort.
    #[serde(default)]
    pub always_reasons: bool,
    /// First llama.cpp build that can run the model
    #[serde(default)]
    pub min_engine_build: Option<u32>,
    /// Optional local absolute path for imported .gguf files
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalogEntry {
    #[serde(flatten)]
    pub model: CatalogModel,
    pub total_size_bytes: u64,
    pub installed: bool,
    pub entry_path: Option<String>,
    pub fit: ModelFit,
    pub recommended: bool,
    /// Size of optional files that an installed model does not have yet
    pub missing_optional_bytes: u64,
}

fn hf_url(repo: &str, path: &str) -> String {
    format!("https://huggingface.co/{repo}/resolve/main/{path}?download=true")
}

fn optional_file(repo: &str, path: &str, size_bytes: u64, role: &str) -> ModelFileSpec {
    ModelFileSpec {
        filename: path.rsplit('/').next().unwrap_or(path).to_string(),
        url: hf_url(repo, path),
        size_bytes,
        role: Some(role.into()),
        optional: true,
    }
}

pub fn builtin_catalog() -> Vec<CatalogModel> {
    vec![
        CatalogModel {
            id: "qwen3.5-4b-iq4nl".into(),
            name: "Qwen 3.5 4B".into(),
            family: "Qwen".into(),
            capability: ModelCapability::Chat,
            quantization: "IQ4_NL".into(),
            parameters: "4B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-03-02".into()),
            description: "Ultra-fast lightweight model built for 8 GB Macs and entry-level laptops. Great for quick translations, drafts, and everyday Q&A.".into(),
            tags: vec!["Fast".into(), "Multilingual".into(), "8 GB Ready".into()],
            tier: HardwareTier::Light,
            min_vram_mb: 3_000,
            min_ram_mb: 4_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Qwen3.5-4B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen3.5-4B-IQ4_NL.gguf".into(),
                    url: hf_url("unsloth/Qwen3.5-4B-GGUF", "Qwen3.5-4B-IQ4_NL.gguf"),
                    size_bytes: 2_577_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Qwen3.5-4B-GGUF",
                    "mmproj-BF16.gguf",
                    675_569_344,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "gemma-4-e4b-q4km".into(),
            name: "Gemma 4 E4B".into(),
            family: "Gemma".into(),
            capability: ModelCapability::Chat,
            quantization: "Q4_K_M".into(),
            parameters: "E4B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-04-01".into()),
            description: "Google's compact Gemma 4 model. Clean formatting, natural prose, and crisp instruction-following on 8 GB+ devices.".into(),
            tags: vec!["Compact".into(), "Clean Prose".into(), "8 GB Ready".into()],
            tier: HardwareTier::Light,
            min_vram_mb: 5_200,
            min_ram_mb: 6_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/gemma-4-E4B-it-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "gemma-4-E4B-it-Q4_K_M.gguf".into(),
                    url: hf_url("unsloth/gemma-4-E4B-it-GGUF", "gemma-4-E4B-it-Q4_K_M.gguf"),
                    size_bytes: 4_982_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/gemma-4-E4B-it-GGUF",
                    "mmproj-BF16.gguf",
                    991_552_320,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "qwen3.5-9b-q4km".into(),
            name: "Qwen 3.5 9B".into(),
            family: "Qwen".into(),
            capability: ModelCapability::Chat,
            quantization: "Q4_K_M".into(),
            parameters: "9B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-02-28".into()),
            description: "Strong multilingual accuracy, translations, and structured answers while fitting comfortably in 8–12 GB VRAM.".into(),
            tags: vec!["Multilingual".into(), "Reasoning".into(), "Balanced".into()],
            tier: HardwareTier::Balanced,
            min_vram_mb: 6_400,
            min_ram_mb: 8_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Qwen3.5-9B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen3.5-9B-Q4_K_M.gguf".into(),
                    url: hf_url("unsloth/Qwen3.5-9B-GGUF", "Qwen3.5-9B-Q4_K_M.gguf"),
                    size_bytes: 5_680_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Qwen3.5-9B-GGUF",
                    "mmproj-BF16.gguf",
                    921_705_024,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "gemma-4-12b-q4km".into(),
            name: "Gemma 4 12B".into(),
            family: "Gemma".into(),
            capability: ModelCapability::Chat,
            quantization: "Q4_K_M".into(),
            parameters: "12B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-05-29".into()),
            description: "The sweet spot for RTX 3080 (10 GB+) and 16 GB Macs. High-quality writing, nuanced translations, and solid general Q&A.".into(),
            tags: vec!["Sweet Spot".into(), "Writing".into(), "10 GB+ VRAM".into()],
            tier: HardwareTier::Balanced,
            min_vram_mb: 7_800,
            min_ram_mb: 10_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/gemma-4-12b-it-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "gemma-4-12b-it-Q4_K_M.gguf".into(),
                    url: hf_url("unsloth/gemma-4-12b-it-GGUF", "gemma-4-12b-it-Q4_K_M.gguf"),
                    size_bytes: 7_119_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/gemma-4-12b-it-GGUF",
                    "mmproj-BF16.gguf",
                    175_115_840,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "qwen3.5-9b-q8".into(),
            name: "Qwen 3.5 9B (High Precision)".into(),
            family: "Qwen".into(),
            capability: ModelCapability::Chat,
            quantization: "Q8_0".into(),
            parameters: "9B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-02-28".into()),
            description: "Near-lossless 8-bit quantization for 12–16 GB GPUs. Extra sharp for exact translations and strict instructions.".into(),
            tags: vec!["High Precision".into(), "Multilingual".into(), "12 GB+ VRAM".into()],
            tier: HardwareTier::Balanced,
            min_vram_mb: 10_200,
            min_ram_mb: 12_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Qwen3.5-9B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen3.5-9B-Q8_0.gguf".into(),
                    url: hf_url("unsloth/Qwen3.5-9B-GGUF", "Qwen3.5-9B-Q8_0.gguf"),
                    size_bytes: 9_524_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Qwen3.5-9B-GGUF",
                    "mmproj-BF16.gguf",
                    921_705_024,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "qwen4-35b-a3b-iq4xs".into(),
            name: "Qwen 4 35B-A3B (MoE)".into(),
            family: "Qwen 4".into(),
            capability: ModelCapability::Chat,
            quantization: "UD-IQ4_XS".into(),
            parameters: "35B (3B active)".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-12-03".into()),
            description: "Alibaba's flagship single-GPU MoE model. Runs the 35B backbone on GPU while mapping its 20B n-gram table to host RAM for fast generation.".into(),
            tags: vec!["Flagship MoE".into(), "Reasoning".into(), "24 GB+ VRAM".into()],
            tier: HardwareTier::Heavy,
            min_vram_mb: 20_000,
            min_ram_mb: 16_000,
            supports_hybrid_ram: true,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Qwen4-35B-A3B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen4-35B-A3B-UD-IQ4_XS-00001-of-00002.gguf".into(),
                    url: hf_url(
                        "unsloth/Qwen4-35B-A3B-GGUF",
                        "UD-IQ4_XS/Qwen4-35B-A3B-UD-IQ4_XS-00001-of-00002.gguf",
                    ),
                    size_bytes: 20_519_000_000,
                    role: None,
                    optional: false,
                },
                ModelFileSpec {
                    filename: "Qwen4-35B-A3B-UD-IQ4_XS-00002-of-00002.gguf".into(),
                    url: hf_url(
                        "unsloth/Qwen4-35B-A3B-GGUF",
                        "UD-IQ4_XS/Qwen4-35B-A3B-UD-IQ4_XS-00002-of-00002.gguf",
                    ),
                    size_bytes: 11_521_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Qwen4-35B-A3B-GGUF",
                    "mmproj-BF16.gguf",
                    902_822_144,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: Some("draft-mtp".into()),
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "qwen4-35b-a3b-q4km".into(),
            name: "Qwen 4 35B-A3B (MoE Q4_K_M)".into(),
            family: "Qwen 4".into(),
            capability: ModelCapability::Chat,
            quantization: "UD-Q4_K_M".into(),
            parameters: "35B (3B active)".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-12-03".into()),
            description: "Higher-fidelity 4-bit dynamic quant of Qwen 4 35B-A3B for 24–32 GB GPUs with 32 GB+ system RAM, or 48 GB+ Macs.".into(),
            tags: vec!["Flagship MoE".into(), "High Fidelity".into(), "24 GB+ VRAM".into()],
            tier: HardwareTier::Heavy,
            min_vram_mb: 23_000,
            min_ram_mb: 16_000,
            supports_hybrid_ram: true,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Qwen4-35B-A3B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf".into(),
                    url: hf_url(
                        "unsloth/Qwen4-35B-A3B-GGUF",
                        "UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf",
                    ),
                    size_bytes: 23_665_000_000,
                    role: None,
                    optional: false,
                },
                ModelFileSpec {
                    filename: "Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf".into(),
                    url: hf_url(
                        "unsloth/Qwen4-35B-A3B-GGUF",
                        "UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf",
                    ),
                    size_bytes: 11_521_000_000,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Qwen4-35B-A3B-GGUF",
                    "mmproj-BF16.gguf",
                    902_822_144,
                    "mmproj",
                ),
            ],
            is_custom: false,
            speculative: Some("draft-mtp".into()),
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "muse-glimmer-1.5-30b-q4kxl".into(),
            name: "Muse Glimmer 1.5 30B".into(),
            family: "Muse Glimmer".into(),
            capability: ModelCapability::Chat,
            quantization: "UD-Q4_K_XL".into(),
            parameters: "30B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-12-18".into()),
            description: "Meta's dense model for coding and tool use. Stronger than Qwen 4 on agentic coding, but slower, and it always thinks before it answers.".into(),
            tags: vec!["Agentic Coding".into(), "Reasoning".into(), "24 GB VRAM".into()],
            tier: HardwareTier::Heavy,
            min_vram_mb: 17_500,
            min_ram_mb: 8_000,
            supports_hybrid_ram: false,
            supports_reasoning: true,
            default_ctx_size: 16_384,
            repo_id: "unsloth/Muse-Glimmer-1.5-30B-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf".into(),
                    url: hf_url(
                        "unsloth/Muse-Glimmer-1.5-30B-GGUF",
                        "Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf",
                    ),
                    size_bytes: 15_686_273_120,
                    role: None,
                    optional: false,
                },
                optional_file(
                    "unsloth/Muse-Glimmer-1.5-30B-GGUF",
                    "mmproj-Muse-Glimmer-1.5-30B-Q8_0.gguf",
                    2_055_298_080,
                    "mmproj",
                ),
                optional_file(
                    "unsloth/Muse-Glimmer-1.5-30B-GGUF",
                    "dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf",
                    1_883_987_232,
                    "draft",
                ),
            ],
            is_custom: false,
            speculative: Some("draft-dflash".into()),
            always_reasons: true,
            min_engine_build: Some(13_489),
            local_path: None,
        },
        CatalogModel {
            id: "z-image-turbo-q4k".into(),
            name: "Z-Image-Turbo".into(),
            family: "Z-Image".into(),
            capability: ModelCapability::Image,
            quantization: "Q4_K".into(),
            parameters: "6B + Qwen3-4B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2025-12-01".into()),
            description: "Fast 8-step photorealistic image generation with sharp text rendering. Runs locally via stable-diffusion.cpp with CPU offload for 6–8 GB+ GPUs.".into(),
            tags: vec!["Image Gen".into(), "8-Step".into(), "Text Rendering".into()],
            tier: HardwareTier::Balanced,
            min_vram_mb: 5_000,
            min_ram_mb: 10_000,
            supports_hybrid_ram: true,
            supports_reasoning: false,
            default_ctx_size: 0,
            repo_id: "leejet/Z-Image-Turbo-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "z_image_turbo-Q4_K.gguf".into(),
                    url: hf_url("leejet/Z-Image-Turbo-GGUF", "z_image_turbo-Q4_K.gguf"),
                    size_bytes: 3_864_250_304,
                    role: Some("diffusion".into()),
                    optional: false,
                },
                ModelFileSpec {
                    filename: "Qwen3-4B-Instruct-2507-Q4_K_M.gguf".into(),
                    url: hf_url(
                        "unsloth/Qwen3-4B-Instruct-2507-GGUF",
                        "Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
                    ),
                    size_bytes: 2_497_281_120,
                    role: Some("llm".into()),
                    optional: false,
                },
                ModelFileSpec {
                    filename: "ae.safetensors".into(),
                    url: hf_url("Comfy-Org/z_image_turbo", "split_files/vae/ae.safetensors"),
                    size_bytes: 335_304_388,
                    role: Some("vae".into()),
                    optional: false,
                },
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "kokoro-82m-f32".into(),
            name: "Kokoro 82M".into(),
            family: "Kokoro".into(),
            capability: ModelCapability::Speech,
            quantization: "F32 / F16".into(),
            parameters: "82M".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2025-01-25".into()),
            description: "Ultra-fast, natural English text-to-speech with built-in preset voices. Runs faster than real-time even on CPU via llama.cpp.".into(),
            tags: vec!["TTS".into(), "CPU Fast".into(), "Preset Voices".into()],
            tier: HardwareTier::Light,
            min_vram_mb: 512,
            min_ram_mb: 1_024,
            supports_hybrid_ram: false,
            supports_reasoning: false,
            default_ctx_size: 0,
            repo_id: "ggml-org/Kokoro-82M-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Kokoro-82M-F32.gguf".into(),
                    url: hf_url("ggml-org/Kokoro-82M-GGUF", "Kokoro-82M-F32.gguf"),
                    size_bytes: 61_774_240,
                    role: Some("model".into()),
                    optional: false,
                },
                ModelFileSpec {
                    filename: "mmproj-Kokoro-82M-F16.gguf".into(),
                    url: hf_url("ggml-org/Kokoro-82M-GGUF", "mmproj-Kokoro-82M-F16.gguf"),
                    size_bytes: 208_456_512,
                    role: Some("mmproj".into()),
                    optional: false,
                },
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "qwen3-tts-1.7b-q4km".into(),
            name: "Qwen3-TTS 1.7B".into(),
            family: "Qwen3-TTS".into(),
            capability: ModelCapability::Speech,
            quantization: "Q4_K_M".into(),
            parameters: "1.7B".into(),
            license: "Apache 2.0".into(),
            release_date: Some("2026-01-22".into()),
            description: "Multilingual text-to-speech across 10 languages (including German, English, French, Italian) with zero-shot voice cloning via llama.cpp.".into(),
            tags: vec!["TTS".into(), "Multilingual".into(), "Voice Cloning".into()],
            tier: HardwareTier::Light,
            min_vram_mb: 2_500,
            min_ram_mb: 4_000,
            supports_hybrid_ram: false,
            supports_reasoning: false,
            default_ctx_size: 0,
            repo_id: "ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "Qwen3-TTS-12Hz-1.7B-Base-Q4_K_M.gguf".into(),
                    url: hf_url(
                        "ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF",
                        "Qwen3-TTS-12Hz-1.7B-Base-Q4_K_M.gguf",
                    ),
                    size_bytes: 1_035_965_280,
                    role: Some("model".into()),
                    optional: false,
                },
                ModelFileSpec {
                    filename: "mmproj-Qwen3-TTS-12Hz-1.7B-Base-Q8_0.gguf".into(),
                    url: hf_url(
                        "ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF",
                        "mmproj-Qwen3-TTS-12Hz-1.7B-Base-Q8_0.gguf",
                    ),
                    size_bytes: 446_422_912,
                    role: Some("mmproj".into()),
                    optional: false,
                },
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: None,
            local_path: None,
        },
        CatalogModel {
            id: "cohere-transcribe-2-q8".into(),
            name: "Cohere Transcribe 2.0".into(),
            family: "Cohere Transcribe".into(),
            capability: ModelCapability::Transcription,
            quantization: "Q8_0".into(),
            parameters: "2B".into(),
            license: "Apache 2.0".into(),
            release_date: None,
            description: "Turns recordings into text in 14 languages, including English, German, French, and Italian. Detects the language on its own.".into(),
            tags: vec!["Speech to Text".into(), "14 Languages".into()],
            tier: HardwareTier::Light,
            min_vram_mb: 2_800,
            min_ram_mb: 4_000,
            supports_hybrid_ram: false,
            supports_reasoning: false,
            default_ctx_size: 0,
            repo_id: "ggml-org/cohere-transcribe-2.0-GGUF".into(),
            files: vec![
                ModelFileSpec {
                    filename: "cohere-transcribe-2.0-Q8_0.gguf".into(),
                    url: hf_url(
                        "ggml-org/cohere-transcribe-2.0-GGUF",
                        "cohere-transcribe-2.0-Q8_0.gguf",
                    ),
                    size_bytes: 160_930_880,
                    role: Some("model".into()),
                    optional: false,
                },
                ModelFileSpec {
                    filename: "mmproj-cohere-transcribe-2.0-Q8_0.gguf".into(),
                    url: hf_url(
                        "ggml-org/cohere-transcribe-2.0-GGUF",
                        "mmproj-cohere-transcribe-2.0-Q8_0.gguf",
                    ),
                    size_bytes: 2_105_130_240,
                    role: Some("mmproj".into()),
                    optional: false,
                },
            ],
            is_custom: false,
            speculative: None,
            always_reasons: false,
            min_engine_build: Some(13_189),
            local_path: None,
        },
    ]
}

pub fn model_dir(models_root: &Path, model_id: &str) -> PathBuf {
    models_root.join(model_id)
}

pub fn resolve_installed_entry(models_root: &Path, model: &CatalogModel) -> Option<PathBuf> {
    if let Some(ref local) = model.local_path {
        let p = PathBuf::from(local);
        return if p.exists() { Some(p) } else { None };
    }

    if model.files.is_empty() {
        return None;
    }

    let dir = model_dir(models_root, &model.id);
    let all_present = model
        .files
        .iter()
        .filter(|f| !f.optional)
        .all(|f| dir.join(&f.filename).exists());

    if all_present {
        Some(dir.join(&model.files[0].filename))
    } else {
        None
    }
}

pub fn resolve_role_file(models_root: &Path, model: &CatalogModel, role: &str) -> Option<PathBuf> {
    let dir = model_dir(models_root, &model.id);
    model
        .files
        .iter()
        .find(|f| f.role.as_deref() == Some(role))
        .map(|f| dir.join(&f.filename))
        .filter(|p| p.exists())
}

pub fn build_catalog_view(
    models_root: &Path,
    custom_models: &[CatalogModel],
    hw: &HardwareProfile,
) -> Vec<ModelCatalogEntry> {
    let mut all = builtin_catalog();
    all.extend(custom_models.iter().cloned());

    all.into_iter()
        .map(|model| {
            let entry_path = resolve_installed_entry(models_root, &model);
            let installed = entry_path.is_some();
            let total_size_bytes = if let Some(ref local) = model.local_path {
                fs::metadata(local).map(|m| m.len()).unwrap_or(0)
            } else {
                model.files.iter().map(|f| f.size_bytes).sum()
            };
            let fit = evaluate_model_fit(
                hw,
                model.min_vram_mb,
                model.min_ram_mb,
                model.supports_hybrid_ram,
            );
            let recommended = !model.is_custom
                && model.tier == hw.recommended_tier
                && matches!(fit, ModelFit::Optimal | ModelFit::Hybrid);

            let missing_optional_bytes = if installed {
                let dir = model_dir(models_root, &model.id);
                model
                    .files
                    .iter()
                    .filter(|f| f.optional && !dir.join(&f.filename).exists())
                    .map(|f| f.size_bytes)
                    .sum()
            } else {
                0
            };

            ModelCatalogEntry {
                model,
                total_size_bytes,
                installed,
                entry_path: entry_path.map(|p| p.to_string_lossy().to_string()),
                fit,
                recommended,
                missing_optional_bytes,
            }
        })
        .collect()
}

pub fn delete_model_files(models_root: &Path, model: &CatalogModel) -> Result<(), String> {
    if model.local_path.is_some() {
        // Imported local files are referenced in place; never delete the user's external file
        return Ok(());
    }
    let dir = model_dir(models_root, &model.id);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("Failed to remove model directory: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{GpuVendor, compute_tier};

    #[test]
    fn every_mac_size_gets_a_recommended_chat_model() {
        for gb in [8, 16, 18, 24, 32, 36, 48, 64, 96, 128] {
            let total_ram_mb = gb * 1_024;
            let hw = HardwareProfile {
                os: "macos".into(),
                arch: "aarch64".into(),
                cpu_brand: "Apple".into(),
                cpu_cores: 10,
                total_ram_mb,
                available_ram_mb: total_ram_mb / 2,
                gpu_name: None,
                gpu_vendor: GpuVendor::Apple,
                gpu_vram_mb: Some(total_ram_mb * 72 / 100),
                unified_memory: true,
                recommended_tier: compute_tier(total_ram_mb, None, true),
                recommended_backend: "metal".into(),
            };
            let view = build_catalog_view(Path::new("does-not-exist"), &[], &hw);
            assert!(
                view.iter()
                    .any(|entry| entry.recommended
                        && entry.model.capability == ModelCapability::Chat),
                "no recommended chat model for a {gb} GB Mac"
            );
        }
    }

    #[test]
    fn missing_optional_files_keep_a_model_installed() {
        let root = tempfile::tempdir().unwrap();
        let model = builtin_catalog()
            .into_iter()
            .find(|m| m.id == "qwen4-35b-a3b-iq4xs")
            .unwrap();
        let dir = model_dir(root.path(), &model.id);
        fs::create_dir_all(&dir).unwrap();
        for file in model.files.iter().filter(|f| !f.optional) {
            fs::write(dir.join(&file.filename), b"x").unwrap();
        }
        assert!(resolve_installed_entry(root.path(), &model).is_some());
        assert!(resolve_role_file(root.path(), &model, "mmproj").is_none());

        fs::remove_file(dir.join(&model.files[1].filename)).unwrap();
        assert!(resolve_installed_entry(root.path(), &model).is_none());
    }

    #[test]
    fn builtin_catalog_has_unique_ids_and_valid_urls() {
        let catalog = builtin_catalog();
        assert!(catalog.len() >= 6);
        let mut ids = std::collections::HashSet::new();
        for m in &catalog {
            assert!(ids.insert(&m.id), "duplicate model id: {}", m.id);
            assert!(!m.files.is_empty(), "model {} has no files", m.id);
            assert!(
                !m.files[0].optional,
                "{} starts with an optional file",
                m.id
            );
            for f in &m.files {
                assert!(f.url.starts_with("https://huggingface.co/"));
                assert!(
                    f.filename.ends_with(".gguf") || f.filename.ends_with(".safetensors"),
                    "unexpected model file extension: {}",
                    f.filename
                );
            }
        }
    }
}

use serde::{Deserialize, Serialize};
use std::process::Command;
use sysinfo::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HardwareTier {
    /// ~8 GB unified memory or < 10 GB VRAM (e.g. 8 GB Mac, 6-8 GB GPU)
    Light,
    /// 10-20 GB VRAM or 16-36 GB unified memory (e.g. RTX 3080/4080, 16-36 GB Mac)
    Balanced,
    /// 24+ GB VRAM or 48+ GB unified memory (e.g. RTX 3090/4090/5090, 48+ GB Mac)
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuVendor {
    Nvidia,
    Apple,
    Amd,
    Intel,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfile {
    pub os: String,
    pub arch: String,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub gpu_name: Option<String>,
    pub gpu_vendor: GpuVendor,
    pub gpu_vram_mb: Option<u64>,
    pub unified_memory: bool,
    pub recommended_tier: HardwareTier,
    pub recommended_backend: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelFit {
    /// Comfortably fits in GPU VRAM (or unified memory)
    Optimal,
    /// Fits using GPU VRAM + host RAM (e.g. MoE PLE table in RAM)
    Hybrid,
    /// Might run slowly or require tight context cap
    Tight,
    /// Exceeds available memory on this device
    TooLarge,
}

pub fn detect_hardware() -> Result<HardwareProfile, String> {
    let mut sys =
        System::new_all().map_err(|e| format!("Failed to read system information: {e}"))?;
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = sys.available_memory() / (1024 * 1024);
    let cpu_cores = sys.cpus().len();
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();

    let (gpu_name, gpu_vendor, gpu_vram_mb, unified_memory) = detect_gpu(&os, &arch, total_ram_mb);

    let recommended_tier = compute_tier(total_ram_mb, gpu_vram_mb, unified_memory);
    let recommended_backend = compute_recommended_backend(&os, &arch, gpu_vendor);

    Ok(HardwareProfile {
        os,
        arch,
        cpu_brand,
        cpu_cores,
        total_ram_mb,
        available_ram_mb,
        gpu_name,
        gpu_vendor,
        gpu_vram_mb,
        unified_memory,
        recommended_tier,
        recommended_backend,
    })
}

fn detect_gpu(
    os: &str,
    arch: &str,
    total_ram_mb: u64,
) -> (Option<String>, GpuVendor, Option<u64>, bool) {
    // macOS Apple Silicon uses unified memory with Metal
    if os == "macos" && arch == "aarch64" {
        let usable_vram_mb = (total_ram_mb as f64 * 0.72) as u64;
        return (
            Some("Apple Silicon GPU (Metal)".to_string()),
            GpuVendor::Apple,
            Some(usable_vram_mb),
            true,
        );
    }

    // Try nvidia-smi first on Windows/Linux
    if let Some((name, vram_mb)) = probe_nvidia_smi() {
        return (Some(name), GpuVendor::Nvidia, Some(vram_mb), false);
    }

    // Windows fallback via PowerShell CIM Win32_VideoController
    #[cfg(target_os = "windows")]
    if let Some((name, vram_mb)) = probe_windows_gpu() {
        let vendor = classify_vendor(&name);
        return (Some(name), vendor, vram_mb, false);
    }

    (None, GpuVendor::Unknown, None, false)
}

fn probe_nvidia_smi() -> Option<(String, u64)> {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=name,memory.total",
        "--format=csv,noheader,nounits",
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next()?.trim();
    let mut parts = line.splitn(2, ',');
    let name = parts.next()?.trim().to_string();
    let mem_str = parts.next()?.trim();
    let vram_mb = mem_str.parse::<u64>().ok()?;
    Some((name, vram_mb))
}

#[cfg(target_os = "windows")]
fn probe_windows_gpu() -> Option<(String, Option<u64>)> {
    use std::os::windows::process::CommandExt;
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_VideoController | Sort-Object AdapterRAM -Descending | Select-Object -First 1 Name, AdapterRAM | ConvertTo-Json -Compress",
        ])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let name = v.get("Name")?.as_str()?.trim().to_string();
    let vram_mb = v
        .get("AdapterRAM")
        .and_then(|n| n.as_u64())
        .map(|bytes| bytes / (1024 * 1024))
        .filter(|&mb| mb > 0);
    Some((name, vram_mb))
}

#[cfg(target_os = "windows")]
fn classify_vendor(name: &str) -> GpuVendor {
    let lower = name.to_ascii_lowercase();
    if lower.contains("nvidia")
        || lower.contains("geforce")
        || lower.contains("rtx")
        || lower.contains("gtx")
    {
        GpuVendor::Nvidia
    } else if lower.contains("amd") || lower.contains("radeon") {
        GpuVendor::Amd
    } else if lower.contains("intel") || lower.contains("arc") {
        GpuVendor::Intel
    } else {
        GpuVendor::Unknown
    }
}

pub fn compute_tier(
    total_ram_mb: u64,
    gpu_vram_mb: Option<u64>,
    unified_memory: bool,
) -> HardwareTier {
    if unified_memory {
        // The heavy chat models need about 40 GB, so 32 and 36 GB Macs stay balanced.
        if total_ram_mb >= 40_000 {
            HardwareTier::Heavy
        } else if total_ram_mb >= 14_000 {
            HardwareTier::Balanced
        } else {
            HardwareTier::Light
        }
    } else {
        let vram = gpu_vram_mb.unwrap_or(0);
        if vram >= 22_000 {
            HardwareTier::Heavy
        } else if vram >= 9_500 {
            HardwareTier::Balanced
        } else {
            HardwareTier::Light
        }
    }
}

fn compute_recommended_backend(os: &str, arch: &str, vendor: GpuVendor) -> String {
    if os == "macos" && arch == "aarch64" {
        return "metal".to_string();
    }
    match vendor {
        GpuVendor::Nvidia => "cuda".to_string(),
        GpuVendor::Amd | GpuVendor::Intel => "vulkan".to_string(),
        GpuVendor::Apple => "metal".to_string(),
        GpuVendor::Unknown => "cpu".to_string(),
    }
}

pub fn evaluate_model_fit(
    hw: &HardwareProfile,
    min_vram_mb: u64,
    min_ram_mb: u64,
    supports_hybrid_ram: bool,
) -> ModelFit {
    let vram = hw.gpu_vram_mb.unwrap_or(0);
    let ram = hw.total_ram_mb;

    if hw.unified_memory {
        // On Apple Silicon, weights + host tables share unified memory (~75% usable)
        let usable = (ram as f64 * 0.75) as u64;
        let combined = if supports_hybrid_ram {
            min_vram_mb.saturating_add(min_ram_mb / 2)
        } else {
            min_vram_mb
        };
        if usable >= combined + 1_500 {
            ModelFit::Optimal
        } else if usable >= combined {
            ModelFit::Tight
        } else {
            ModelFit::TooLarge
        }
    } else if vram >= min_vram_mb && ram >= min_ram_mb {
        if supports_hybrid_ram {
            ModelFit::Hybrid
        } else {
            ModelFit::Optimal
        }
    } else if vram >= (min_vram_mb * 7) / 10 && ram >= min_ram_mb + 4_000 {
        ModelFit::Tight
    } else if vram == 0 && ram >= min_vram_mb + min_ram_mb + 4_000 {
        // CPU-only fallback
        ModelFit::Tight
    } else {
        ModelFit::TooLarge
    }
}

/// Drafting tokens ahead only pays off when the model and the draft fit in GPU memory.
/// With part of the model in system RAM, it slows normal text down.
pub fn has_room_for_drafting(
    hw: &HardwareProfile,
    min_vram_mb: u64,
    min_ram_mb: u64,
    supports_hybrid_ram: bool,
    extra_mb: u64,
) -> bool {
    const HEADROOM_MB: u64 = 1_500;
    if hw.unified_memory {
        let host = if supports_hybrid_ram {
            min_ram_mb / 2
        } else {
            0
        };
        let usable = (hw.total_ram_mb as f64 * 0.75) as u64;
        usable >= min_vram_mb + host + extra_mb + HEADROOM_MB
    } else {
        hw.gpu_vram_mb.unwrap_or(0) >= min_vram_mb + extra_mb + HEADROOM_MB
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_classification_matches_target_devices() {
        // 8 GB Mac (unified)
        assert_eq!(compute_tier(8_192, Some(5_800), true), HardwareTier::Light);
        // 16 GB Mac (unified)
        assert_eq!(
            compute_tier(16_384, Some(11_800), true),
            HardwareTier::Balanced
        );
        // 36 GB Mac (unified)
        assert_eq!(
            compute_tier(36_864, Some(26_500), true),
            HardwareTier::Balanced
        );
        // 48 GB Mac (unified)
        assert_eq!(
            compute_tier(49_152, Some(36_800), true),
            HardwareTier::Heavy
        );
        // RTX 3080 10 GB
        assert_eq!(
            compute_tier(32_768, Some(10_240), false),
            HardwareTier::Balanced
        );
        // RTX 4080 16 GB
        assert_eq!(
            compute_tier(32_768, Some(16_376), false),
            HardwareTier::Balanced
        );
        // RTX 4090 24 GB
        assert_eq!(
            compute_tier(65_536, Some(24_576), false),
            HardwareTier::Heavy
        );
    }

    #[test]
    fn model_fit_handles_8gb_mac_and_rtx_3080() {
        let mac_8gb = HardwareProfile {
            os: "macos".into(),
            arch: "aarch64".into(),
            cpu_brand: "Apple M5".into(),
            cpu_cores: 10,
            total_ram_mb: 8_192,
            available_ram_mb: 5_500,
            gpu_name: Some("Apple Silicon GPU (Metal)".into()),
            gpu_vendor: GpuVendor::Apple,
            gpu_vram_mb: Some(5_900),
            unified_memory: true,
            recommended_tier: HardwareTier::Light,
            recommended_backend: "metal".into(),
        };
        // 4B model (~3 GB) fits optimally on 8 GB Mac
        assert_eq!(
            evaluate_model_fit(&mac_8gb, 3_200, 4_000, false),
            ModelFit::Optimal
        );
        // Qwen4-35B-A3B (~20 GB VRAM) is too large for 8 GB Mac
        assert_eq!(
            evaluate_model_fit(&mac_8gb, 20_000, 14_000, true),
            ModelFit::TooLarge
        );

        let rtx_3080 = HardwareProfile {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "AMD Ryzen".into(),
            cpu_cores: 16,
            total_ram_mb: 32_768,
            available_ram_mb: 22_000,
            gpu_name: Some("NVIDIA GeForce RTX 3080".into()),
            gpu_vendor: GpuVendor::Nvidia,
            gpu_vram_mb: Some(10_240),
            unified_memory: false,
            recommended_tier: HardwareTier::Balanced,
            recommended_backend: "cuda".into(),
        };
        // Gemma 4 12B (~7.5 GB) fits optimally on RTX 3080
        assert_eq!(
            evaluate_model_fit(&rtx_3080, 7_800, 8_000, false),
            ModelFit::Optimal
        );
    }
}

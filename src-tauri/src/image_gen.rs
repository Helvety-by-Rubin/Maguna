use crate::catalog::{CatalogModel, ModelCapability, resolve_installed_entry, resolve_role_file};
use crate::hardware::HardwareProfile;
use crate::runtime::{RuntimeProgressEvent, extract_archive, find_file_recursive};
use chrono::Utc;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRuntimeInfo {
    pub installed: bool,
    pub version: Option<String>,
    pub backend: Option<String>,
    pub binary_path: Option<String>,
    pub generating: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageGenerateRequest {
    pub model_id: String,
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub seed: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedImageRecord {
    pub id: String,
    pub model_id: String,
    pub model_name: String,
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub seed: Option<i64>,
    pub file_path: String,
    pub elapsed_ms: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ImageRuntimeMetadata {
    version: String,
    backend: String,
    binary_rel_path: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

pub struct ImageGenManager {
    runtime_dir: PathBuf,
    output_dir: PathBuf,
    index_path: PathBuf,
    active: Arc<Mutex<Option<Child>>>,
}

impl ImageGenManager {
    pub fn new(app_data_dir: &Path) -> Self {
        let runtime_dir = app_data_dir.join("runtime-sd");
        let output_dir = app_data_dir.join("outputs").join("images");
        let _ = fs::create_dir_all(&runtime_dir);
        let _ = fs::create_dir_all(&output_dir);
        let index_path = output_dir.join("index.json");
        Self {
            runtime_dir,
            output_dir,
            index_path,
            active: Arc::new(Mutex::new(None)),
        }
    }

    fn metadata_path(&self) -> PathBuf {
        self.runtime_dir.join("runtime.json")
    }

    fn read_metadata(&self) -> Option<ImageRuntimeMetadata> {
        let raw = fs::read_to_string(self.metadata_path()).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn binary_path(&self) -> Option<PathBuf> {
        if let Some(meta) = self.read_metadata() {
            let candidate = self.runtime_dir.join(&meta.binary_rel_path);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        find_sd_cli_binary(&self.runtime_dir)
    }

    pub fn status(&self) -> ImageRuntimeInfo {
        let meta = self.read_metadata();
        let bin = self.binary_path();
        let mut guard = self.active.lock();
        let mut generating = false;
        if let Some(child) = guard.as_mut() {
            match child.try_wait() {
                Ok(None) => generating = true,
                _ => *guard = None,
            }
        }
        ImageRuntimeInfo {
            installed: bin.is_some(),
            version: meta.as_ref().map(|m| m.version.clone()),
            backend: meta.as_ref().map(|m| m.backend.clone()),
            binary_path: bin.map(|p| p.to_string_lossy().to_string()),
            generating,
        }
    }

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }

    pub fn list(&self) -> Vec<GeneratedImageRecord> {
        let Ok(raw) = fs::read_to_string(&self.index_path) else {
            return Vec::new();
        };
        let records: Vec<GeneratedImageRecord> = serde_json::from_str(&raw).unwrap_or_default();
        records
            .into_iter()
            .filter(|r| Path::new(&r.file_path).exists())
            .collect()
    }

    fn save_index(&self, records: &[GeneratedImageRecord]) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.output_dir);
        let json = serde_json::to_string_pretty(records)
            .map_err(|e| format!("Failed to serialize image index: {e}"))?;
        fs::write(&self.index_path, json).map_err(|e| format!("Failed to write image index: {e}"))
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut records = self.list();
        if let Some(pos) = records.iter().position(|r| r.id == id) {
            let removed = records.remove(pos);
            let _ = fs::remove_file(&removed.file_path);
            self.save_index(&records)?;
        }
        Ok(())
    }

    pub fn abort(&self) -> bool {
        let mut guard = self.active.lock();
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
            true
        } else {
            false
        }
    }

    pub async fn install_latest(
        &self,
        app: &AppHandle,
        hw: &HardwareProfile,
        preferred_backend: &str,
    ) -> Result<ImageRuntimeInfo, String> {
        let backend = if preferred_backend == "auto" {
            hw.recommended_backend.clone()
        } else {
            preferred_backend.to_string()
        };

        emit_progress(
            app,
            "checking",
            "Checking latest stable-diffusion.cpp release...",
            0,
            None,
        );

        let client = reqwest::Client::builder()
            .user_agent(concat!(
                "Maguna/",
                env!("CARGO_PKG_VERSION"),
                " (Helvety by Rubin)"
            ))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

        let release: GithubRelease = client
            .get("https://api.github.com/repos/leejet/stable-diffusion.cpp/releases/latest")
            .send()
            .await
            .map_err(|e| format!("Failed to fetch stable-diffusion.cpp release: {e}"))?
            .error_for_status()
            .map_err(|e| format!("GitHub API error: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

        let (selected_assets, resolved_backend) =
            select_sd_assets(&release.assets, &hw.os, &hw.arch, &backend)?;

        if self.binary_path().is_some()
            && let Some(meta) = self.read_metadata()
            && meta.version == release.tag_name
            && meta.backend == resolved_backend
        {
            emit_progress(app, "ready", "Already up to date", 0, None);
            return Ok(self.status());
        }

        self.abort();

        let bin_dir = self.runtime_dir.join("bin");
        if bin_dir.exists() {
            let _ = fs::remove_dir_all(&bin_dir);
        }
        fs::create_dir_all(&bin_dir)
            .map_err(|e| format!("Failed to prepare image engine folder: {e}"))?;

        let total_size: u64 = selected_assets.iter().map(|a| a.size).sum();
        let mut cumulative_downloaded: u64 = 0;

        for asset in &selected_assets {
            let archive_path = self.runtime_dir.join(&asset.name);
            emit_progress(
                app,
                "downloading",
                &format!("Downloading {}...", asset.name),
                cumulative_downloaded,
                Some(total_size),
            );

            let resp = client
                .get(&asset.browser_download_url)
                .send()
                .await
                .map_err(|e| format!("Download failed for {}: {e}", asset.name))?
                .error_for_status()
                .map_err(|e| format!("HTTP error for {}: {e}", asset.name))?;

            let mut file = fs::File::create(&archive_path)
                .map_err(|e| format!("Failed to create archive file: {e}"))?;
            let mut stream = resp.bytes_stream();
            let mut last_emit = Instant::now();

            while let Some(chunk_res) = stream.next().await {
                let chunk = chunk_res.map_err(|e| format!("Stream error: {e}"))?;
                io::Write::write_all(&mut file, &chunk).map_err(|e| format!("Write error: {e}"))?;
                cumulative_downloaded += chunk.len() as u64;

                if last_emit.elapsed() >= Duration::from_millis(120) {
                    emit_progress(
                        app,
                        "downloading",
                        &format!("Downloading {}...", asset.name),
                        cumulative_downloaded,
                        Some(total_size),
                    );
                    last_emit = Instant::now();
                }
            }
            drop(file);

            emit_progress(
                app,
                "extracting",
                &format!("Extracting {}...", asset.name),
                cumulative_downloaded,
                Some(total_size),
            );

            extract_archive(&archive_path, &bin_dir)?;
            let _ = fs::remove_file(&archive_path);
        }

        let sd_bin = find_sd_cli_binary(&bin_dir)
            .ok_or_else(|| "Extracted archive does not contain sd-cli binary.".to_string())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = fs::metadata(&sd_bin) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&sd_bin, perms);
            }
        }

        let rel_path = sd_bin
            .strip_prefix(&self.runtime_dir)
            .unwrap_or(&sd_bin)
            .to_string_lossy()
            .to_string();

        let metadata = ImageRuntimeMetadata {
            version: release.tag_name,
            backend: resolved_backend,
            binary_rel_path: rel_path,
        };
        let meta_json = serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Failed to serialize image engine metadata: {e}"))?;
        fs::write(self.metadata_path(), meta_json)
            .map_err(|e| format!("Failed to write image engine metadata: {e}"))?;

        emit_progress(
            app,
            "ready",
            "Image engine installed",
            total_size,
            Some(total_size),
        );

        Ok(self.status())
    }

    pub async fn generate(
        &self,
        models_root: &Path,
        model: &CatalogModel,
        req: ImageGenerateRequest,
    ) -> Result<GeneratedImageRecord, String> {
        if model.capability != ModelCapability::Image {
            return Err("Selected model is not an image generation model.".to_string());
        }

        let bin = self.binary_path().ok_or_else(|| {
            "Image engine (stable-diffusion.cpp) is not installed yet.".to_string()
        })?;

        let prompt = req.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err("Enter a prompt to generate an image.".to_string());
        }

        let diffusion_path = resolve_role_file(models_root, model, "diffusion")
            .or_else(|| resolve_installed_entry(models_root, model))
            .ok_or_else(|| "Image model weights are not downloaded yet.".to_string())?;
        let llm_path = resolve_role_file(models_root, model, "llm");
        let vae_path = resolve_role_file(models_root, model, "vae");

        let width = req.width.clamp(256, 1536);
        let height = req.height.clamp(256, 1536);
        let steps = req.steps.clamp(1, 50);
        let negative = req.negative_prompt.filter(|s| !s.trim().is_empty());

        let _ = fs::create_dir_all(&self.output_dir);
        let id = Uuid::new_v4().to_string();
        let out_path = self.output_dir.join(format!("{id}.png"));

        let bin_dir = bin
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.runtime_dir.clone());
        let active_slot = self.active.clone();
        let out_path_clone = out_path.clone();
        let prompt_clone = prompt.clone();
        let negative_clone = negative.clone();
        let seed = req.seed;

        let started = Instant::now();

        let status_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let mut cmd = Command::new(&bin);
            cmd.current_dir(&bin_dir)
                .arg("--diffusion-model")
                .arg(&diffusion_path)
                .arg("-p")
                .arg(&prompt_clone)
                .arg("-W")
                .arg(width.to_string())
                .arg("-H")
                .arg(height.to_string())
                .arg("--steps")
                .arg(steps.to_string())
                .arg("--cfg-scale")
                .arg("1.0")
                .arg("--diffusion-fa")
                .arg("--offload-to-cpu")
                .arg("-o")
                .arg(&out_path_clone)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());

            if let Some(llm) = llm_path {
                cmd.arg("--llm").arg(llm);
            }
            if let Some(vae) = vae_path {
                cmd.arg("--vae").arg(vae);
            }
            if let Some(ref neg) = negative_clone {
                cmd.arg("-n").arg(neg);
            }
            if let Some(s) = seed {
                cmd.arg("-s").arg(s.to_string());
            }

            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch sd-cli: {e}"))?;

            let stderr_pipe = child.stderr.take();
            {
                let mut guard = active_slot.lock();
                if let Some(mut prev) = guard.take() {
                    let _ = prev.kill();
                    let _ = prev.wait();
                }
                *guard = Some(child);
            }

            let mut stderr_buf = String::new();
            if let Some(mut pipe) = stderr_pipe {
                use std::io::Read;
                let _ = pipe.read_to_string(&mut stderr_buf);
            }

            let exit = {
                let mut guard = active_slot.lock();
                match guard.take() {
                    Some(mut c) => c.wait().map_err(|e| format!("sd-cli wait failed: {e}"))?,
                    None => return Err("Image generation was cancelled.".to_string()),
                }
            };

            if !exit.success() {
                let tail: String = stderr_buf
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                let detail = if tail.trim().is_empty() {
                    format!("sd-cli exited with {exit}")
                } else {
                    format!("sd-cli failed ({exit}): {tail}")
                };
                return Err(detail);
            }

            if !out_path_clone.exists() {
                return Err("sd-cli finished without producing an image file.".to_string());
            }

            Ok(())
        })
        .await
        .map_err(|e| format!("Image worker failed: {e}"))?;

        if let Err(err) = status_res {
            let _ = fs::remove_file(&out_path);
            return Err(err);
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        let record = GeneratedImageRecord {
            id,
            model_id: model.id.clone(),
            model_name: model.name.clone(),
            prompt,
            negative_prompt: negative,
            width,
            height,
            steps,
            seed,
            file_path: out_path.to_string_lossy().to_string(),
            elapsed_ms,
            created_at: Utc::now().to_rfc3339(),
        };

        let mut records = self.list();
        records.insert(0, record.clone());
        records.truncate(100);
        self.save_index(&records)?;

        Ok(record)
    }
}

impl Drop for ImageGenManager {
    fn drop(&mut self) {
        self.abort();
    }
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    message: &str,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
) {
    let percent = total_bytes
        .filter(|&t| t > 0)
        .map(|t| ((downloaded_bytes as f64 / t as f64) * 100.0).min(100.0));
    let _ = app.emit(
        "image_runtime:progress",
        RuntimeProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            downloaded_bytes,
            total_bytes,
            percent,
        },
    );
}

fn select_sd_assets<'a>(
    assets: &'a [GithubAsset],
    os: &str,
    arch: &str,
    backend: &str,
) -> Result<(Vec<&'a GithubAsset>, String), String> {
    match os {
        "macos" => {
            let arch_tag = if arch == "aarch64" { "arm64" } else { "x86_64" };
            let main = assets
                .iter()
                .find(|a| {
                    a.name.starts_with("sd-")
                        && a.name.contains("Darwin-macOS")
                        && a.name.contains(arch_tag)
                        && a.name.ends_with(".zip")
                })
                .ok_or_else(|| {
                    format!("No macOS {arch_tag} binary found in stable-diffusion.cpp release")
                })?;
            let resolved = if arch_tag == "arm64" { "metal" } else { "cpu" };
            Ok((vec![main], resolved.to_string()))
        }
        "windows" => {
            if backend == "cuda"
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("sd-") && a.name.contains("bin-win-cuda12-x64.zip")
                })
            {
                let mut picked = vec![main];
                if let Some(cudart) = assets.iter().find(|a| {
                    a.name.starts_with("cudart-sd-") && a.name.contains("win-cu12-x64.zip")
                }) {
                    picked.push(cudart);
                }
                return Ok((picked, "cuda".to_string()));
            }

            if (backend == "vulkan" || backend == "cuda")
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("sd-") && a.name.contains("bin-win-vulkan-x64.zip")
                })
            {
                return Ok((vec![main], "vulkan".to_string()));
            }

            let main = assets
                .iter()
                .find(|a| a.name.starts_with("sd-") && a.name.contains("bin-win-cpu-x64.zip"))
                .ok_or_else(|| {
                    "No Windows binary found in stable-diffusion.cpp release".to_string()
                })?;
            Ok((vec![main], "cpu".to_string()))
        }
        "linux" => {
            if (backend == "vulkan" || backend == "cuda")
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("sd-")
                        && a.name.contains("Linux-Ubuntu")
                        && a.name.ends_with("x86_64-vulkan.zip")
                })
            {
                return Ok((vec![main], "vulkan".to_string()));
            }

            let main = assets
                .iter()
                .find(|a| {
                    a.name.starts_with("sd-")
                        && a.name.contains("Linux-Ubuntu")
                        && a.name.ends_with("x86_64.zip")
                })
                .ok_or_else(|| {
                    "No Linux binary found in stable-diffusion.cpp release".to_string()
                })?;
            Ok((vec![main], "cpu".to_string()))
        }
        other => Err(format!("Unsupported operating system: {other}")),
    }
}

fn find_sd_cli_binary(dir: &Path) -> Option<PathBuf> {
    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &["sd-cli.exe", "sd.exe"]
    } else {
        &["sd-cli", "sd"]
    };
    for name in candidates {
        if let Some(found) = find_file_recursive(dir, name) {
            return Some(found);
        }
    }
    None
}

use crate::hardware::HardwareProfile;
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tar::Archive;
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub installed: bool,
    pub version: Option<String>,
    pub backend: Option<String>,
    pub binary_path: Option<String>,
    pub running: bool,
    pub active_model_id: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeUpdateStatus {
    pub latest_version: String,
    pub update_available: bool,
    pub backend_changed: bool,
    pub target_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProgressEvent {
    pub stage: String,
    pub message: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RuntimeMetadata {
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

pub struct RunningServer {
    pub child: Child,
    pub port: u16,
    pub model_id: String,
}

pub struct RuntimeManager {
    pub runtime_dir: PathBuf,
    pub active: Arc<Mutex<Option<RunningServer>>>,
}

impl RuntimeManager {
    pub fn new(app_data_dir: &Path) -> Self {
        let runtime_dir = app_data_dir.join("runtime");
        let _ = fs::create_dir_all(&runtime_dir);
        Self {
            runtime_dir,
            active: Arc::new(Mutex::new(None)),
        }
    }

    fn metadata_path(&self) -> PathBuf {
        self.runtime_dir.join("runtime.json")
    }

    fn read_metadata(&self) -> Option<RuntimeMetadata> {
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
        find_llama_server_binary(&self.runtime_dir)
    }

    pub fn tts_binary_path(&self) -> Option<PathBuf> {
        let target_name = if cfg!(target_os = "windows") {
            "llama-tts.exe"
        } else {
            "llama-tts"
        };
        if let Some(server) = self.binary_path()
            && let Some(parent) = server.parent()
        {
            let sibling = parent.join(target_name);
            if sibling.exists() {
                return Some(sibling);
            }
        }
        find_file_recursive(&self.runtime_dir, target_name)
    }

    pub fn status(&self) -> RuntimeInfo {
        let meta = self.read_metadata();
        let bin = self.binary_path();
        let mut active_guard = self.active.lock();
        let mut running = false;
        let mut active_model_id = None;
        let mut port = None;

        if let Some(srv) = active_guard.as_mut() {
            match srv.child.try_wait() {
                Ok(None) => {
                    running = true;
                    active_model_id = Some(srv.model_id.clone());
                    port = Some(srv.port);
                }
                _ => {
                    *active_guard = None;
                }
            }
        }

        RuntimeInfo {
            installed: bin.is_some(),
            version: meta.as_ref().map(|m| m.version.clone()),
            backend: meta.as_ref().map(|m| m.backend.clone()),
            binary_path: bin.map(|p| p.to_string_lossy().to_string()),
            running,
            active_model_id,
            port,
        }
    }

    pub fn active_endpoint(&self) -> Option<(String, String)> {
        let mut guard = self.active.lock();
        if let Some(srv) = guard.as_mut() {
            if matches!(srv.child.try_wait(), Ok(None)) {
                return Some((
                    format!("http://127.0.0.1:{}", srv.port),
                    srv.model_id.clone(),
                ));
            }
            *guard = None;
        }
        None
    }

    pub fn stop_server(&self) {
        let mut guard = self.active.lock();
        if let Some(mut srv) = guard.take() {
            let _ = srv.child.kill();
            let _ = srv.child.wait();
        }
    }

    pub async fn check_update(
        &self,
        hw: &HardwareProfile,
        preferred_backend: &str,
    ) -> Result<RuntimeUpdateStatus, String> {
        let backend = if preferred_backend == "auto" {
            hw.recommended_backend.clone()
        } else {
            preferred_backend.to_string()
        };

        let client = reqwest::Client::builder()
            .user_agent(concat!(
                "Maguna/",
                env!("CARGO_PKG_VERSION"),
                " (Helvety by Rubin)"
            ))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

        let releases: Vec<GithubRelease> = client
            .get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
            .send()
            .await
            .map_err(|e| format!("Failed to check llama.cpp releases: {e}"))?
            .error_for_status()
            .map_err(|e| format!("GitHub API error: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

        let release = releases
            .into_iter()
            .find(|r| {
                r.tag_name.starts_with('b') && r.tag_name[1..].chars().all(|c| c.is_ascii_digit())
            })
            .ok_or_else(|| "No prebuilt llama.cpp binary release found".to_string())?;

        let (_, resolved_backend) =
            select_release_assets(&release.assets, &hw.os, &hw.arch, &backend)?;

        let meta = self.read_metadata();
        let installed = self.binary_path().is_some();
        let version_differs = meta
            .as_ref()
            .map(|m| m.version != release.tag_name)
            .unwrap_or(true);
        let backend_changed = installed
            && meta
                .as_ref()
                .map(|m| m.backend != resolved_backend)
                .unwrap_or(false);

        Ok(RuntimeUpdateStatus {
            latest_version: release.tag_name,
            update_available: !installed || version_differs || backend_changed,
            backend_changed,
            target_backend: resolved_backend,
        })
    }

    pub async fn install_latest(
        &self,
        app: &AppHandle,
        hw: &HardwareProfile,
        preferred_backend: &str,
    ) -> Result<RuntimeInfo, String> {
        let backend = if preferred_backend == "auto" {
            hw.recommended_backend.clone()
        } else {
            preferred_backend.to_string()
        };

        emit_progress(
            app,
            "checking",
            "Checking latest llama.cpp release...",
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

        let releases: Vec<GithubRelease> = client
            .get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
            .send()
            .await
            .map_err(|e| format!("Failed to fetch llama.cpp releases: {e}"))?
            .error_for_status()
            .map_err(|e| format!("GitHub API error: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

        let release = releases
            .into_iter()
            .find(|r| {
                r.tag_name.starts_with('b') && r.tag_name[1..].chars().all(|c| c.is_ascii_digit())
            })
            .ok_or_else(|| "No prebuilt llama.cpp binary release found".to_string())?;

        let (selected_assets, resolved_backend) =
            select_release_assets(&release.assets, &hw.os, &hw.arch, &backend)?;

        if self.binary_path().is_some()
            && let Some(meta) = self.read_metadata()
            && meta.version == release.tag_name
            && meta.backend == resolved_backend
        {
            emit_progress(app, "ready", "Already up to date", 0, None);
            return Ok(self.status());
        }

        self.stop_server();

        let bin_dir = self.runtime_dir.join("bin");
        if bin_dir.exists() {
            let _ = fs::remove_dir_all(&bin_dir);
        }
        fs::create_dir_all(&bin_dir)
            .map_err(|e| format!("Failed to prepare runtime folder: {e}"))?;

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

        let server_bin = find_llama_server_binary(&bin_dir)
            .ok_or_else(|| "Extracted runtime does not contain llama-server binary".to_string())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for bin in [
                Some(server_bin.clone()),
                find_file_recursive(&bin_dir, "llama-tts"),
            ]
            .into_iter()
            .flatten()
            {
                if let Ok(meta) = fs::metadata(&bin) {
                    let mut perms = meta.permissions();
                    perms.set_mode(0o755);
                    let _ = fs::set_permissions(&bin, perms);
                }
            }
        }

        let rel_path = server_bin
            .strip_prefix(&self.runtime_dir)
            .unwrap_or(&server_bin)
            .to_string_lossy()
            .to_string();

        let metadata = RuntimeMetadata {
            version: release.tag_name.clone(),
            backend: resolved_backend,
            binary_rel_path: rel_path,
        };
        let meta_json = serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Failed to serialize runtime metadata: {e}"))?;
        fs::write(self.metadata_path(), meta_json)
            .map_err(|e| format!("Failed to write runtime metadata: {e}"))?;

        emit_progress(
            app,
            "ready",
            "Runtime installed",
            total_size,
            Some(total_size),
        );

        Ok(self.status())
    }

    pub async fn start_model(
        &self,
        model_id: &str,
        entry_gguf_path: &Path,
        ctx_size: u32,
        gpu_layers: &str,
    ) -> Result<RuntimeInfo, String> {
        let bin = self
            .binary_path()
            .ok_or_else(|| "Local inference runtime is not installed yet.".to_string())?;

        if !entry_gguf_path.exists() {
            return Err(format!(
                "Model file not found: {}",
                entry_gguf_path.display()
            ));
        }

        self.stop_server();

        let port = pick_free_port()?;
        let bin_dir = bin.parent().unwrap_or(&self.runtime_dir);

        let mut cmd = Command::new(&bin);
        cmd.current_dir(bin_dir)
            .args([
                "-m",
                &entry_gguf_path.to_string_lossy(),
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--ctx-size",
                &ctx_size.to_string(),
                "-ngl",
                gpu_layers,
                "--jinja",
                "--no-webui",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch llama-server: {e}"))?;

        {
            let mut guard = self.active.lock();
            *guard = Some(RunningServer {
                child,
                port,
                model_id: model_id.to_string(),
            });
        }

        // Poll /health until ready or timeout (large MoE models can take ~30-60s to map)
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(2))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        let health_url = format!("http://127.0.0.1:{port}/health");
        let start = Instant::now();

        loop {
            if start.elapsed() > Duration::from_secs(90) {
                self.stop_server();
                return Err("Timed out waiting for local model server to load.".to_string());
            }

            {
                let mut guard = self.active.lock();
                if let Some(srv) = guard.as_mut() {
                    if let Ok(Some(exit_status)) = srv.child.try_wait() {
                        *guard = None;
                        return Err(format!(
                            "Model server exited unexpectedly ({exit_status}). The model may exceed available GPU/system memory."
                        ));
                    }
                } else {
                    return Err("Model loading was cancelled.".to_string());
                }
            }

            if let Ok(resp) = client.get(&health_url).send().await
                && resp.status().is_success()
            {
                break;
            }

            tokio::time::sleep(Duration::from_millis(350)).await;
        }

        Ok(self.status())
    }
}

impl Drop for RuntimeManager {
    fn drop(&mut self) {
        self.stop_server();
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
        "runtime:progress",
        RuntimeProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            downloaded_bytes,
            total_bytes,
            percent,
        },
    );
}

fn pick_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to allocate local port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read local port: {e}"))?
        .port();
    Ok(port)
}

fn select_release_assets<'a>(
    assets: &'a [GithubAsset],
    os: &str,
    arch: &str,
    backend: &str,
) -> Result<(Vec<&'a GithubAsset>, String), String> {
    let arch_tag = match arch {
        "aarch64" => "arm64",
        _ => "x64",
    };

    match os {
        "macos" => {
            let needle = format!("bin-macos-{arch_tag}.");
            let main = assets
                .iter()
                .find(|a| a.name.starts_with("llama-") && a.name.contains(&needle))
                .ok_or_else(|| format!("No macOS {arch_tag} binary found in llama.cpp release"))?;
            let resolved = if arch_tag == "arm64" { "metal" } else { "cpu" };
            Ok((vec![main], resolved.to_string()))
        }
        "windows" => {
            if backend == "cuda"
                && arch_tag == "x64"
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("llama-")
                        && a.name.contains("bin-win-cuda-12.")
                        && a.name.ends_with("-x64.zip")
                })
            {
                let mut picked = vec![main];
                if let Some(cudart) = assets.iter().find(|a| {
                    a.name.starts_with("cudart-")
                        && a.name.contains("win-cuda-12.")
                        && a.name.ends_with("-x64.zip")
                }) {
                    picked.push(cudart);
                }
                return Ok((picked, "cuda".to_string()));
            }

            if (backend == "vulkan" || backend == "cuda")
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("llama-")
                        && a.name.contains(&format!("bin-win-vulkan-{arch_tag}.zip"))
                })
            {
                return Ok((vec![main], "vulkan".to_string()));
            }

            let main = assets
                .iter()
                .find(|a| {
                    a.name.starts_with("llama-")
                        && a.name.contains(&format!("bin-win-cpu-{arch_tag}.zip"))
                })
                .ok_or_else(|| "No Windows binary found in llama.cpp release".to_string())?;
            Ok((vec![main], "cpu".to_string()))
        }
        "linux" => {
            if backend == "cuda"
                && arch_tag == "x64"
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("llama-")
                        && a.name.contains("bin-ubuntu-cuda-12.")
                        && a.name.ends_with("-x64.tar.gz")
                })
            {
                let mut picked = vec![main];
                if let Some(cudart) = assets.iter().find(|a| {
                    a.name.starts_with("cudart-")
                        && a.name.contains("ubuntu-cuda-12.")
                        && a.name.ends_with("-x64.tar.gz")
                }) {
                    picked.push(cudart);
                }
                return Ok((picked, "cuda".to_string()));
            }

            if (backend == "vulkan" || backend == "cuda")
                && let Some(main) = assets.iter().find(|a| {
                    a.name.starts_with("llama-")
                        && a.name
                            .contains(&format!("bin-ubuntu-vulkan-{arch_tag}.tar.gz"))
                })
            {
                return Ok((vec![main], "vulkan".to_string()));
            }

            let main = assets
                .iter()
                .find(|a| {
                    a.name.starts_with("llama-")
                        && a.name.contains(&format!("bin-ubuntu-{arch_tag}.tar.gz"))
                })
                .ok_or_else(|| "No Linux binary found in llama.cpp release".to_string())?;
            Ok((vec![main], "cpu".to_string()))
        }
        other => Err(format!("Unsupported operating system: {other}")),
    }
}

pub(crate) fn extract_archive(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let name = archive_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();

    if name.ends_with(".zip") {
        let file =
            fs::File::open(archive_path).map_err(|e| format!("Failed to open zip archive: {e}"))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Zip entry error: {e}"))?;
            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };
            let out_path = dest_dir.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&out_path).map_err(|e| format!("mkdir failed: {e}"))?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
                }
                let mut out_file =
                    fs::File::create(&out_path).map_err(|e| format!("create file failed: {e}"))?;
                io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("extract write failed: {e}"))?;
            }
        }
        Ok(())
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let file = fs::File::open(archive_path)
            .map_err(|e| format!("Failed to open tar.gz archive: {e}"))?;
        let gz = GzDecoder::new(file);
        let mut archive = Archive::new(gz);
        archive
            .unpack(dest_dir)
            .map_err(|e| format!("Failed to unpack tar.gz archive: {e}"))?;
        Ok(())
    } else {
        Err(format!("Unsupported archive format: {name}"))
    }
}

fn find_llama_server_binary(dir: &Path) -> Option<PathBuf> {
    let target_name = if cfg!(target_os = "windows") {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    find_file_recursive(dir, target_name)
}

pub(crate) fn find_file_recursive(dir: &Path, filename: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path.file_name().and_then(|s| s.to_str()) == Some(filename) {
                return Some(path);
            }
        } else if path.is_dir()
            && let Some(found) = find_file_recursive(&path, filename)
        {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    #[test]
    fn extract_archive_unpacks_zip_and_skips_escaping_paths() {
        let dir = tempfile::tempdir().unwrap();
        let archive_path = dir.path().join("runtime.zip");
        let payload = "llama".repeat(1000);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let mut writer = ZipWriter::new(fs::File::create(&archive_path).unwrap());
        for name in ["bin/llama-server.exe", "../escaped.txt"] {
            writer.start_file(name, options).unwrap();
            writer.write_all(payload.as_bytes()).unwrap();
        }
        writer.finish().unwrap();

        let dest = dir.path().join("out");
        fs::create_dir_all(&dest).unwrap();
        extract_archive(&archive_path, &dest).unwrap();

        let extracted = find_file_recursive(&dest, "llama-server.exe").unwrap();
        assert_eq!(fs::read_to_string(extracted).unwrap(), payload);
        assert!(!dir.path().join("escaped.txt").exists());
    }
}

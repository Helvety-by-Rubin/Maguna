//! Shared install steps for the downloaded engines (llama.cpp and stable-diffusion.cpp).
//!
//! A new engine is downloaded, verified, and extracted in a staging folder. The installed engine
//! is only replaced once the new one is complete.

use crate::runtime::extract_archive;
use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RENAME_ATTEMPTS: u32 = 10;

#[derive(Debug, Deserialize)]
pub(crate) struct GithubRelease {
    pub tag_name: String,
    pub assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
    pub digest: Option<String>,
}

pub(crate) fn bin_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("bin")
}

fn previous_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("bin.previous")
}

fn staging_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("staging")
}

/// Restores the previous engine if the app was closed halfway through a replacement.
pub(crate) fn recover_interrupted_install(runtime_dir: &Path) {
    let bin = bin_dir(runtime_dir);
    let previous = previous_dir(runtime_dir);
    if !bin.exists() && previous.exists() {
        let _ = fs::rename(previous, bin);
    }
}

/// Downloads, verifies, and extracts all assets. Returns the folder with the extracted engine.
/// The staging folder is removed on failure; the installed engine is never touched.
pub(crate) async fn stage_assets(
    client: &reqwest::Client,
    runtime_dir: &Path,
    assets: &[&GithubAsset],
    progress: &(impl Fn(&str, &str, u64, Option<u64>) + Sync),
) -> Result<PathBuf, String> {
    let staging = staging_dir(runtime_dir);
    if staging.exists() {
        fs::remove_dir_all(&staging)
            .map_err(|e| format!("Failed to clear engine staging folder: {e}"))?;
    }
    let result = download_and_extract(client, &staging, assets, progress).await;
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

async fn download_and_extract(
    client: &reqwest::Client,
    staging: &Path,
    assets: &[&GithubAsset],
    progress: &(impl Fn(&str, &str, u64, Option<u64>) + Sync),
) -> Result<PathBuf, String> {
    let staged_bin = staging.join("bin");
    fs::create_dir_all(&staged_bin)
        .map_err(|e| format!("Failed to prepare engine staging folder: {e}"))?;

    let total_size: u64 = assets.iter().map(|a| a.size).sum();
    let mut downloaded: u64 = 0;

    for asset in assets {
        let expected = expected_sha256(asset)?;
        let archive_path = staging.join(&asset.name);
        let message = format!("Downloading {}...", asset.name);
        progress("downloading", &message, downloaded, Some(total_size));

        let resp = client
            .get(&asset.browser_download_url)
            .send()
            .await
            .map_err(|e| format!("Download failed for {}: {e}", asset.name))?
            .error_for_status()
            .map_err(|e| format!("HTTP error for {}: {e}", asset.name))?;

        let mut file = fs::File::create(&archive_path)
            .map_err(|e| format!("Failed to create archive file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut stream = resp.bytes_stream();
        let mut last_emit = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| format!("Stream error: {e}"))?;
            file.write_all(&chunk)
                .map_err(|e| format!("Write error: {e}"))?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(120) {
                progress("downloading", &message, downloaded, Some(total_size));
                last_emit = Instant::now();
            }
        }
        drop(file);

        if hasher.finalize().as_slice() != expected.as_slice() {
            return Err(format!(
                "Checksum mismatch for {}. The download was discarded.",
                asset.name
            ));
        }

        progress(
            "extracting",
            &format!("Extracting {}...", asset.name),
            downloaded,
            Some(total_size),
        );
        extract_archive(&archive_path, &staged_bin)?;
        let _ = fs::remove_file(&archive_path);
    }

    Ok(staged_bin)
}

fn expected_sha256(asset: &GithubAsset) -> Result<[u8; 32], String> {
    asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .and_then(parse_sha256)
        .ok_or_else(|| {
            format!(
                "No valid SHA-256 checksum is published for {}. It was not installed.",
                asset.name
            )
        })
}

fn parse_sha256(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Replaces the installed engine with the staged one, restoring the old one if that fails.
/// Processes using the installed engine must be stopped first.
pub(crate) async fn activate_staged(runtime_dir: &Path) -> Result<(), String> {
    let bin = bin_dir(runtime_dir);
    let previous = previous_dir(runtime_dir);
    let staging = staging_dir(runtime_dir);

    recover_interrupted_install(runtime_dir);
    let result = async {
        if previous.exists() {
            fs::remove_dir_all(&previous)?;
        }
        if bin.exists() {
            rename_with_retry(&bin, &previous).await?;
        }
        if let Err(e) = rename_with_retry(&staging.join("bin"), &bin).await {
            if previous.exists() {
                rename_with_retry(&previous, &bin).await?;
            }
            return Err(e);
        }
        Ok(())
    }
    .await;

    let _ = fs::remove_dir_all(&staging);
    result.map_err(|e: io::Error| format!("Failed to replace the installed engine: {e}"))?;
    let _ = fs::remove_dir_all(&previous);
    Ok(())
}

/// Windows can briefly lock files after a process exits or while a virus scanner reads them.
async fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Err(_) if attempt < RENAME_ATTEMPTS && from.exists() => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn engine_zip() -> Vec<u8> {
        let mut writer = ZipWriter::new(io::Cursor::new(Vec::new()));
        writer
            .start_file("engine.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"new").unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn sha256_digest(bytes: &[u8]) -> String {
        let hex: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("sha256:{hex}")
    }

    /// Serves one request, announcing the full length but sending only `sent` bytes.
    fn serve_once(body: Vec<u8>, sent: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/engine.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.ends_with(b"\r\n\r\n") {
                let n = socket.read(&mut buf).unwrap();
                request.extend_from_slice(&buf[..n]);
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all(head.as_bytes()).unwrap();
            socket.write_all(&body[..sent]).unwrap();
        });
        url
    }

    fn asset(url: String, digest: Option<String>) -> GithubAsset {
        GithubAsset {
            name: "engine.zip".to_string(),
            browser_download_url: url,
            size: 1,
            digest,
        }
    }

    fn runtime_with_old_engine() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(bin_dir(dir.path())).unwrap();
        fs::write(bin_dir(dir.path()).join("engine.txt"), "old").unwrap();
        dir
    }

    fn installed(dir: &Path) -> String {
        fs::read_to_string(bin_dir(dir).join("engine.txt")).unwrap()
    }

    async fn stage(dir: &Path, asset: &GithubAsset) -> Result<PathBuf, String> {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        stage_assets(&client, dir, &[asset], &|_, _, _, _| {}).await
    }

    #[tokio::test]
    async fn verified_engine_replaces_old_one() {
        let dir = runtime_with_old_engine();
        let body = engine_zip();
        let digest = sha256_digest(&body);
        let len = body.len();
        let asset = asset(serve_once(body, len), Some(digest));

        stage(dir.path(), &asset).await.unwrap();
        assert_eq!(installed(dir.path()), "old");
        activate_staged(dir.path()).await.unwrap();

        assert_eq!(installed(dir.path()), "new");
        assert!(!staging_dir(dir.path()).exists());
        assert!(!previous_dir(dir.path()).exists());
    }

    #[tokio::test]
    async fn failed_downloads_keep_old_engine() {
        let body = engine_zip();
        let len = body.len();
        let good = sha256_digest(&body);
        let cases = [
            (len, Some(sha256_digest(b"other")), "Checksum mismatch"),
            (len / 2, Some(good), "Stream error"),
            (len, None, "No valid SHA-256"),
        ];
        for (sent, digest, expected) in cases {
            let dir = runtime_with_old_engine();
            let asset = asset(serve_once(body.clone(), sent), digest);
            let error = stage(dir.path(), &asset).await.unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert_eq!(installed(dir.path()), "old");
            assert!(!staging_dir(dir.path()).exists());
        }
    }

    #[tokio::test]
    async fn failed_replacement_restores_old_engine() {
        let dir = runtime_with_old_engine();
        assert!(activate_staged(dir.path()).await.is_err());
        assert_eq!(installed(dir.path()), "old");
    }

    #[test]
    fn interrupted_replacement_is_recovered() {
        let dir = runtime_with_old_engine();
        fs::rename(bin_dir(dir.path()), previous_dir(dir.path())).unwrap();
        recover_interrupted_install(dir.path());
        assert_eq!(installed(dir.path()), "old");
    }
}

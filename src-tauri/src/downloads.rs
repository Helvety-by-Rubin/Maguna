use crate::catalog::{CatalogModel, model_dir};
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub model_id: String,
    pub file_index: usize,
    pub total_files: usize,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub speed_bytes_per_sec: f64,
    pub status: String, // "downloading" | "completed" | "cancelled" | "error"
    pub error: Option<String>,
}

pub struct DownloadManager {
    active: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            active: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn is_downloading(&self, model_id: &str) -> bool {
        self.active.lock().contains_key(model_id)
    }

    pub fn is_any_downloading(&self) -> bool {
        !self.active.lock().is_empty()
    }

    pub fn cancel(&self, model_id: &str) -> bool {
        if let Some(token) = self.active.lock().remove(model_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub fn start_download(
        &self,
        app: AppHandle,
        models_root: std::path::PathBuf,
        model: CatalogModel,
    ) -> Result<(), String> {
        if model.files.is_empty() {
            return Err("This model has no downloadable files.".to_string());
        }

        let token = CancellationToken::new();
        {
            let mut guard = self.active.lock();
            if guard.contains_key(&model.id) {
                return Err("Download already in progress for this model.".to_string());
            }
            guard.insert(model.id.clone(), token.clone());
        }

        let active_map = self.active.clone();
        tauri::async_runtime::spawn(async move {
            let result = download_model_files(&app, &models_root, &model, token.clone()).await;
            active_map.lock().remove(&model.id);

            match result {
                Ok(()) => {
                    let total_bytes: u64 = model.files.iter().map(|f| f.size_bytes).sum();
                    let _ = app.emit(
                        "download:progress",
                        DownloadProgressEvent {
                            model_id: model.id.clone(),
                            file_index: model.files.len(),
                            total_files: model.files.len(),
                            filename: String::new(),
                            downloaded_bytes: total_bytes,
                            total_bytes,
                            percent: 100.0,
                            speed_bytes_per_sec: 0.0,
                            status: "completed".to_string(),
                            error: None,
                        },
                    );
                }
                Err(err) => {
                    let status = if token.is_cancelled() {
                        "cancelled"
                    } else {
                        "error"
                    };
                    let _ = app.emit(
                        "download:progress",
                        DownloadProgressEvent {
                            model_id: model.id.clone(),
                            file_index: 0,
                            total_files: model.files.len(),
                            filename: String::new(),
                            downloaded_bytes: 0,
                            total_bytes: model.files.iter().map(|f| f.size_bytes).sum(),
                            percent: 0.0,
                            speed_bytes_per_sec: 0.0,
                            status: status.to_string(),
                            error: if token.is_cancelled() {
                                None
                            } else {
                                Some(err)
                            },
                        },
                    );
                }
            }
        });

        Ok(())
    }
}

async fn download_model_files(
    app: &AppHandle,
    models_root: &Path,
    model: &CatalogModel,
    token: CancellationToken,
) -> Result<(), String> {
    let dir = model_dir(models_root, &model.id);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create model folder: {e}"))?;

    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "Maguna/",
            env!("CARGO_PKG_VERSION"),
            " (Helvety by Rubin)"
        ))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let total_files = model.files.len();
    let mut prior_completed_bytes: u64 = 0;

    // Resolve total expected bytes across all shards
    let mut expected_sizes: Vec<u64> = model.files.iter().map(|f| f.size_bytes).collect();
    for (idx, file_spec) in model.files.iter().enumerate() {
        let final_path = dir.join(&file_spec.filename);
        if final_path.exists()
            && let Ok(meta) = fs::metadata(&final_path)
        {
            expected_sizes[idx] = meta.len();
        }
    }
    let mut grand_total: u64 = expected_sizes.iter().sum();

    for (idx, file_spec) in model.files.iter().enumerate() {
        if token.is_cancelled() {
            return Err("Cancelled".to_string());
        }

        let final_path = dir.join(&file_spec.filename);
        if final_path.exists() {
            prior_completed_bytes += expected_sizes[idx];
            continue;
        }

        let part_path = dir.join(format!("{}.part", file_spec.filename));
        let mut existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

        let initial_done = prior_completed_bytes + existing_len;
        let initial_pct = if grand_total > 0 {
            ((initial_done as f64 / grand_total as f64) * 100.0).min(99.9)
        } else {
            0.0
        };
        let _ = app.emit(
            "download:progress",
            DownloadProgressEvent {
                model_id: model.id.clone(),
                file_index: idx + 1,
                total_files,
                filename: file_spec.filename.clone(),
                downloaded_bytes: initial_done,
                total_bytes: grand_total,
                percent: initial_pct,
                speed_bytes_per_sec: 0.0,
                status: "downloading".to_string(),
                error: None,
            },
        );

        let mut req = client.get(&file_spec.url);
        if existing_len > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing_len}-"));
        }

        let mut resp = req
            .send()
            .await
            .map_err(|e| format!("Network error downloading {}: {e}", file_spec.filename))?;

        if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing_len > 0 {
            let _ = fs::remove_file(&part_path);
            existing_len = 0;
            resp =
                client.get(&file_spec.url).send().await.map_err(|e| {
                    format!("Network error downloading {}: {e}", file_spec.filename)
                })?;
        }

        let status = resp.status();
        let (mut file, mut file_downloaded, file_total) =
            if status == reqwest::StatusCode::PARTIAL_CONTENT {
                let remaining = resp.content_length().unwrap_or(0);
                let total = if remaining > 0 {
                    existing_len + remaining
                } else {
                    expected_sizes[idx]
                };
                let f = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&part_path)
                    .map_err(|e| format!("Failed to reopen partial file: {e}"))?;
                (f, existing_len, total)
            } else if status.is_success() {
                let total = resp.content_length().unwrap_or(expected_sizes[idx]);
                let f = fs::File::create(&part_path)
                    .map_err(|e| format!("Failed to create partial file: {e}"))?;
                (f, 0u64, total)
            } else {
                return Err(format!(
                    "HTTP {} while downloading {}",
                    status.as_u16(),
                    file_spec.filename
                ));
            };

        if file_total > 0 && file_total != expected_sizes[idx] {
            grand_total = grand_total
                .saturating_sub(expected_sizes[idx])
                .saturating_add(file_total);
            expected_sizes[idx] = file_total;
        }

        let mut stream = resp.bytes_stream();
        let mut last_emit = Instant::now();
        let mut window_start = Instant::now();
        let mut window_bytes: u64 = 0;

        loop {
            tokio::select! {
                _ = token.cancelled() => {
                    return Err("Cancelled".to_string());
                }
                next_chunk = stream.next() => {
                    match next_chunk {
                        Some(Ok(chunk)) => {
                            file.write_all(&chunk)
                                .map_err(|e| format!("Disk write error: {e}"))?;
                            let n = chunk.len() as u64;
                            file_downloaded += n;
                            window_bytes += n;

                            if last_emit.elapsed() >= Duration::from_millis(150) {
                                let elapsed = window_start.elapsed().as_secs_f64().max(0.05);
                                let speed = window_bytes as f64 / elapsed;
                                if elapsed >= 1.5 {
                                    window_start = Instant::now();
                                    window_bytes = 0;
                                }
                                let total_done = prior_completed_bytes + file_downloaded;
                                let pct = if grand_total > 0 {
                                    ((total_done as f64 / grand_total as f64) * 100.0).min(99.9)
                                } else {
                                    0.0
                                };
                                let _ = app.emit(
                                    "download:progress",
                                    DownloadProgressEvent {
                                        model_id: model.id.clone(),
                                        file_index: idx + 1,
                                        total_files,
                                        filename: file_spec.filename.clone(),
                                        downloaded_bytes: total_done,
                                        total_bytes: grand_total,
                                        percent: pct,
                                        speed_bytes_per_sec: speed,
                                        status: "downloading".to_string(),
                                        error: None,
                                    },
                                );
                                last_emit = Instant::now();
                            }
                        }
                        Some(Err(e)) => {
                            return Err(format!("Download interrupted: {e}"));
                        }
                        None => break,
                    }
                }
            }
        }

        file.flush().map_err(|e| format!("Flush error: {e}"))?;
        drop(file);
        fs::rename(&part_path, &final_path)
            .map_err(|e| format!("Failed to finalize model file: {e}"))?;
        prior_completed_bytes += file_downloaded;
    }

    Ok(())
}

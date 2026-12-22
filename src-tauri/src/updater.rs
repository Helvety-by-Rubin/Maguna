use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;

const STARTUP_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const RETRY_INTERVAL: Duration = Duration::from_secs(15 * 60);
const NETWORK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateStatus {
    Idle,
    /// `manual` is set when this copy cannot replace itself and the user has to
    /// download the new version.
    Available {
        version: String,
        manual: bool,
    },
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    /// Downloaded and verified, but not installed yet.
    Ready {
        version: String,
    },
    Installing {
        version: String,
    },
}

impl UpdateStatus {
    /// True once the user has started an update, so a check must not replace it.
    fn in_progress(&self) -> bool {
        matches!(
            self,
            Self::Downloading { .. } | Self::Ready { .. } | Self::Installing { .. }
        )
    }
}

struct Inner {
    status: UpdateStatus,
    update: Option<Update>,
    package: Option<Arc<Vec<u8>>>,
}

pub struct UpdateState {
    inner: Mutex<Inner>,
}

impl UpdateState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                status: UpdateStatus::Idle,
                update: None,
                package: None,
            }),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.inner.lock().status.clone()
    }
}

fn set_status(app: &AppHandle, status: UpdateStatus) {
    app.state::<UpdateState>().inner.lock().status = status.clone();
    let _ = app.emit("app-update:status", status);
}

/// Checks for updates shortly after launch and then periodically, unless the
/// user turned automatic checks off.
pub fn start_background_checks(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            let enabled = app
                .state::<AppState>()
                .storage
                .load_settings()
                .check_for_updates;
            let failed = enabled && check(&app).await.is_err();
            tokio::time::sleep(if failed {
                RETRY_INTERVAL
            } else {
                CHECK_INTERVAL
            })
            .await;
        }
    });
}

pub async fn check(app: &AppHandle) -> Result<UpdateStatus, String> {
    let current = app.state::<UpdateState>().status();
    if current.in_progress() {
        return Ok(current);
    }

    let found = find_update(app).await.map_err(|error| {
        log::warn!("Update check failed: {error}");
        "Could not check for updates. Try again later.".to_string()
    })?;

    let status = {
        let state = app.state::<UpdateState>();
        let mut inner = state.inner.lock();
        if inner.status.in_progress() {
            return Ok(inner.status.clone());
        }
        inner.status = match &found {
            Some(update) => UpdateStatus::Available {
                version: update.version.clone(),
                manual: !can_self_update(app),
            },
            None => UpdateStatus::Idle,
        };
        inner.update = found;
        inner.status.clone()
    };
    let _ = app.emit("app-update:status", status.clone());
    Ok(status)
}

async fn find_update(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let exiting = app.clone();
    app.updater_builder()
        .configure_client(|client| {
            client
                .connect_timeout(NETWORK_TIMEOUT)
                .read_timeout(NETWORK_TIMEOUT)
        })
        // Windows only: runs right before the installer starts and the app exits.
        .on_before_exit(move || {
            exiting.state::<AppState>().stop_all();
            exiting.cleanup_before_exit();
        })
        .build()?
        .check()
        .await
}

/// Only installed copies can be replaced in place: not development builds, the
/// Windows portable ZIP, or a Linux binary outside its AppImage.
fn can_self_update(app: &AppHandle) -> bool {
    if tauri::is_dev() {
        return false;
    }
    #[cfg(target_os = "linux")]
    return app.env().appimage.is_some();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        if !cfg!(windows) {
            return true;
        }
        // The installer puts the uninstaller next to the executable.
        std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file())
    }
}

/// Downloads the available update if needed, then installs it and restarts.
/// A downloaded update is kept, so a blocked restart can be retried.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let (update, package) = {
        let state = app.state::<UpdateState>();
        let mut inner = state.inner.lock();
        let update = inner
            .update
            .clone()
            .ok_or_else(|| "No update is available.".to_string())?;
        let version = update.version.clone();
        match &inner.status {
            UpdateStatus::Available { manual: false, .. } => {
                inner.status = UpdateStatus::Downloading {
                    version,
                    percent: None,
                };
            }
            UpdateStatus::Ready { .. } => inner.status = UpdateStatus::Installing { version },
            UpdateStatus::Available { manual: true, .. } => {
                return Err(
                    "This copy cannot update itself. Download the new version instead.".to_string(),
                );
            }
            _ => return Ok(()),
        }
        (update, inner.package.clone())
    };
    let _ = app.emit("app-update:status", app.state::<UpdateState>().status());

    let package = match package {
        Some(package) => package,
        None => download(app, &update).await?,
    };

    let worker = app.clone();
    let version = update.version.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        install_package(&worker, &update, package.as_slice())
    })
    .await
    .unwrap_or_else(|error| Err(format!("Could not install the update: {error}")));

    if result.is_err() {
        set_status(app, UpdateStatus::Ready { version });
    }
    result
}

async fn download(app: &AppHandle, update: &Update) -> Result<Arc<Vec<u8>>, String> {
    let version = update.version.clone();
    let mut received = 0u64;
    let mut shown = None;
    let result = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let percent = download_percent(received, total);
                if percent != shown {
                    shown = percent;
                    set_status(
                        app,
                        UpdateStatus::Downloading {
                            version: version.clone(),
                            percent,
                        },
                    );
                }
            },
            || {},
        )
        .await;

    match result {
        Ok(bytes) => {
            let package = Arc::new(bytes);
            app.state::<UpdateState>().inner.lock().package = Some(package.clone());
            set_status(
                app,
                UpdateStatus::Installing {
                    version: update.version.clone(),
                },
            );
            Ok(package)
        }
        Err(error) => {
            log::error!("Update download failed: {error}");
            set_status(
                app,
                UpdateStatus::Available {
                    version: update.version.clone(),
                    manual: false,
                },
            );
            Err("Could not download the update. Try again.".to_string())
        }
    }
}

fn download_percent(received: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    u8::try_from(received.saturating_mul(100) / total)
        .ok()
        .map(|percent| percent.min(100))
}

/// Exits the process on Windows, where the installer restarts the app.
fn install_package(app: &AppHandle, update: &Update, package: &[u8]) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.jobs.is_busy() || state.downloads.is_any_downloading() {
        return Err(
            "Maguna is still working. Wait for it to finish or stop it, then restart to update."
                .to_string(),
        );
    }

    update.install(package).map_err(|error| {
        log::error!("Update installation failed: {error}");
        "Could not install the update.".to_string()
    })?;
    state.stop_all();
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_needs_a_known_size() {
        assert_eq!(download_percent(10, None), None);
        assert_eq!(download_percent(10, Some(0)), None);
    }

    #[test]
    fn percent_is_rounded_down_and_capped() {
        assert_eq!(download_percent(0, Some(300)), Some(0));
        assert_eq!(download_percent(299, Some(300)), Some(99));
        assert_eq!(download_percent(310, Some(300)), Some(100));
    }

    #[test]
    fn checks_do_not_replace_a_started_update() {
        let version = "1.0.0".to_string();
        assert!(!UpdateStatus::Idle.in_progress());
        assert!(
            !UpdateStatus::Available {
                version: version.clone(),
                manual: false
            }
            .in_progress()
        );
        assert!(UpdateStatus::Ready { version }.in_progress());
    }

    #[test]
    fn status_matches_the_frontend_shape() {
        let status = UpdateStatus::Available {
            version: "1.0.0".to_string(),
            manual: true,
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({ "state": "available", "version": "1.0.0", "manual": true })
        );
    }
}

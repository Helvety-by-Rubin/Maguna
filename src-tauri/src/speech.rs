use crate::catalog::{CatalogModel, ModelCapability, resolve_installed_entry, resolve_role_file};
use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechRequest {
    pub model_id: String,
    pub text: String,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub speaker_file: Option<String>,
    pub speaker_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechRecord {
    pub id: String,
    pub model_id: String,
    pub model_name: String,
    pub text: String,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub file_path: String,
    pub elapsed_ms: u64,
    pub created_at: String,
}

pub struct SpeechManager {
    output_dir: PathBuf,
    index_path: PathBuf,
    active: Arc<Mutex<Option<Child>>>,
}

impl SpeechManager {
    pub fn new(app_data_dir: &Path) -> Self {
        let output_dir = app_data_dir.join("outputs").join("speech");
        let _ = fs::create_dir_all(&output_dir);
        let index_path = output_dir.join("index.json");
        Self {
            output_dir,
            index_path,
            active: Arc::new(Mutex::new(None)),
        }
    }

    pub fn list(&self) -> Vec<SpeechRecord> {
        let Ok(raw) = fs::read_to_string(&self.index_path) else {
            return Vec::new();
        };
        let records: Vec<SpeechRecord> = serde_json::from_str(&raw).unwrap_or_default();
        records
            .into_iter()
            .filter(|r| Path::new(&r.file_path).exists())
            .collect()
    }

    fn save_index(&self, records: &[SpeechRecord]) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.output_dir);
        let json = serde_json::to_string_pretty(records)
            .map_err(|e| format!("Failed to serialize speech index: {e}"))?;
        fs::write(&self.index_path, json).map_err(|e| format!("Failed to write speech index: {e}"))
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

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }

    pub async fn synthesize(
        &self,
        tts_bin: &Path,
        models_root: &Path,
        model: &CatalogModel,
        req: SpeechRequest,
        gpu_backend: &str,
    ) -> Result<SpeechRecord, String> {
        if model.capability != ModelCapability::Speech {
            return Err("Selected model is not a speech synthesis model.".to_string());
        }

        let text = req.text.trim().to_string();
        if text.is_empty() {
            return Err("Enter text to synthesize.".to_string());
        }

        let model_path = resolve_role_file(models_root, model, "model")
            .or_else(|| resolve_installed_entry(models_root, model))
            .ok_or_else(|| "Speech model weights are not downloaded yet.".to_string())?;
        let mmproj_path = resolve_role_file(models_root, model, "mmproj");

        let _ = fs::create_dir_all(&self.output_dir);
        let id = Uuid::new_v4().to_string();
        let out_path = self.output_dir.join(format!("{id}.wav"));

        let bin = tts_bin.to_path_buf();
        let bin_dir = bin
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.output_dir.clone());
        let active_slot = self.active.clone();

        // Kokoro 82M is faster than real-time on CPU and avoids contending with a loaded chat LLM
        let ngl = if gpu_backend == "cpu" || model.id.starts_with("kokoro-") {
            "0".to_string()
        } else {
            "99".to_string()
        };

        let voice = req.voice.filter(|v| !v.trim().is_empty());
        let language = req.language.filter(|l| !l.trim().is_empty());
        let speaker_file = req.speaker_file.filter(|s| !s.trim().is_empty());
        let speaker_text = req.speaker_text.filter(|s| !s.trim().is_empty());

        let voice_arg = voice.clone();
        let lang_arg = language.clone();
        let out_path_clone = out_path.clone();
        let text_clone = text.clone();

        let started = Instant::now();

        let status_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let mut cmd = Command::new(&bin);
            cmd.current_dir(&bin_dir)
                .arg("-m")
                .arg(&model_path)
                .arg("-p")
                .arg(&text_clone)
                .arg("--output")
                .arg(&out_path_clone)
                .arg("-ngl")
                .arg(&ngl)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());

            if let Some(mm) = mmproj_path {
                cmd.arg("-mm").arg(mm);
            }
            if let Some(v) = voice_arg {
                cmd.arg("--tts-voice").arg(v);
            }
            if let Some(l) = lang_arg {
                cmd.arg("--tts-lang").arg(l);
            }
            if let Some(ref spk) = speaker_file {
                cmd.arg("--tts-speaker-file").arg(spk);
            }
            if let Some(ref spk_txt) = speaker_text {
                cmd.arg("--tts-speaker-text").arg(spk_txt);
            }

            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch llama-tts: {e}"))?;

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
                    Some(mut c) => c
                        .wait()
                        .map_err(|e| format!("llama-tts wait failed: {e}"))?,
                    None => return Err("Speech synthesis was cancelled.".to_string()),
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
                    format!("llama-tts exited with {exit}")
                } else {
                    format!("llama-tts failed ({exit}): {tail}")
                };
                return Err(detail);
            }

            if !out_path_clone.exists() {
                return Err("llama-tts finished without producing an audio file.".to_string());
            }

            Ok(())
        })
        .await
        .map_err(|e| format!("Speech worker failed: {e}"))?;

        if let Err(err) = status_res {
            let _ = fs::remove_file(&out_path);
            return Err(err);
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        let record = SpeechRecord {
            id,
            model_id: model.id.clone(),
            model_name: model.name.clone(),
            text,
            voice,
            language,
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

impl Drop for SpeechManager {
    fn drop(&mut self) {
        self.abort();
    }
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }
}

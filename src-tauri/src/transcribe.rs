//! Speech to text through a short-lived `llama-server`. The window decodes a recording and sends it
//! as short WAV clips, because the model reads about 30 seconds at a time.

use crate::AppState;
use crate::catalog::{ModelCapability, builtin_catalog, resolve_role_file};
use crate::runtime::LaunchOptions;
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use std::time::Duration;
use tauri::State;
use tauri::ipc::{InvokeBody, Request};

#[tauri::command]
pub async fn start_transcription(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<(), String> {
    let _job = state.jobs.start();
    let model = builtin_catalog()
        .into_iter()
        .find(|m| m.id == model_id && m.capability == ModelCapability::Transcription)
        .ok_or_else(|| format!("Model not found: {model_id}"))?;
    let files = (
        resolve_role_file(&state.models_root, &model, "model"),
        resolve_role_file(&state.models_root, &model, "mmproj"),
    );
    let (Some(entry), Some(mmproj)) = files else {
        return Err("Speech to text model is not downloaded yet.".to_string());
    };
    state.transcriber.require_build(model.min_engine_build)?;

    let gpu_layers = if state.storage.load_settings().gpu_backend == "cpu" {
        "0"
    } else {
        "auto"
    };
    state
        .transcriber
        .start_model(
            &model.id,
            &entry,
            LaunchOptions {
                gpu_layers: gpu_layers.to_string(),
                mmproj: Some(mmproj),
                ..Default::default()
            },
        )
        .await?;
    Ok(())
}

/// Takes one WAV clip as the raw request body and returns its text.
#[tauri::command]
pub async fn transcribe_clip(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<String, String> {
    let _job = state.jobs.start();
    let InvokeBody::Raw(wav) = request.body() else {
        return Err("Expected audio data.".to_string());
    };
    let language = request
        .headers()
        .get("x-language")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let (endpoint, _) = state
        .transcriber
        .active_endpoint()
        .ok_or_else(|| "Transcription was stopped.".to_string())?;

    let clip = Part::bytes(wav.clone())
        .file_name("clip.wav")
        .mime_str("audio/wav")
        .map_err(|e| format!("Failed to prepare audio: {e}"))?;
    let mut form = Form::new().part("file", clip).text("temperature", "0");
    if !language.is_empty() {
        form = form.text("language", language);
    }

    let resp = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?
        .post(format!("{endpoint}/v1/audio/transcriptions"))
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Failed to reach the local speech engine: {e}"))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Speech engine returned HTTP {status}: {body}"));
    }
    parse_transcript(&body)
}

#[tauri::command]
pub fn stop_transcription(state: State<'_, AppState>) {
    state.transcriber.stop_server();
}

fn parse_transcript(body: &str) -> Result<String, String> {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["text"].as_str().map(|text| text.trim().to_string()))
        .ok_or_else(|| "The speech engine sent an unexpected reply.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_is_read_from_the_reply() {
        assert_eq!(
            parse_transcript(r#"{"text":" Grüezi. "}"#).unwrap(),
            "Grüezi."
        );
        assert!(parse_transcript(r#"{"error":"x"}"#).is_err());
        assert!(parse_transcript("").is_err());
    }
}

use crate::storage::{ChatMessage, Conversation};
use crate::tools::{ApprovalManager, ToolCallRecord, execute_tool, openai_tool_definitions};
use chrono::Utc;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const MAX_AGENT_TURNS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatDeltaEvent {
    pub conversation_id: String,
    pub message_id: String,
    pub content_delta: String,
    pub reasoning_delta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatToolEvent {
    pub conversation_id: String,
    pub message_id: String,
    pub tool_call: ToolCallRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatDoneEvent {
    pub conversation_id: String,
    pub message: ChatMessage,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatErrorEvent {
    pub conversation_id: String,
    pub error: String,
}

/// What the loaded model can do, as far as a request depends on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModelTraits {
    pub supports_images: bool,
    pub always_reasons: bool,
}

/// Images are only ever passed as data URLs, so the engine never fetches one from the network.
pub fn is_image_data_url(url: &str) -> bool {
    ["data:image/jpeg;base64,", "data:image/png;base64,"]
        .iter()
        .any(|prefix| url.starts_with(prefix))
}

fn message_content(msg: &ChatMessage, supports_images: bool) -> Value {
    if msg.images.is_empty() {
        return json!(msg.content);
    }
    if !supports_images {
        return json!(format!(
            "{}\n\n[{} attached image(s) left out: the loaded model cannot read images.]",
            msg.content,
            msg.images.len()
        ));
    }
    let mut parts: Vec<Value> = msg
        .images
        .iter()
        .filter(|url| is_image_data_url(url))
        .map(|url| json!({ "type": "image_url", "image_url": { "url": url } }))
        .collect();
    if !msg.content.is_empty() {
        parts.push(json!({ "type": "text", "text": msg.content }));
    }
    json!(parts)
}

pub struct ChatController {
    active_token: Arc<Mutex<Option<CancellationToken>>>,
}

impl ChatController {
    pub fn new() -> Self {
        Self {
            active_token: Arc::new(Mutex::new(None)),
        }
    }

    pub fn abort(&self) -> bool {
        if let Some(token) = self.active_token.lock().take() {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub fn set_token(&self, token: CancellationToken) {
        let mut guard = self.active_token.lock();
        if let Some(prev) = guard.take() {
            prev.cancel();
        }
        *guard = Some(token);
    }

    pub fn clear_token(&self) {
        *self.active_token.lock() = None;
    }
}

pub fn build_system_prompt(
    preset: &str,
    target_language: Option<&str>,
    project_roots: Option<&[String]>,
) -> String {
    match preset {
        "translate" => {
            let lang = target_language.unwrap_or("English");
            format!(
                "You are a precise, natural translator. Translate the user's text into {lang}. \
                 Preserve tone, formatting, and meaning faithfully. Output only the translation \
                 unless the user explicitly asks for notes or alternatives."
            )
        }
        "qa" => "You are Maguna, a concise, accurate, and thoughtful local assistant. \
                 Answer questions clearly and directly. If you are unsure of a fact, say so rather than guessing."
            .to_string(),
        "code" => match project_roots {
            Some(roots) if !roots.is_empty() => {
                let list = roots
                    .iter()
                    .map(|r| format!("- {r}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "You are Maguna, a private local coding assistant running on the user's machine.\n\
                     You have tool access ONLY to the following allowed project folder(s):\n{list}\n\n\
                     Guidelines:\n\
                     - Inspect files with list_directory, find_files, search_files, and read_file before making changes.\n\
                     - Prefer targeted edit_file changes over full write_file overwrites.\n\
                     - Never attempt to access paths outside the allowed project folders.\n\
                     - Write/edit/command tools ask the user for approval before running.\n\
                     - Keep explanations concise and report exact file paths you read or changed."
                )
            }
            _ => "You are Maguna, a private local coding assistant. No project folder is currently mounted for this session, so answer using your knowledge or ask the user to select a project."
                .to_string(),
        },
        _ => "You are Maguna, a helpful, private, locally-run AI assistant. \
              Be clear, direct, and well-structured."
            .to_string(),
    }
}

pub fn derive_title_from_prompt(prompt: &str) -> String {
    let trimmed = prompt.trim().replace('\n', " ");
    let mut title: String = trimmed.chars().take(48).collect();
    if trimmed.chars().count() > 48 {
        title.push('…');
    }
    if title.is_empty() {
        "New conversation".to_string()
    } else {
        title
    }
}

#[derive(Default)]
struct PendingToolCall {
    id: String,
    name: String,
    arguments: String,
}

#[allow(clippy::too_many_arguments)]
pub async fn stream_completion(
    app: &AppHandle,
    approvals: &ApprovalManager,
    endpoint: &str,
    model_id: &str,
    traits: ModelTraits,
    conv: &Conversation,
    project_roots: Option<&[String]>,
    token: CancellationToken,
) -> Result<(ChatMessage, bool), String> {
    let tools_enabled =
        conv.preset == "code" && project_roots.map(|r| !r.is_empty()).unwrap_or(false);
    let system_prompt =
        build_system_prompt(&conv.preset, conv.target_language.as_deref(), project_roots);

    let mut api_messages: Vec<Value> = Vec::with_capacity(conv.messages.len() + 1);
    api_messages.push(json!({
        "role": "system",
        "content": system_prompt,
    }));

    for msg in &conv.messages {
        api_messages.push(json!({
            "role": msg.role,
            "content": message_content(msg, traits.supports_images),
        }));
    }

    let reasoning_effort = if traits.always_reasons && conv.reasoning_effort == "none" {
        "low"
    } else {
        conv.reasoning_effort.as_str()
    };
    let thinking_on = reasoning_effort != "none";
    let (temperature, top_p) = if thinking_on {
        (1.0_f64, 0.95_f64)
    } else if conv.preset == "translate" || conv.preset == "code" {
        (0.3_f64, 0.85_f64)
    } else {
        (0.7_f64, 0.80_f64)
    };

    let client = reqwest::Client::new();
    let url = format!("{endpoint}/v1/chat/completions");
    let message_id = Uuid::new_v4().to_string();

    let mut full_content = String::new();
    let mut full_reasoning = String::new();
    let mut recorded_tools: Vec<ToolCallRecord> = Vec::new();
    let mut total_token_chunks: usize = 0;
    // The engine's own count: one chunk can hold several drafted tokens.
    let mut generated_tokens = 0.0_f64;
    let mut generation_ms = 0.0_f64;
    let started = Instant::now();
    let mut cancelled = false;

    let max_turns = if tools_enabled { MAX_AGENT_TURNS } else { 1 };

    for turn in 0..max_turns {
        if token.is_cancelled() {
            cancelled = true;
            break;
        }

        let mut body = json!({
            "model": model_id,
            "messages": api_messages,
            "stream": true,
            "temperature": temperature,
            "top_p": top_p,
            "reasoning_effort": reasoning_effort,
            "chat_template_kwargs": {
                "enable_thinking": thinking_on,
            }
        });

        if !thinking_on {
            body["presence_penalty"] = json!(0.2);
        }
        if tools_enabled {
            body["tools"] = openai_tool_definitions();
            body["tool_choice"] = json!("auto");
        }

        // The server answers only once the prompt is processed, which can take a while.
        let resp = tokio::select! {
            _ = token.cancelled() => {
                cancelled = true;
                break;
            }
            sent = client.post(&url).json(&body).send() => {
                sent.map_err(|e| format!("Failed to reach local model server: {e}"))?
            }
        };

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = resp.text().await.unwrap_or_default();
            return Err(format!(
                "Local model server returned HTTP {status}: {err_text}"
            ));
        }

        let mut turn_content = String::new();
        let mut sse_buffer = String::new();
        let mut in_inline_think = false;
        let mut pending_calls: BTreeMap<usize, PendingToolCall> = BTreeMap::new();
        let mut stream = resp.bytes_stream();

        if turn > 0 && !full_content.is_empty() && !full_content.ends_with('\n') {
            full_content.push_str("\n\n");
            let _ = app.emit(
                "chat:delta",
                ChatDeltaEvent {
                    conversation_id: conv.id.clone(),
                    message_id: message_id.clone(),
                    content_delta: "\n\n".to_string(),
                    reasoning_delta: String::new(),
                },
            );
        }

        loop {
            tokio::select! {
                _ = token.cancelled() => {
                    cancelled = true;
                    break;
                }
                next_item = stream.next() => {
                    match next_item {
                        Some(Ok(bytes)) => {
                            let text = String::from_utf8_lossy(&bytes);
                            sse_buffer.push_str(&text);

                            while let Some(newline_idx) = sse_buffer.find('\n') {
                                let line = sse_buffer[..newline_idx].trim().to_string();
                                sse_buffer.drain(..=newline_idx);

                                let Some(data) = line.strip_prefix("data:") else {
                                    continue;
                                };
                                let data = data.trim();
                                if data.is_empty() || data == "[DONE]" {
                                    continue;
                                }

                                if let Ok(parsed) = serde_json::from_str::<Value>(data) {
                                    let delta = &parsed["choices"][0]["delta"];
                                    let timings = &parsed["timings"];
                                    if let (Some(n), Some(ms)) = (
                                        timings["predicted_n"].as_f64(),
                                        timings["predicted_ms"].as_f64(),
                                    ) {
                                        generated_tokens += n;
                                        generation_ms += ms;
                                    }

                                    // Accumulate streamed tool_calls
                                    if let Some(arr) = delta.get("tool_calls").and_then(|v| v.as_array()) {
                                        for item in arr {
                                            let idx = item
                                                .get("index")
                                                .and_then(|v| v.as_u64())
                                                .unwrap_or(0) as usize;
                                            let entry = pending_calls.entry(idx).or_default();
                                            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                                                entry.id.push_str(id);
                                            }
                                            if let Some(func) = item.get("function") {
                                                if let Some(n) = func.get("name").and_then(|v| v.as_str()) {
                                                    entry.name.push_str(n);
                                                }
                                                if let Some(a) = func.get("arguments").and_then(|v| v.as_str()) {
                                                    entry.arguments.push_str(a);
                                                }
                                            }
                                        }
                                    }

                                    let mut content_delta = delta
                                        .get("content")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let mut reasoning_delta = delta
                                        .get("reasoning_content")
                                        .or_else(|| delta.get("reasoning"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();

                                    if reasoning_delta.is_empty() && !content_delta.is_empty() {
                                        let (clean_c, clean_r) = split_inline_think(
                                            &content_delta,
                                            &mut in_inline_think,
                                        );
                                        content_delta = clean_c;
                                        reasoning_delta = clean_r;
                                    }

                                    if !content_delta.is_empty() || !reasoning_delta.is_empty() {
                                        total_token_chunks += 1;
                                        turn_content.push_str(&content_delta);
                                        full_content.push_str(&content_delta);
                                        full_reasoning.push_str(&reasoning_delta);

                                        let _ = app.emit(
                                            "chat:delta",
                                            ChatDeltaEvent {
                                                conversation_id: conv.id.clone(),
                                                message_id: message_id.clone(),
                                                content_delta,
                                                reasoning_delta,
                                            },
                                        );
                                    }
                                }
                            }
                        }
                        Some(Err(e)) => {
                            return Err(format!("Stream interrupted: {e}"));
                        }
                        None => break,
                    }
                }
            }
        }

        if cancelled || pending_calls.is_empty() || !tools_enabled {
            break;
        }

        let roots = project_roots.unwrap_or(&[]);
        let mut assistant_tool_calls_json = Vec::new();
        let mut tool_result_messages = Vec::new();

        for (_, tc) in pending_calls {
            if token.is_cancelled() {
                cancelled = true;
                break;
            }
            let call_id = if tc.id.is_empty() {
                format!("call_{}", Uuid::new_v4().simple())
            } else {
                tc.id.clone()
            };
            let args_str = if tc.arguments.trim().is_empty() {
                "{}".to_string()
            } else {
                tc.arguments.clone()
            };

            assistant_tool_calls_json.push(json!({
                "id": call_id,
                "type": "function",
                "function": {
                    "name": tc.name,
                    "arguments": args_str,
                }
            }));

            let running_record = ToolCallRecord {
                id: call_id.clone(),
                name: tc.name.clone(),
                arguments: args_str.clone(),
                output: String::new(),
                status: "running".to_string(),
            };
            let _ = app.emit(
                "chat:tool_event",
                ChatToolEvent {
                    conversation_id: conv.id.clone(),
                    message_id: message_id.clone(),
                    tool_call: running_record,
                },
            );

            let (output, status) =
                execute_tool(app, approvals, &conv.id, roots, &tc.name, &args_str, &token).await;

            let finished_record = ToolCallRecord {
                id: call_id.clone(),
                name: tc.name.clone(),
                arguments: args_str,
                output: output.clone(),
                status,
            };
            recorded_tools.push(finished_record.clone());
            let _ = app.emit(
                "chat:tool_event",
                ChatToolEvent {
                    conversation_id: conv.id.clone(),
                    message_id: message_id.clone(),
                    tool_call: finished_record,
                },
            );

            tool_result_messages.push(json!({
                "role": "tool",
                "tool_call_id": call_id,
                "content": output,
            }));
        }

        if cancelled {
            break;
        }

        api_messages.push(json!({
            "role": "assistant",
            "content": if turn_content.is_empty() { Value::Null } else { json!(turn_content) },
            "tool_calls": assistant_tool_calls_json,
        }));
        api_messages.extend(tool_result_messages);
    }

    let elapsed = started.elapsed().as_secs_f64().max(0.05);
    let tokens_per_sec = if generation_ms > 0.0 {
        Some((generated_tokens / generation_ms * 10_000.0).round() / 10.0)
    } else if total_token_chunks > 0 {
        Some((total_token_chunks as f64 / elapsed * 10.0).round() / 10.0)
    } else {
        None
    };

    let assistant_msg = ChatMessage {
        id: message_id,
        role: "assistant".to_string(),
        content: full_content.trim().to_string(),
        images: Vec::new(),
        reasoning: if full_reasoning.trim().is_empty() {
            None
        } else {
            Some(full_reasoning.trim().to_string())
        },
        model_id: Some(model_id.to_string()),
        tokens_per_sec,
        tool_calls: recorded_tools,
        created_at: Utc::now().to_rfc3339(),
    };

    Ok((assistant_msg, cancelled))
}

fn split_inline_think(chunk: &str, in_think: &mut bool) -> (String, String) {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut rest = chunk;

    while !rest.is_empty() {
        if *in_think {
            if let Some(end_idx) = rest.find("</think>") {
                reasoning.push_str(&rest[..end_idx]);
                rest = &rest[end_idx + "</think>".len()..];
                *in_think = false;
            } else {
                reasoning.push_str(rest);
                break;
            }
        } else if let Some(start_idx) = rest.find("<think>") {
            content.push_str(&rest[..start_idx]);
            rest = &rest[start_idx + "<think>".len()..];
            *in_think = true;
        } else {
            content.push_str(rest);
            break;
        }
    }

    (content, reasoning)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_are_sent_only_to_models_that_read_them() {
        let msg = ChatMessage {
            id: "1".into(),
            role: "user".into(),
            content: "What is this?".into(),
            images: vec![
                "data:image/jpeg;base64,AAAA".into(),
                "https://example.com/a.jpg".into(),
            ],
            reasoning: None,
            model_id: None,
            tokens_per_sec: None,
            tool_calls: Vec::new(),
            created_at: String::new(),
        };
        let parts = message_content(&msg, true);
        assert_eq!(parts.as_array().unwrap().len(), 2);
        assert_eq!(parts[0]["image_url"]["url"], "data:image/jpeg;base64,AAAA");
        assert_eq!(parts[1]["text"], "What is this?");

        let text = message_content(&msg, false);
        assert!(text.as_str().unwrap().contains("left out"));
        assert!(!text.as_str().unwrap().contains("base64"));
    }

    #[test]
    fn inline_think_splitter_separates_reasoning() {
        let mut in_think = false;
        let (c1, r1) = split_inline_think("<think>Step 1", &mut in_think);
        assert!(in_think);
        assert_eq!(c1, "");
        assert_eq!(r1, "Step 1");

        let (c2, r2) = split_inline_think(" done</think>Final answer", &mut in_think);
        assert!(!in_think);
        assert_eq!(r2, " done");
        assert_eq!(c2, "Final answer");
    }
}

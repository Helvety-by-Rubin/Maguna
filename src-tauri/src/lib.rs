mod catalog;
mod chat;
mod downloads;
mod engine_install;
mod hardware;
mod image_gen;
mod jobs;
mod projects;
mod runtime;
mod speech;
mod storage;
mod tools;
mod transcribe;
mod updater;

use catalog::{
    CatalogModel, ModelCapability, ModelCatalogEntry, ModelFileSpec, build_catalog_view,
    delete_model_files, resolve_installed_entry, resolve_role_file,
};
use chat::{
    ChatController, ChatDoneEvent, ChatErrorEvent, ModelTraits, derive_title_from_prompt,
    is_image_data_url, stream_completion,
};
use chrono::Utc;
use downloads::DownloadManager;
use hardware::{HardwareProfile, HardwareTier, detect_hardware, has_room_for_drafting};
use image_gen::{GeneratedImageRecord, ImageGenManager, ImageGenerateRequest, ImageRuntimeInfo};
use jobs::Jobs;
use projects::{Project, normalize_roots};
use runtime::{LaunchOptions, RuntimeInfo, RuntimeManager, RuntimeUpdateStatus, Speculative};
use speech::{SpeechManager, SpeechRecord, SpeechRequest, encode_base64};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use storage::{AppSettings, ChatMessage, Conversation, ConversationSummary, Storage};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;
use tools::ApprovalManager;
use updater::{UpdateState, UpdateStatus};
use uuid::Uuid;

pub struct AppState {
    pub app_data_dir: PathBuf,
    pub models_root: PathBuf,
    pub hardware: HardwareProfile,
    pub runtime: Arc<RuntimeManager>,
    /// Second engine process for speech to text, so the chat model stays loaded.
    pub transcriber: Arc<RuntimeManager>,
    pub image_gen: Arc<ImageGenManager>,
    pub speech: Arc<SpeechManager>,
    pub downloads: Arc<DownloadManager>,
    pub chat: Arc<ChatController>,
    pub approvals: Arc<ApprovalManager>,
    pub storage: Arc<Storage>,
    pub jobs: Jobs,
}

impl AppState {
    /// Stops everything that runs outside the app process.
    fn stop_all(&self) {
        self.approvals.reject_all();
        self.chat.abort();
        self.runtime.stop_server();
        self.transcriber.stop_server();
        self.image_gen.abort();
        self.speech.abort();
    }
}

#[tauri::command]
fn get_hardware_profile(state: State<'_, AppState>) -> HardwareProfile {
    state.hardware.clone()
}

#[tauri::command]
fn get_runtime_status(state: State<'_, AppState>) -> RuntimeInfo {
    state.runtime.status()
}

#[tauri::command]
async fn check_runtime_update(state: State<'_, AppState>) -> Result<RuntimeUpdateStatus, String> {
    let settings = state.storage.load_settings();
    state
        .runtime
        .check_update(&state.hardware, &settings.gpu_backend)
        .await
}

#[tauri::command]
async fn install_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeInfo, String> {
    let _job = state.jobs.start();
    let settings = state.storage.load_settings();
    // Windows cannot replace the engine files while they are in use.
    state.transcriber.stop_server();
    state
        .runtime
        .install_latest(&app, &state.hardware, &settings.gpu_backend)
        .await
}

#[tauri::command]
fn list_models(state: State<'_, AppState>) -> Vec<ModelCatalogEntry> {
    let custom = state.storage.load_custom_models();
    build_catalog_view(&state.models_root, &custom, &state.hardware)
}

#[tauri::command]
fn download_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<(), String> {
    let custom = state.storage.load_custom_models();
    let entry = build_catalog_view(&state.models_root, &custom, &state.hardware)
        .into_iter()
        .find(|e| e.model.id == model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;

    if entry.installed && entry.missing_optional_bytes == 0 {
        return Ok(());
    }

    state
        .downloads
        .start_download(app, state.models_root.clone(), entry.model)
}

#[tauri::command]
fn cancel_download(state: State<'_, AppState>, model_id: String) -> bool {
    state.downloads.cancel(&model_id)
}

#[tauri::command]
fn delete_model(state: State<'_, AppState>, model_id: String) -> Result<(), String> {
    if state.downloads.is_downloading(&model_id) {
        state.downloads.cancel(&model_id);
    }

    if let Some((_, active_id)) = state.runtime.active_endpoint()
        && active_id == model_id
    {
        state.runtime.stop_server();
    }
    if state
        .transcriber
        .active_endpoint()
        .is_some_and(|(_, active_id)| active_id == model_id)
    {
        state.transcriber.stop_server();
    }

    let mut custom = state.storage.load_custom_models();
    if let Some(pos) = custom.iter().position(|m| m.id == model_id) {
        let removed = custom.remove(pos);
        delete_model_files(&state.models_root, &removed)?;
        state.storage.save_custom_models(&custom)?;
        return Ok(());
    }

    if let Some(builtin) = catalog::builtin_catalog()
        .into_iter()
        .find(|m| m.id == model_id)
    {
        delete_model_files(&state.models_root, &builtin)?;
        return Ok(());
    }

    Err(format!("Model not found: {model_id}"))
}

#[tauri::command]
fn import_local_gguf(
    state: State<'_, AppState>,
    file_path: String,
    display_name: Option<String>,
) -> Result<ModelCatalogEntry, String> {
    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err("Selected file does not exist.".to_string());
    }
    if path.extension().and_then(|e| e.to_str()) != Some("gguf") {
        return Err("Only .gguf model files are supported.".to_string());
    }

    let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let approx_mb = (size_bytes / (1024 * 1024)).max(1_024);
    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Local GGUF Model")
        .to_string();
    let name = display_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_name);

    let model = CatalogModel {
        id: format!("local-{}", Uuid::new_v4().simple()),
        name,
        family: "Local".into(),
        capability: ModelCapability::Chat,
        quantization: "GGUF".into(),
        parameters: "Custom".into(),
        license: "Local file".into(),
        release_date: None,
        description: format!("Imported from {}", path.display()),
        tags: vec!["Local File".into()],
        tier: if approx_mb > 16_000 {
            HardwareTier::Heavy
        } else if approx_mb > 6_000 {
            HardwareTier::Balanced
        } else {
            HardwareTier::Light
        },
        min_vram_mb: approx_mb + 1_024,
        min_ram_mb: approx_mb + 2_048,
        supports_hybrid_ram: false,
        supports_reasoning: true,
        default_ctx_size: 16_384,
        repo_id: "local".into(),
        files: Vec::new(),
        is_custom: true,
        speculative: None,
        always_reasons: false,
        min_engine_build: None,
        local_path: Some(file_path),
    };

    let mut custom = state.storage.load_custom_models();
    custom.push(model.clone());
    state.storage.save_custom_models(&custom)?;

    build_catalog_view(&state.models_root, &custom, &state.hardware)
        .into_iter()
        .find(|e| e.model.id == model.id)
        .ok_or_else(|| "Failed to register imported model".to_string())
}

#[tauri::command]
fn add_custom_hf_model(
    state: State<'_, AppState>,
    name: String,
    url: String,
) -> Result<ModelCatalogEntry, String> {
    let trimmed_url = url.trim().to_string();
    if !trimmed_url.starts_with("https://huggingface.co/") || !trimmed_url.contains(".gguf") {
        return Err(
            "Enter a direct Hugging Face .gguf download URL (https://huggingface.co/...)."
                .to_string(),
        );
    }

    let clean_path = trimmed_url.split('?').next().unwrap_or(&trimmed_url);
    let filename = clean_path
        .rsplit('/')
        .next()
        .filter(|s| s.ends_with(".gguf"))
        .ok_or_else(|| "Could not extract .gguf filename from URL.".to_string())?
        .to_string();

    let model = CatalogModel {
        id: format!("custom-{}", Uuid::new_v4().simple()),
        name: if name.trim().is_empty() {
            filename.trim_end_matches(".gguf").to_string()
        } else {
            name.trim().to_string()
        },
        family: "Custom".into(),
        capability: ModelCapability::Chat,
        quantization: "GGUF".into(),
        parameters: "Custom".into(),
        license: "Check Hugging Face".into(),
        release_date: None,
        description: format!("Custom Hugging Face model ({filename})"),
        tags: vec!["Custom HF".into()],
        tier: HardwareTier::Balanced,
        min_vram_mb: 6_000,
        min_ram_mb: 8_000,
        supports_hybrid_ram: false,
        supports_reasoning: true,
        default_ctx_size: 16_384,
        repo_id: "custom".into(),
        files: vec![ModelFileSpec {
            filename,
            url: trimmed_url,
            size_bytes: 0,
            role: None,
            optional: false,
        }],
        is_custom: true,
        speculative: None,
        always_reasons: false,
        min_engine_build: None,
        local_path: None,
    };

    let mut custom = state.storage.load_custom_models();
    custom.push(model.clone());
    state.storage.save_custom_models(&custom)?;

    build_catalog_view(&state.models_root, &custom, &state.hardware)
        .into_iter()
        .find(|e| e.model.id == model.id)
        .ok_or_else(|| "Failed to register custom model".to_string())
}

#[tauri::command]
async fn load_model(state: State<'_, AppState>, model_id: String) -> Result<RuntimeInfo, String> {
    let _job = state.jobs.start();
    let custom = state.storage.load_custom_models();
    let model = catalog::builtin_catalog()
        .into_iter()
        .chain(custom)
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Model not found: {model_id}"))?;

    if model.capability != ModelCapability::Chat {
        return Err(
            "Image and Speech models run directly from the Image or Speech tabs.".to_string(),
        );
    }

    let entry = resolve_installed_entry(&state.models_root, &model)
        .ok_or_else(|| "Model weights are not downloaded yet.".to_string())?;

    state.runtime.require_build(model.min_engine_build)?;

    let settings = state.storage.load_settings();
    let ctx_size = settings.context_size.min(model.default_ctx_size.max(8_192));
    let draft = resolve_role_file(&state.models_root, &model, "draft");
    let draft_mb = draft
        .as_ref()
        .and_then(|path| fs::metadata(path).ok())
        .map_or(0, |meta| meta.len() / (1024 * 1024));
    let needs_draft_file = model
        .files
        .iter()
        .any(|f| f.role.as_deref() == Some("draft"));
    let speculative = model
        .speculative
        .clone()
        .filter(|_| settings.gpu_backend != "cpu" && (draft.is_some() || !needs_draft_file))
        .filter(|_| {
            has_room_for_drafting(
                &state.hardware,
                model.min_vram_mb,
                model.min_ram_mb,
                model.supports_hybrid_ram,
                draft_mb,
            )
        })
        .map(|spec_type| Speculative { spec_type, draft });
    let gpu_layers = if settings.gpu_backend == "cpu" {
        "0"
    } else {
        "auto"
    };

    state
        .runtime
        .start_model(
            &model.id,
            &entry,
            LaunchOptions {
                ctx_size: Some(ctx_size),
                gpu_layers: gpu_layers.to_string(),
                mmproj: resolve_role_file(&state.models_root, &model, "mmproj"),
                speculative,
            },
        )
        .await
}

#[tauri::command]
fn unload_model(state: State<'_, AppState>) -> RuntimeInfo {
    state.chat.abort();
    state.runtime.stop_server();
    state.runtime.status()
}

#[tauri::command]
fn list_conversations(state: State<'_, AppState>) -> Vec<ConversationSummary> {
    state.storage.list_conversations()
}

#[tauri::command]
fn create_conversation(
    state: State<'_, AppState>,
    preset: String,
    target_language: Option<String>,
    reasoning_effort: String,
) -> Result<Conversation, String> {
    state
        .storage
        .create_conversation(&preset, target_language, &reasoning_effort)
}

#[tauri::command]
fn get_conversation(state: State<'_, AppState>, id: String) -> Result<Conversation, String> {
    state.storage.get_conversation(&id)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn update_conversation_meta(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    preset: Option<String>,
    target_language: Option<String>,
    reasoning_effort: Option<String>,
    project_id: Option<String>,
    clear_project: Option<bool>,
) -> Result<Conversation, String> {
    let mut conv = state.storage.get_conversation(&id)?;
    if let Some(t) = title {
        conv.title = t;
    }
    if let Some(p) = preset {
        conv.preset = p;
    }
    if target_language.is_some() {
        conv.target_language = target_language;
    }
    if let Some(r) = reasoning_effort {
        conv.reasoning_effort = r;
    }
    if clear_project == Some(true) {
        conv.project_id = None;
    } else if project_id.is_some() {
        conv.project_id = project_id;
    }
    conv.updated_at = Utc::now().to_rfc3339();
    state.storage.save_conversation(&conv)?;
    Ok(conv)
}

#[tauri::command]
fn delete_conversation(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.storage.delete_conversation(&id)
}

#[tauri::command]
async fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
    prompt: String,
    images: Vec<String>,
) -> Result<Conversation, String> {
    if !images.iter().all(|url| is_image_data_url(url)) {
        return Err("Only JPEG and PNG images can be attached.".to_string());
    }
    let (endpoint, model_id) = state.runtime.active_endpoint().ok_or_else(|| {
        "No model is loaded. Load a model from the Model Library first.".to_string()
    })?;

    let traits = ModelTraits {
        supports_images: state.runtime.status().supports_images,
        always_reasons: catalog::builtin_catalog()
            .iter()
            .any(|m| m.id == model_id && m.always_reasons),
    };

    let mut conv = state.storage.get_conversation(&conversation_id)?;
    let user_msg = ChatMessage {
        id: Uuid::new_v4().to_string(),
        role: "user".to_string(),
        content: prompt.clone(),
        images,
        reasoning: None,
        model_id: None,
        tokens_per_sec: None,
        tool_calls: Vec::new(),
        created_at: Utc::now().to_rfc3339(),
    };

    if conv.messages.is_empty() && conv.title == "New conversation" {
        conv.title = derive_title_from_prompt(&prompt);
    }
    conv.messages.push(user_msg);
    conv.updated_at = Utc::now().to_rfc3339();
    state.storage.save_conversation(&conv)?;

    let project_roots: Option<Vec<String>> = conv.project_id.as_ref().and_then(|pid| {
        state
            .storage
            .load_projects()
            .into_iter()
            .find(|p| &p.id == pid)
            .map(|p| p.roots)
    });

    let token = CancellationToken::new();
    state.chat.set_token(token.clone());

    let conv_snapshot = conv.clone();
    let storage = state.storage.clone();
    let chat_ctrl = state.chat.clone();
    let approvals = state.approvals.clone();

    let job = state.jobs.start();

    tauri::async_runtime::spawn(async move {
        // Held until the reply is saved.
        let _job = job;
        let result = stream_completion(
            &app,
            &approvals,
            &endpoint,
            &model_id,
            traits,
            &conv_snapshot,
            project_roots.as_deref(),
            token,
        )
        .await;
        chat_ctrl.clear_token();

        match result {
            Ok((assistant_msg, cancelled)) => {
                if let Ok(mut latest) = storage.get_conversation(&conv_snapshot.id)
                    && (!assistant_msg.content.is_empty()
                        || assistant_msg.reasoning.is_some()
                        || !assistant_msg.tool_calls.is_empty())
                {
                    latest.messages.push(assistant_msg.clone());
                    latest.updated_at = Utc::now().to_rfc3339();
                    let _ = storage.save_conversation(&latest);
                }
                let _ = app.emit(
                    "chat:done",
                    ChatDoneEvent {
                        conversation_id: conv_snapshot.id,
                        message: assistant_msg,
                        cancelled,
                    },
                );
            }
            Err(err) => {
                let _ = app.emit(
                    "chat:error",
                    ChatErrorEvent {
                        conversation_id: conv_snapshot.id,
                        error: err,
                    },
                );
            }
        }
    });

    Ok(conv)
}

#[tauri::command]
fn abort_generation(state: State<'_, AppState>) -> bool {
    state.approvals.reject_all();
    state.chat.abort()
}

#[tauri::command]
fn respond_tool_approval(state: State<'_, AppState>, request_id: String, approved: bool) -> bool {
    state.approvals.resolve(&request_id, approved)
}

#[tauri::command]
fn list_projects(state: State<'_, AppState>) -> Vec<Project> {
    state.storage.load_projects()
}

#[tauri::command]
fn create_project(
    state: State<'_, AppState>,
    name: String,
    roots: Vec<String>,
) -> Result<Project, String> {
    let project = Project::new(name, roots)?;
    let mut projects = state.storage.load_projects();
    projects.insert(0, project.clone());
    state.storage.save_projects(&projects)?;
    Ok(project)
}

#[tauri::command]
fn update_project(
    state: State<'_, AppState>,
    id: String,
    name: String,
    roots: Vec<String>,
) -> Result<Project, String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Project name cannot be empty.".to_string());
    }
    let normalized = normalize_roots(&roots)?;
    if normalized.is_empty() {
        return Err("A project must have at least one folder.".to_string());
    }

    let mut projects = state.storage.load_projects();
    let project = projects
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| "Project not found.".to_string())?;
    project.name = trimmed;
    project.roots = normalized;
    project.updated_at = Utc::now().to_rfc3339();
    let updated = project.clone();
    state.storage.save_projects(&projects)?;
    Ok(updated)
}

#[tauri::command]
fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut projects = state.storage.load_projects();
    projects.retain(|p| p.id != id);
    state.storage.save_projects(&projects)?;
    Ok(())
}

#[tauri::command]
fn get_image_runtime_status(state: State<'_, AppState>) -> ImageRuntimeInfo {
    state.image_gen.status()
}

#[tauri::command]
async fn install_image_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ImageRuntimeInfo, String> {
    let _job = state.jobs.start();
    let settings = state.storage.load_settings();
    state
        .image_gen
        .install_latest(&app, &state.hardware, &settings.gpu_backend)
        .await
}

#[tauri::command]
async fn generate_image(
    state: State<'_, AppState>,
    request: ImageGenerateRequest,
) -> Result<GeneratedImageRecord, String> {
    let _job = state.jobs.start();
    let custom = state.storage.load_custom_models();
    let model = catalog::builtin_catalog()
        .into_iter()
        .chain(custom)
        .find(|m| m.id == request.model_id)
        .ok_or_else(|| format!("Model not found: {}", request.model_id))?;

    state
        .image_gen
        .generate(&state.models_root, &model, request)
        .await
}

#[tauri::command]
fn abort_image_generation(state: State<'_, AppState>) -> bool {
    state.image_gen.abort()
}

#[tauri::command]
fn list_generated_images(state: State<'_, AppState>) -> Vec<GeneratedImageRecord> {
    state.image_gen.list()
}

#[tauri::command]
fn delete_generated_image(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.image_gen.delete(&id)
}

#[tauri::command]
fn has_tts_runtime(state: State<'_, AppState>) -> bool {
    state.runtime.tts_binary_path().is_some()
}

#[tauri::command]
async fn synthesize_speech(
    state: State<'_, AppState>,
    request: SpeechRequest,
) -> Result<SpeechRecord, String> {
    let _job = state.jobs.start();
    let tts_bin = state.runtime.tts_binary_path().ok_or_else(|| {
        "Local inference engine (llama.cpp with llama-tts) is not installed or needs an update."
            .to_string()
    })?;
    let custom = state.storage.load_custom_models();
    let model = catalog::builtin_catalog()
        .into_iter()
        .chain(custom)
        .find(|m| m.id == request.model_id)
        .ok_or_else(|| format!("Model not found: {}", request.model_id))?;
    let settings = state.storage.load_settings();

    state
        .speech
        .synthesize(
            &tts_bin,
            &state.models_root,
            &model,
            request,
            &settings.gpu_backend,
        )
        .await
}

#[tauri::command]
fn abort_speech_synthesis(state: State<'_, AppState>) -> bool {
    state.speech.abort()
}

#[tauri::command]
fn list_speech_records(state: State<'_, AppState>) -> Vec<SpeechRecord> {
    state.speech.list()
}

#[tauri::command]
fn delete_speech_record(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.speech.delete(&id)
}

#[tauri::command]
fn read_media_data_url(state: State<'_, AppState>, file_path: String) -> Result<String, String> {
    let target =
        fs::canonicalize(&file_path).map_err(|e| format!("Failed to locate media file: {e}"))?;
    let allowed_images = fs::canonicalize(state.image_gen.output_dir()).ok();
    let allowed_speech = fs::canonicalize(state.speech.output_dir()).ok();

    let in_images = allowed_images
        .as_ref()
        .is_some_and(|dir| target.starts_with(dir));
    let in_speech = allowed_speech
        .as_ref()
        .is_some_and(|dir| target.starts_with(dir));

    if !in_images && !in_speech {
        return Err("Access denied: file is outside Maguna outputs directory.".to_string());
    }

    let mime = match target.extension().and_then(|e| e.to_str()) {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("wav") => "audio/wav",
        _ => return Err("Unsupported media file type.".to_string()),
    };

    let bytes = fs::read(&target).map_err(|e| format!("Failed to read media file: {e}"))?;
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

#[tauri::command]
fn reveal_file_in_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let target =
        fs::canonicalize(&path).map_err(|e| format!("Failed to locate file to reveal: {e}"))?;
    let allowed_images = fs::canonicalize(state.image_gen.output_dir()).ok();
    let allowed_speech = fs::canonicalize(state.speech.output_dir()).ok();

    let in_outputs = allowed_images
        .as_ref()
        .is_some_and(|dir| target.starts_with(dir))
        || allowed_speech
            .as_ref()
            .is_some_and(|dir| target.starts_with(dir));

    if !in_outputs {
        return Err("Access denied: file is outside Maguna outputs directory.".to_string());
    }

    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|e| format!("Failed to reveal file: {e}"))
}

#[tauri::command]
fn open_folder(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Failed to open folder: {e}"))
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.storage.load_settings()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    state.storage.save_settings(&settings)?;
    Ok(settings)
}

#[tauri::command]
fn get_data_dir(state: State<'_, AppState>) -> String {
    state.app_data_dir.to_string_lossy().to_string()
}

#[tauri::command]
fn open_models_folder(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let _ = fs::create_dir_all(&state.models_root);
    app.opener()
        .open_path(
            state.models_root.to_string_lossy().to_string(),
            None::<&str>,
        )
        .map_err(|e| format!("Failed to open models folder: {e}"))
}

#[tauri::command]
fn reveal_model_in_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<(), String> {
    let custom = state.storage.load_custom_models();
    let model = catalog::builtin_catalog()
        .into_iter()
        .chain(custom)
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Model not found: {model_id}"))?;

    let entry = resolve_installed_entry(&state.models_root, &model)
        .ok_or_else(|| "Model files are not on disk.".to_string())?;

    app.opener()
        .reveal_item_in_dir(entry)
        .map_err(|e| format!("Failed to reveal model file: {e}"))
}

#[tauri::command]
fn get_update_status(state: State<'_, UpdateState>) -> UpdateStatus {
    state.status()
}

#[tauri::command]
async fn check_for_updates(app: AppHandle) -> Result<UpdateStatus, String> {
    updater::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data directory: {e}"))?;
            let models_root = app_data_dir.join("models");
            let _ = fs::create_dir_all(&models_root);

            let hw = detect_hardware()?;
            let runtime = Arc::new(RuntimeManager::new(&app_data_dir));
            let transcriber = Arc::new(RuntimeManager::new(&app_data_dir));
            let image_gen = Arc::new(ImageGenManager::new(&app_data_dir));
            let speech = Arc::new(SpeechManager::new(&app_data_dir));
            let downloads = Arc::new(DownloadManager::new());
            let chat = Arc::new(ChatController::new());
            let approvals = Arc::new(ApprovalManager::new());
            let storage = Arc::new(Storage::new(&app_data_dir));

            app.manage(AppState {
                app_data_dir,
                models_root,
                hardware: hw,
                runtime,
                transcriber,
                image_gen,
                speech,
                downloads,
                chat,
                approvals,
                storage,
                jobs: Jobs::default(),
            });
            app.manage(UpdateState::new());
            updater::start_background_checks(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event
                && let Some(state) = window.try_state::<AppState>()
            {
                state.stop_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_hardware_profile,
            get_runtime_status,
            check_runtime_update,
            install_runtime,
            list_models,
            download_model,
            cancel_download,
            delete_model,
            import_local_gguf,
            add_custom_hf_model,
            load_model,
            unload_model,
            list_conversations,
            create_conversation,
            get_conversation,
            update_conversation_meta,
            delete_conversation,
            send_message,
            abort_generation,
            respond_tool_approval,
            list_projects,
            create_project,
            update_project,
            delete_project,
            open_folder,
            reveal_file_in_folder,
            read_media_data_url,
            get_image_runtime_status,
            install_image_runtime,
            generate_image,
            abort_image_generation,
            list_generated_images,
            delete_generated_image,
            has_tts_runtime,
            synthesize_speech,
            abort_speech_synthesis,
            list_speech_records,
            delete_speech_record,
            transcribe::start_transcription,
            transcribe::transcribe_clip,
            transcribe::stop_transcription,
            get_settings,
            save_settings,
            get_data_dir,
            open_models_folder,
            reveal_model_in_folder,
            get_update_status,
            check_for_updates,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Maguna");
}

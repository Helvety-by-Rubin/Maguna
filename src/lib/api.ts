import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  Conversation,
  ConversationSummary,
  GeneratedImageRecord,
  HardwareProfile,
  ImageGenerateRequest,
  ImageRuntimeInfo,
  ModelCatalogEntry,
  Project,
  ReasoningEffort,
  RuntimeInfo,
  RuntimeUpdateStatus,
  SpeechRecord,
  SpeechRequest,
  TaskPreset,
  UpdateStatus,
} from "../types";

export const api = {
  getUpdateStatus: () => invoke<UpdateStatus>("get_update_status"),
  checkForUpdates: () => invoke<UpdateStatus>("check_for_updates"),
  installUpdate: () => invoke<void>("install_update"),
  getHardwareProfile: () => invoke<HardwareProfile>("get_hardware_profile"),
  getRuntimeStatus: () => invoke<RuntimeInfo>("get_runtime_status"),
  checkRuntimeUpdate: () => invoke<RuntimeUpdateStatus>("check_runtime_update"),
  installRuntime: () => invoke<RuntimeInfo>("install_runtime"),
  listModels: () => invoke<ModelCatalogEntry[]>("list_models"),
  downloadModel: (modelId: string) => invoke<void>("download_model", { modelId }),
  cancelDownload: (modelId: string) => invoke<boolean>("cancel_download", { modelId }),
  deleteModel: (modelId: string) => invoke<void>("delete_model", { modelId }),
  importLocalGguf: (filePath: string, displayName?: string) =>
    invoke<ModelCatalogEntry>("import_local_gguf", {
      filePath,
      displayName: displayName ?? null,
    }),
  addCustomHfModel: (name: string, url: string) =>
    invoke<ModelCatalogEntry>("add_custom_hf_model", { name, url }),
  loadModel: (modelId: string) => invoke<RuntimeInfo>("load_model", { modelId }),
  unloadModel: () => invoke<RuntimeInfo>("unload_model"),
  listConversations: () => invoke<ConversationSummary[]>("list_conversations"),
  createConversation: (
    preset: TaskPreset,
    targetLanguage: string | null,
    reasoningEffort: ReasoningEffort
  ) =>
    invoke<Conversation>("create_conversation", {
      preset,
      targetLanguage,
      reasoningEffort,
    }),
  getConversation: (id: string) => invoke<Conversation>("get_conversation", { id }),
  updateConversationMeta: (params: {
    id: string;
    title?: string;
    preset?: TaskPreset;
    targetLanguage?: string | null;
    reasoningEffort?: ReasoningEffort;
    projectId?: string | null;
    clearProject?: boolean;
  }) =>
    invoke<Conversation>("update_conversation_meta", {
      id: params.id,
      title: params.title ?? null,
      preset: params.preset ?? null,
      targetLanguage: params.targetLanguage ?? null,
      reasoningEffort: params.reasoningEffort ?? null,
      projectId: params.projectId ?? null,
      clearProject: params.clearProject ?? null,
    }),
  deleteConversation: (id: string) => invoke<void>("delete_conversation", { id }),
  sendMessage: (conversationId: string, prompt: string, images: string[]) =>
    invoke<Conversation>("send_message", { conversationId, prompt, images }),
  abortGeneration: () => invoke<boolean>("abort_generation"),
  respondToolApproval: (requestId: string, approved: boolean) =>
    invoke<boolean>("respond_tool_approval", { requestId, approved }),
  listProjects: () => invoke<Project[]>("list_projects"),
  createProject: (name: string, roots: string[]) =>
    invoke<Project>("create_project", { name, roots }),
  updateProject: (id: string, name: string, roots: string[]) =>
    invoke<Project>("update_project", { id, name, roots }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),
  openFolder: (path: string) => invoke<void>("open_folder", { path }),
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),
  getDataDir: () => invoke<string>("get_data_dir"),
  openModelsFolder: () => invoke<void>("open_models_folder"),
  revealModelInFolder: (modelId: string) =>
    invoke<void>("reveal_model_in_folder", { modelId }),
  revealFileInFolder: (path: string) =>
    invoke<void>("reveal_file_in_folder", { path }),
  readMediaDataUrl: (filePath: string) =>
    invoke<string>("read_media_data_url", { filePath }),
  getImageRuntimeStatus: () => invoke<ImageRuntimeInfo>("get_image_runtime_status"),
  installImageRuntime: () => invoke<ImageRuntimeInfo>("install_image_runtime"),
  generateImage: (request: ImageGenerateRequest) =>
    invoke<GeneratedImageRecord>("generate_image", { request }),
  abortImageGeneration: () => invoke<boolean>("abort_image_generation"),
  listGeneratedImages: () => invoke<GeneratedImageRecord[]>("list_generated_images"),
  deleteGeneratedImage: (id: string) =>
    invoke<void>("delete_generated_image", { id }),
  hasTtsRuntime: () => invoke<boolean>("has_tts_runtime"),
  synthesizeSpeech: (request: SpeechRequest) =>
    invoke<SpeechRecord>("synthesize_speech", { request }),
  abortSpeechSynthesis: () => invoke<boolean>("abort_speech_synthesis"),
  listSpeechRecords: () => invoke<SpeechRecord[]>("list_speech_records"),
  deleteSpeechRecord: (id: string) => invoke<void>("delete_speech_record", { id }),
  startTranscription: (modelId: string) =>
    invoke<void>("start_transcription", { modelId }),
  transcribeClip: (wav: Uint8Array, language: string) =>
    invoke<string>("transcribe_clip", wav, { headers: { "x-language": language } }),
  stopTranscription: () => invoke<void>("stop_transcription"),
};

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx++;
  }
  return `${value.toFixed(idx >= 3 ? 2 : 1)} ${units[idx]}`;
}

export function formatSpeed(bytesPerSec: number): string {
  if (!bytesPerSec || bytesPerSec <= 0) return "";
  return `${formatBytes(bytesPerSec)}/s`;
}

export function formatGbFromMb(mb: number): string {
  return `${(mb / 1024).toFixed(mb >= 10_000 ? 0 : 1)} GB`;
}

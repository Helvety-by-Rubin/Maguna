export type HardwareTier = "light" | "balanced" | "heavy";
export type GpuVendor = "nvidia" | "apple" | "amd" | "intel" | "unknown";
export type ModelFit = "optimal" | "hybrid" | "tight" | "too_large";
export type TaskPreset = "chat" | "translate" | "qa" | "code";
export type ReasoningEffort = "none" | "low" | "high";

export interface HardwareProfile {
  os: string;
  arch: string;
  cpuBrand: string;
  cpuCores: number;
  totalRamMb: number;
  availableRamMb: number;
  gpuName: string | null;
  gpuVendor: GpuVendor;
  gpuVramMb: number | null;
  unifiedMemory: boolean;
  recommendedTier: HardwareTier;
  recommendedBackend: string;
}

export interface RuntimeInfo {
  installed: boolean;
  version: string | null;
  backend: string | null;
  binaryPath: string | null;
  running: boolean;
  activeModelId: string | null;
  port: number | null;
}

export interface RuntimeUpdateStatus {
  latestVersion: string;
  updateAvailable: boolean;
  backendChanged: boolean;
  targetBackend: string;
}

export interface RuntimeProgressEvent {
  stage: string;
  message: string;
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number | null;
}

export interface ModelFileSpec {
  filename: string;
  url: string;
  sizeBytes: number;
}

export interface ModelCatalogEntry {
  id: string;
  name: string;
  family: string;
  quantization: string;
  parameters: string;
  license: string;
  releaseDate: string | null;
  description: string;
  tags: string[];
  tier: HardwareTier;
  minVramMb: number;
  minRamMb: number;
  supportsHybridRam: boolean;
  supportsReasoning: boolean;
  defaultCtxSize: number;
  repoId: string;
  files: ModelFileSpec[];
  isCustom: boolean;
  localPath: string | null;
  totalSizeBytes: number;
  installed: boolean;
  entryPath: string | null;
  fit: ModelFit;
  recommended: boolean;
}

export interface DownloadProgressEvent {
  modelId: string;
  fileIndex: number;
  totalFiles: number;
  filename: string;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  speedBytesPerSec: number;
  status: "downloading" | "completed" | "cancelled" | "error";
  error: string | null;
}

export interface Project {
  id: string;
  name: string;
  roots: string[];
  createdAt: string;
  updatedAt: string;
}

export interface ToolCallRecord {
  id: string;
  name: string;
  arguments: string;
  output: string;
  status: "running" | "done" | "rejected" | "error";
}

export interface ChatToolEvent {
  conversationId: string;
  messageId: string;
  toolCall: ToolCallRecord;
}

export interface ToolApprovalRequest {
  requestId: string;
  conversationId: string;
  toolName: string;
  summary: string;
  detail: string;
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant" | "system";
  content: string;
  reasoning: string | null;
  modelId: string | null;
  tokensPerSec: number | null;
  toolCalls: ToolCallRecord[];
  createdAt: string;
}

export interface Conversation {
  id: string;
  title: string;
  preset: TaskPreset;
  targetLanguage: string | null;
  reasoningEffort: ReasoningEffort;
  projectId: string | null;
  messages: ChatMessage[];
  createdAt: string;
  updatedAt: string;
}

export interface ConversationSummary {
  id: string;
  title: string;
  preset: TaskPreset;
  updatedAt: string;
  messageCount: number;
}

export interface ChatDeltaEvent {
  conversationId: string;
  messageId: string;
  contentDelta: string;
  reasoningDelta: string;
}

export interface ChatDoneEvent {
  conversationId: string;
  message: ChatMessage;
  cancelled: boolean;
}

export interface ChatErrorEvent {
  conversationId: string;
  error: string;
}

export interface AppSettings {
  contextSize: number;
  gpuBackend: "auto" | "cuda" | "vulkan" | "metal" | "cpu";
  theme: "system" | "light" | "dark";
  lastModelId: string | null;
}

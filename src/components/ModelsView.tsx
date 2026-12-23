import {
  CheckCircle2,
  Cpu,
  Download,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Image as ImageIcon,
  Link2,
  Loader2,
  Play,
  RefreshCw,
  Square,
  Trash2,
  Volume2,
  X,
} from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { formatBytes, formatGbFromMb, formatSpeed } from "../lib/api";
import type {
  DownloadProgressEvent,
  HardwareProfile,
  ImageRuntimeInfo,
  ModelCatalogEntry,
  ModelFit,
  RuntimeInfo,
  RuntimeProgressEvent,
  RuntimeUpdateStatus,
} from "../types";

interface ModelsViewProps {
  hardware: HardwareProfile | null;
  runtime: RuntimeInfo | null;
  runtimeUpdate: RuntimeUpdateStatus | null;
  checkingRuntimeUpdate: boolean;
  runtimeProgress: RuntimeProgressEvent | null;
  installingRuntime: boolean;
  imageRuntime: ImageRuntimeInfo | null;
  imageRuntimeProgress: RuntimeProgressEvent | null;
  installingImageRuntime: boolean;
  models: ModelCatalogEntry[];
  downloads: Record<string, DownloadProgressEvent>;
  loadingModelId: string | null;
  errorBanner: string | null;
  onInstallRuntime: () => void;
  onInstallImageRuntime: () => void;
  onCheckRuntimeUpdate: () => void;
  onDownloadModel: (modelId: string) => void;
  onCancelDownload: (modelId: string) => void;
  onDeleteModel: (modelId: string) => void;
  onLoadModel: (modelId: string) => void;
  onUnloadModel: () => void;
  onOpenImageTab: () => void;
  onOpenSpeechTab: () => void;
  onImportLocal: (path: string) => void;
  onAddCustomHf: (name: string, url: string) => Promise<void>;
  onOpenModelsFolder: () => void;
  onRevealModel: (modelId: string) => void;
}

const FIT_BADGE: Record<ModelFit, { label: string; className: string }> = {
  optimal: {
    label: "Fits in VRAM",
    className:
      "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-950/50 dark:text-emerald-300 dark:border-emerald-900",
  },
  hybrid: {
    label: "GPU + RAM Hybrid",
    className:
      "bg-sky-50 text-sky-700 border-sky-200 dark:bg-sky-950/50 dark:text-sky-300 dark:border-sky-900",
  },
  tight: {
    label: "Tight Fit",
    className:
      "bg-amber-50 text-amber-700 border-amber-200 dark:bg-amber-950/50 dark:text-amber-300 dark:border-amber-900",
  },
  too_large: {
    label: "Needs More Memory",
    className:
      "bg-neutral-100 text-neutral-500 border-neutral-200 dark:bg-neutral-900 dark:text-neutral-500 dark:border-neutral-800",
  },
};

const isSpeech = (m: ModelCatalogEntry) =>
  m.capability === "speech" || m.capability === "transcription";

/** What the optional files of a model add, for its download button. */
function extrasLabel(model: ModelCatalogEntry): string {
  const roles = model.files.filter((f) => f.optional).map((f) => f.role);
  return roles.includes("draft") ? "Add image input and faster replies" : "Add image input";
}

function formatReleaseDate(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  if (!year || !month || !day) return iso;
  return new Date(Date.UTC(year, month - 1, day)).toLocaleDateString("en-US", {
    year: "numeric",
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  });
}

export function ModelsView({
  hardware,
  runtime,
  runtimeUpdate,
  checkingRuntimeUpdate,
  runtimeProgress,
  installingRuntime,
  imageRuntime,
  imageRuntimeProgress,
  installingImageRuntime,
  models,
  downloads,
  loadingModelId,
  errorBanner,
  onInstallRuntime,
  onInstallImageRuntime,
  onCheckRuntimeUpdate,
  onDownloadModel,
  onCancelDownload,
  onDeleteModel,
  onLoadModel,
  onUnloadModel,
  onOpenImageTab,
  onOpenSpeechTab,
  onImportLocal,
  onAddCustomHf,
  onOpenModelsFolder,
  onRevealModel,
}: ModelsViewProps) {
  const [filter, setFilter] = useState<
    "all" | "chat" | "image" | "speech" | "installed"
  >("all");
  const [showCustomModal, setShowCustomModal] = useState(false);
  const [customName, setCustomName] = useState("");
  const [customUrl, setCustomUrl] = useState("");
  const [customError, setCustomError] = useState<string | null>(null);

  const visibleModels = models.filter((m) => {
    if (filter === "chat") return m.capability === "chat";
    if (filter === "image") return m.capability === "image";
    if (filter === "speech") return isSpeech(m);
    if (filter === "installed") return m.installed;
    return true;
  });

  const handleBrowseLocal = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "GGUF Model", extensions: ["gguf"] }],
    });
    if (typeof selected === "string" && selected.length > 0) {
      onImportLocal(selected);
    }
  };

  const handleSaveCustom = async () => {
    setCustomError(null);
    try {
      await onAddCustomHf(customName, customUrl);
      setCustomName("");
      setCustomUrl("");
      setShowCustomModal(false);
    } catch (err) {
      setCustomError(String(err));
    }
  };

  return (
    <div className="flex h-full flex-1 flex-col overflow-y-auto bg-white dark:bg-neutral-950">
      <div className="mx-auto w-full max-w-4xl space-y-6 px-6 py-6">
        {/* Page Header */}
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-neutral-900 dark:text-neutral-100">
            Models &amp; Engines
          </h1>
          <p className="text-xs text-neutral-500">
            Manage local inference engines and download open-weight GGUF models or import local weights.
          </p>
        </div>

        {errorBanner && (
          <div className="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
            {errorBanner}
          </div>
        )}

        {/* Device Info */}
        <section className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-neutral-200 bg-neutral-50/70 px-4 py-3 dark:border-neutral-800 dark:bg-neutral-900/60">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs">
              <div className="flex items-center gap-2 font-semibold text-neutral-900 dark:text-neutral-100">
                <Cpu className="h-4 w-4 text-neutral-500" />
                This Device
              </div>
              {hardware ? (
                <>
                  <span className="hidden text-neutral-300 sm:inline dark:text-neutral-700">
                    |
                  </span>
                  <span className="font-medium text-neutral-900 dark:text-neutral-100">
                    {hardware.gpuName ?? "CPU-only mode"}
                    {hardware.gpuVramMb
                      ? ` · ${formatGbFromMb(hardware.gpuVramMb)}${hardware.unifiedMemory ? " Unified" : " VRAM"}`
                      : ""}
                  </span>
                  <span className="text-neutral-500 dark:text-neutral-400">
                    {formatGbFromMb(hardware.totalRamMb)} RAM · {hardware.cpuCores} cores ·{" "}
                    {hardware.os}/{hardware.arch}
                  </span>
                </>
              ) : (
                <span className="text-neutral-400">Detecting hardware…</span>
              )}
            </div>
            {hardware && (
              <span className="rounded-full border border-neutral-200 bg-white px-2.5 py-0.5 text-[10px] font-medium uppercase text-neutral-600 dark:border-neutral-700 dark:bg-neutral-800 dark:text-neutral-300">
                {hardware.recommendedTier} tier
              </span>
            )}
          </div>
        </section>

        {/* Local Engines */}
        <section className="space-y-2.5">
          <div className="flex items-center justify-between">
            <h2 className="text-[11px] font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
              Local Engines
            </h2>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {/* Inference Engine Card (llama.cpp) */}
            <div className="flex flex-col justify-between gap-3 rounded-xl border border-neutral-200 bg-neutral-50/70 p-4 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-semibold text-neutral-900 dark:text-neutral-100">
                    <HardDrive className="h-4 w-4 text-neutral-500" />
                    <span>Inference Engine</span>
                    <span className="rounded bg-neutral-200/70 px-1.5 py-0.5 font-mono text-[10px] font-normal text-neutral-600 dark:bg-neutral-800 dark:text-neutral-400">
                      llama.cpp
                    </span>
                  </div>
                  {runtime?.installed && (
                    <span className="flex items-center gap-1 rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" />
                      {runtime.version ?? "Ready"} · {runtime.backend?.toUpperCase()}
                    </span>
                  )}
                </div>

                {!(installingRuntime && runtimeProgress) && (
                  <p className="text-xs leading-relaxed text-neutral-500">
                    {!runtime?.installed
                      ? `Auto-fetches the ${hardware?.recommendedBackend.toUpperCase() ?? ""} binary for Chat, Code, and Speech models.`
                      : runtimeUpdate?.backendChanged
                        ? `Settings changed to ${runtimeUpdate.targetBackend.toUpperCase()}. Switch engine binary to apply.`
                        : runtimeUpdate?.updateAvailable
                          ? `New release ${runtimeUpdate.latestVersion} is available (replaces current binary).`
                          : "Powers Chat, Code, and Speech models offline on your hardware."}
                  </p>
                )}
              </div>

              {installingRuntime && runtimeProgress ? (
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs text-neutral-600 dark:text-neutral-400">
                    <span className="truncate">{runtimeProgress.message}</span>
                    {runtimeProgress.percent != null && (
                      <span>{Math.round(runtimeProgress.percent)}%</span>
                    )}
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800">
                    <div
                      className="h-full rounded-full bg-neutral-900 transition-all dark:bg-neutral-100"
                      style={{ width: `${runtimeProgress.percent ?? 15}%` }}
                    />
                  </div>
                </div>
              ) : (
                <div className="flex items-center justify-between gap-2 pt-1">
                  <span className="text-[11px] text-neutral-400 dark:text-neutral-500">
                    Chat · Code · Speech
                  </span>
                  {!runtime?.installed ? (
                    <button
                      onClick={onInstallRuntime}
                      disabled={installingRuntime}
                      className="flex shrink-0 items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-50 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Install Engine
                    </button>
                  ) : runtimeUpdate?.updateAvailable ? (
                    <button
                      onClick={onInstallRuntime}
                      disabled={installingRuntime}
                      className="flex shrink-0 items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-50 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      {runtimeUpdate.backendChanged
                        ? `Switch to ${runtimeUpdate.targetBackend.toUpperCase()}`
                        : `Update (${runtimeUpdate.latestVersion})`}
                    </button>
                  ) : (
                    <button
                      onClick={onCheckRuntimeUpdate}
                      disabled={checkingRuntimeUpdate}
                      title="Check GitHub for newer llama.cpp release"
                      className="flex shrink-0 items-center gap-1.5 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-500 transition hover:bg-neutral-100 hover:text-neutral-800 disabled:opacity-50 dark:border-neutral-800 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-200"
                    >
                      {checkingRuntimeUpdate ? (
                        <>
                          <Loader2 className="h-3 w-3 animate-spin" />
                          Checking…
                        </>
                      ) : runtimeUpdate ? (
                        <>
                          <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                          Up to date
                        </>
                      ) : (
                        <>
                          <RefreshCw className="h-3 w-3" />
                          Check updates
                        </>
                      )}
                    </button>
                  )}
                </div>
              )}
            </div>

            {/* Image Engine Card (stable-diffusion.cpp) */}
            <div className="flex flex-col justify-between gap-3 rounded-xl border border-neutral-200 bg-neutral-50/70 p-4 dark:border-neutral-800 dark:bg-neutral-900/60">
              <div className="space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-semibold text-neutral-900 dark:text-neutral-100">
                    <ImageIcon className="h-4 w-4 text-neutral-500" />
                    <span>Image Engine</span>
                    <span className="rounded bg-neutral-200/70 px-1.5 py-0.5 font-mono text-[10px] font-normal text-neutral-600 dark:bg-neutral-800 dark:text-neutral-400">
                      stable-diffusion.cpp
                    </span>
                  </div>
                  {imageRuntime?.installed && (
                    <span className="flex items-center gap-1 rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" />
                      {imageRuntime.version ?? "Ready"} · {imageRuntime.backend?.toUpperCase()}
                    </span>
                  )}
                </div>

                {!(installingImageRuntime && imageRuntimeProgress) && (
                  <p className="text-xs leading-relaxed text-neutral-500">
                    {imageRuntime?.installed
                      ? "MIT-licensed C/C++ diffusion engine for Z-Image-Turbo and GGUF image models."
                      : "Optional engine required only for local Image Generation (Z-Image-Turbo)."}
                  </p>
                )}
              </div>

              {installingImageRuntime && imageRuntimeProgress ? (
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs text-neutral-600 dark:text-neutral-400">
                    <span className="truncate">{imageRuntimeProgress.message}</span>
                    {imageRuntimeProgress.percent != null && (
                      <span>{Math.round(imageRuntimeProgress.percent)}%</span>
                    )}
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800">
                    <div
                      className="h-full rounded-full bg-neutral-900 transition-all dark:bg-neutral-100"
                      style={{ width: `${imageRuntimeProgress.percent ?? 15}%` }}
                    />
                  </div>
                </div>
              ) : (
                <div className="flex items-center justify-between gap-2 pt-1">
                  <span className="text-[11px] text-neutral-400 dark:text-neutral-500">
                    Image Generation
                  </span>
                  <button
                    onClick={onInstallImageRuntime}
                    disabled={installingImageRuntime}
                    className={`flex shrink-0 items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition disabled:opacity-50 ${
                      imageRuntime?.installed
                        ? "border border-neutral-200 text-neutral-600 hover:bg-neutral-100 dark:border-neutral-800 dark:text-neutral-300 dark:hover:bg-neutral-800"
                        : "bg-neutral-900 text-white hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                    }`}
                  >
                    {imageRuntime?.installed ? (
                      <>
                        <RefreshCw className="h-3.5 w-3.5" />
                        Update
                      </>
                    ) : (
                      <>
                        <Download className="h-3.5 w-3.5" />
                        Install Image Engine
                      </>
                    )}
                  </button>
                </div>
              )}
            </div>
          </div>
        </section>

        {/* Model Library Section */}
        <section className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h2 className="text-[11px] font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">
              Model Library
            </h2>
            <div className="flex flex-wrap items-center gap-2">
              <button
                onClick={onOpenModelsFolder}
                title="Open the local models folder in Explorer / Finder"
                className="flex items-center gap-1.5 rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                Models Folder
              </button>
              <button
                onClick={() => void handleBrowseLocal()}
                className="flex items-center gap-1.5 rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
              >
                <FolderPlus className="h-3.5 w-3.5" />
                Import .gguf
              </button>
              <button
                onClick={() => setShowCustomModal(true)}
                className="flex items-center gap-1.5 rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
              >
                <Link2 className="h-3.5 w-3.5" />
                Add HF URL
              </button>
            </div>
          </div>

          {/* Filter Tabs */}
          <div className="flex items-center justify-between border-b border-neutral-200 pb-2 dark:border-neutral-800">
            <div className="flex flex-wrap gap-1">
              {(
                [
                  { id: "all", label: `All (${models.length})` },
                  {
                    id: "chat",
                    label: `Chat & Code (${models.filter((m) => m.capability === "chat").length})`,
                  },
                  {
                    id: "image",
                    label: `Image (${models.filter((m) => m.capability === "image").length})`,
                  },
                  {
                    id: "speech",
                    label: `Speech (${models.filter(isSpeech).length})`,
                  },
                  {
                    id: "installed",
                    label: `Installed (${models.filter((m) => m.installed).length})`,
                  },
                ] as const
              ).map((tab) => (
                <button
                  key={tab.id}
                  onClick={() => setFilter(tab.id)}
                  className={`rounded-md px-3 py-1.5 text-xs font-medium transition ${
                    filter === tab.id
                      ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                      : "text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-900 dark:hover:text-neutral-100"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
            </div>
          </div>

          {/* Model Cards */}
          <div className="space-y-3 pb-6">
          {visibleModels.map((model) => {
            const dl = downloads[model.id];
            const isDownloading = dl?.status === "downloading";
            const isActive =
              runtime?.running && runtime.activeModelId === model.id;
            const isLoadingThis = loadingModelId === model.id;
            const fitBadge = FIT_BADGE[model.fit];

            return (
              <div
                key={model.id}
                className={`rounded-xl border p-4 transition ${
                  isActive
                    ? "border-neutral-900 bg-neutral-50/70 dark:border-neutral-200 dark:bg-neutral-900/80"
                    : "border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-950"
                }`}
              >
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="min-w-0 flex-1 space-y-1.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                        {model.name}
                      </h3>
                      <span className="rounded bg-neutral-100 px-1.5 py-0.5 font-mono text-[11px] text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300">
                        {model.quantization}
                      </span>
                      {model.capability !== "chat" && (
                        <span className="rounded-full border border-neutral-200 bg-neutral-100 px-2 py-0.5 text-[10px] font-medium uppercase text-neutral-700 dark:border-neutral-700 dark:bg-neutral-800 dark:text-neutral-300">
                          {model.capability === "transcription"
                            ? "Speech to text"
                            : model.capability}
                        </span>
                      )}
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${fitBadge.className}`}
                      >
                        {fitBadge.label}
                      </span>
                      {model.recommended && (
                        <span className="rounded-full bg-neutral-900 px-2 py-0.5 text-[10px] font-medium text-white dark:bg-neutral-100 dark:text-neutral-950">
                          Recommended
                        </span>
                      )}
                      {isActive && (
                        <span className="rounded-full bg-emerald-600 px-2 py-0.5 text-[10px] font-medium text-white">
                          Active
                        </span>
                      )}
                    </div>

                    <p className="text-xs leading-relaxed text-neutral-600 dark:text-neutral-400">
                      {model.description}
                    </p>

                    <div className="flex flex-wrap items-center gap-3 pt-0.5 text-[11px] text-neutral-500">
                      <span>
                        Engine:{" "}
                        <span className="font-mono">
                          {model.capability === "image"
                            ? "stable-diffusion.cpp"
                            : "llama.cpp"}
                        </span>
                      </span>
                      <span>·</span>
                      {model.releaseDate && (
                        <>
                          <span>Released {formatReleaseDate(model.releaseDate)}</span>
                          <span>·</span>
                        </>
                      )}
                      <span>Size: {formatBytes(model.totalSizeBytes)}</span>
                      <span>·</span>
                      <span>Params: {model.parameters}</span>
                      <span>·</span>
                      <span>License: {model.license}</span>
                      {model.files.length > 1 && (
                        <>
                          <span>·</span>
                          <span>{model.files.length} files</span>
                        </>
                      )}
                    </div>
                  </div>

                  {/* Actions */}
                  <div className="flex shrink-0 items-center gap-2">
                    {model.installed ? (
                      <>
                        {model.capability === "image" ? (
                          <button
                            onClick={onOpenImageTab}
                            className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                          >
                            <ImageIcon className="h-3.5 w-3.5" />
                            Open Image
                          </button>
                        ) : isSpeech(model) ? (
                          <button
                            onClick={onOpenSpeechTab}
                            className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                          >
                            <Volume2 className="h-3.5 w-3.5" />
                            Open Speech
                          </button>
                        ) : isActive ? (
                          <button
                            onClick={onUnloadModel}
                            className="flex items-center gap-1.5 rounded-md border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
                          >
                            <Square className="h-3 w-3 fill-current" />
                            Unload
                          </button>
                        ) : (
                          <button
                            onClick={() => onLoadModel(model.id)}
                            disabled={!runtime?.installed || Boolean(loadingModelId)}
                            title={
                              !runtime?.installed
                                ? "Install the local inference engine above first"
                                : "Load model into memory"
                            }
                            className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-40 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                          >
                            {isLoadingThis ? (
                              <>
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                                Loading…
                              </>
                            ) : (
                              <>
                                <Play className="h-3.5 w-3.5 fill-current" />
                                Load
                              </>
                            )}
                          </button>
                        )}
                        <button
                          onClick={() => onRevealModel(model.id)}
                          title="Show model file in Explorer / Finder"
                          className="rounded-md border border-neutral-200 p-1.5 text-neutral-400 transition hover:bg-neutral-100 hover:text-neutral-700 dark:border-neutral-800 dark:hover:bg-neutral-800 dark:hover:text-neutral-200"
                        >
                          <FolderOpen className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={() => onDeleteModel(model.id)}
                          disabled={isLoadingThis}
                          title="Remove model"
                          className="rounded-md border border-neutral-200 p-1.5 text-neutral-400 transition hover:border-red-300 hover:bg-red-50 hover:text-red-600 dark:border-neutral-800 dark:hover:border-red-900 dark:hover:bg-red-950/50 dark:hover:text-red-400"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </>
                    ) : isDownloading ? (
                      <button
                        onClick={() => onCancelDownload(model.id)}
                        className="flex items-center gap-1.5 rounded-md border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
                      >
                        <X className="h-3.5 w-3.5" />
                        Cancel
                      </button>
                    ) : (
                      <button
                        onClick={() => onDownloadModel(model.id)}
                        className="flex items-center gap-1.5 rounded-md border border-neutral-900 bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:border-neutral-100 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                      >
                        <Download className="h-3.5 w-3.5" />
                        {dl?.status === "error" ? "Retry" : "Download"}
                      </button>
                    )}
                  </div>
                </div>

                {model.installed && model.missingOptionalBytes > 0 && !isDownloading && (
                  <button
                    onClick={() => onDownloadModel(model.id)}
                    className="mt-3 flex items-center gap-1.5 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-800 dark:text-neutral-300 dark:hover:bg-neutral-800"
                  >
                    <Download className="h-3.5 w-3.5" />
                    {extrasLabel(model)} ({formatBytes(model.missingOptionalBytes)})
                  </button>
                )}

                {isDownloading && model.installed && (
                  <button
                    onClick={() => onCancelDownload(model.id)}
                    className="mt-3 flex items-center gap-1.5 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-800 dark:text-neutral-300 dark:hover:bg-neutral-800"
                  >
                    <X className="h-3.5 w-3.5" />
                    Cancel Download
                  </button>
                )}

                {/* Live download progress */}
                {isDownloading && dl && (
                  <div className="mt-3 space-y-1.5 border-t border-neutral-100 pt-3 dark:border-neutral-800/80">
                    <div className="flex items-center justify-between text-[11px] text-neutral-500">
                      <span className="truncate">
                        {dl.totalFiles > 1
                          ? `File ${dl.fileIndex}/${dl.totalFiles}: ${dl.filename}`
                          : dl.filename}
                      </span>
                      <span className="shrink-0 font-mono">
                        {formatBytes(dl.downloadedBytes)} / {formatBytes(dl.totalBytes)} ·{" "}
                        {formatSpeed(dl.speedBytesPerSec)} ({dl.percent.toFixed(1)}%)
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800">
                      <div
                        className="h-full rounded-full bg-neutral-900 transition-all dark:bg-neutral-100"
                        style={{ width: `${Math.max(2, dl.percent)}%` }}
                      />
                    </div>
                  </div>
                )}

                {dl?.status === "error" && dl.error && (
                  <div className="mt-2.5 text-xs text-red-600 dark:text-red-400">
                    Download failed: {dl.error}
                  </div>
                )}
              </div>
            );
          })}
          </div>
        </section>
      </div>

      {/* Add Custom Hugging Face URL Modal */}
      {showCustomModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]">
          <div className="w-full max-w-md rounded-xl border border-neutral-200 bg-white p-5 shadow-2xl dark:border-neutral-800 dark:bg-neutral-900">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                Add Custom Hugging Face GGUF
              </h3>
              <button
                onClick={() => setShowCustomModal(false)}
                className="rounded p-1 text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="mt-4 space-y-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-neutral-700 dark:text-neutral-300">
                  Display Name (optional)
                </label>
                <input
                  type="text"
                  value={customName}
                  onChange={(e) => setCustomName(e.target.value)}
                  placeholder="e.g. Llama 4 8B"
                  className="w-full rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs text-neutral-900 focus:border-neutral-400 focus:outline-none dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-100"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-neutral-700 dark:text-neutral-300">
                  Direct Hugging Face .gguf URL
                </label>
                <input
                  type="url"
                  value={customUrl}
                  onChange={(e) => setCustomUrl(e.target.value)}
                  placeholder="https://huggingface.co/.../resolve/main/model.gguf"
                  className="w-full rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs text-neutral-900 focus:border-neutral-400 focus:outline-none dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-100"
                />
              </div>
              {customError && (
                <div className="text-xs text-red-600 dark:text-red-400">
                  {customError}
                </div>
              )}
              <div className="flex justify-end gap-2 pt-2">
                <button
                  onClick={() => setShowCustomModal(false)}
                  className="rounded-md border border-neutral-200 px-3 py-1.5 text-xs font-medium text-neutral-700 dark:border-neutral-700 dark:text-neutral-300"
                >
                  Cancel
                </button>
                <button
                  onClick={() => void handleSaveCustom()}
                  disabled={!customUrl.trim()}
                  className="rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white disabled:opacity-40 dark:bg-neutral-100 dark:text-neutral-950"
                >
                  Add to Library
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

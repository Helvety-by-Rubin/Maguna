import {
  Copy,
  Check,
  Download,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Sparkles,
  Square,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type {
  GeneratedImageRecord,
  ImageGenerateRequest,
  ImageRuntimeInfo,
  ModelCatalogEntry,
  RuntimeProgressEvent,
} from "../types";

interface ImageViewProps {
  models: ModelCatalogEntry[];
  imageRuntime: ImageRuntimeInfo | null;
  imageRuntimeProgress: RuntimeProgressEvent | null;
  installingImageRuntime: boolean;
  onInstallImageRuntime: () => void;
  onGoToModels: () => void;
}

const SIZE_PRESETS = [
  { label: "1:1 (1024×1024)", width: 1024, height: 1024 },
  { label: "16:9 (1280×720)", width: 1280, height: 720 },
  { label: "9:16 (720×1280)", width: 720, height: 1280 },
  { label: "Fast (512×512)", width: 512, height: 512 },
] as const;

export function ImageView({
  models,
  imageRuntime,
  imageRuntimeProgress,
  installingImageRuntime,
  onInstallImageRuntime,
  onGoToModels,
}: ImageViewProps) {
  const imageModels = models.filter((m) => m.capability === "image" && m.installed);
  const [selectedModelId, setSelectedModelId] = useState<string>(
    imageModels[0]?.id ?? ""
  );
  const [prompt, setPrompt] = useState("");
  const [sizeIdx, setSizeIdx] = useState(0);
  const [steps, setSteps] = useState(8);
  const [seedText, setSeedText] = useState("");
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [records, setRecords] = useState<GeneratedImageRecord[]>([]);
  const [previews, setPreviews] = useState<Record<string, string>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    if (!selectedModelId && imageModels.length > 0) {
      setSelectedModelId(imageModels[0].id);
    }
  }, [imageModels, selectedModelId]);

  useEffect(() => {
    let mounted = true;
    void api.listGeneratedImages().then((list) => {
      if (!mounted) return;
      setRecords(list);
      if (list.length > 0) setSelectedId((prev) => prev ?? list[0].id);
    });
    return () => {
      mounted = false;
    };
  }, []);

  useEffect(() => {
    for (const rec of records) {
      if (previews[rec.id]) continue;
      void api
        .readMediaDataUrl(rec.filePath)
        .then((url) => {
          setPreviews((prev) => (prev[rec.id] ? prev : { ...prev, [rec.id]: url }));
        })
        .catch(() => {});
    }
  }, [records, previews]);

  const activeRecord = records.find((r) => r.id === selectedId) ?? records[0] ?? null;
  const isReady = Boolean(imageRuntime?.installed && selectedModelId);

  const handleGenerate = async () => {
    const trimmed = prompt.trim();
    if (!trimmed || !isReady || generating) return;
    setError(null);
    setGenerating(true);
    try {
      const preset = SIZE_PRESETS[sizeIdx];
      const parsedSeed = seedText.trim() ? Number.parseInt(seedText.trim(), 10) : null;
      const req: ImageGenerateRequest = {
        modelId: selectedModelId,
        prompt: trimmed,
        negativePrompt: null,
        width: preset.width,
        height: preset.height,
        steps,
        seed: parsedSeed !== null && Number.isFinite(parsedSeed) ? parsedSeed : null,
      };
      const created = await api.generateImage(req);
      setRecords((prev) => [created, ...prev]);
      setSelectedId(created.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setGenerating(false);
    }
  };

  const handleAbort = async () => {
    await api.abortImageGeneration();
  };

  const handleDelete = async (id: string) => {
    await api.deleteGeneratedImage(id);
    setRecords((prev) => prev.filter((r) => r.id !== id));
    if (selectedId === id) {
      setSelectedId(null);
    }
  };

  const handleCopyPrompt = (id: string, text: string) => {
    void navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  return (
    <div className="flex h-full flex-1 flex-col overflow-hidden bg-white dark:bg-neutral-950">
      {/* Top Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-neutral-200 px-6 py-3 dark:border-neutral-800">
        <div className="flex items-center gap-2.5">
          <ImageIcon className="h-4 w-4 text-neutral-500" />
          <h1 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            Image Generation
          </h1>
          <span className="rounded-full border border-neutral-200 bg-neutral-50 px-2 py-0.5 text-[10px] font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-900">
            100% local · stable-diffusion.cpp
          </span>
        </div>

        <div className="flex items-center gap-2">
          {imageModels.length > 0 ? (
            <select
              value={selectedModelId}
              onChange={(e) => setSelectedModelId(e.target.value)}
              className="rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-800 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
            >
              {imageModels.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.quantization})
                </option>
              ))}
            </select>
          ) : (
            <button
              onClick={onGoToModels}
              className="rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-800 dark:text-neutral-300 dark:hover:bg-neutral-800"
            >
              Download Image Model
            </button>
          )}
        </div>
      </div>

      {/* Main Content */}
      <div className="flex flex-1 overflow-hidden">
        {/* Canvas */}
        <div className="flex flex-1 flex-col overflow-y-auto px-6 py-5">
          {error && (
            <div className="mb-4 rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
              {error}
            </div>
          )}

          {!imageRuntime?.installed ? (
            <div className="m-auto max-w-md space-y-4 rounded-xl border border-neutral-200 bg-neutral-50/70 p-6 text-center dark:border-neutral-800 dark:bg-neutral-900/60">
              <Sparkles className="mx-auto h-7 w-7 text-neutral-400" />
              <div className="space-y-1">
                <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                  Install Local Image Engine
                </h2>
                <p className="text-xs text-neutral-500">
                  Downloads the prebuilt MIT-licensed <code className="font-mono">stable-diffusion.cpp</code> binary for your hardware. No Python required.
                </p>
              </div>
              {installingImageRuntime && imageRuntimeProgress ? (
                <div className="space-y-1.5 text-left">
                  <div className="flex justify-between text-xs text-neutral-600 dark:text-neutral-400">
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
                <button
                  onClick={onInstallImageRuntime}
                  disabled={installingImageRuntime}
                  className="inline-flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-50 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                >
                  <Download className="h-3.5 w-3.5" />
                  Install Image Engine
                </button>
              )}
            </div>
          ) : imageModels.length === 0 ? (
            <div className="m-auto max-w-md space-y-3 rounded-xl border border-neutral-200 bg-neutral-50/70 p-6 text-center dark:border-neutral-800 dark:bg-neutral-900/60">
              <ImageIcon className="mx-auto h-7 w-7 text-neutral-400" />
              <div className="space-y-1">
                <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                  No Image Model Installed
                </h2>
                <p className="text-xs text-neutral-500">
                  Download <strong>Z-Image-Turbo</strong> (Apache 2.0) from the Model Library to start generating images offline.
                </p>
              </div>
              <button
                onClick={onGoToModels}
                className="inline-flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                Open Model Library
              </button>
            </div>
          ) : activeRecord ? (
            <div className="mx-auto flex w-full max-w-2xl flex-col items-center gap-4">
              <div className="relative w-full overflow-hidden rounded-xl border border-neutral-200 bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900">
                {previews[activeRecord.id] ? (
                  <img
                    src={previews[activeRecord.id]}
                    alt={activeRecord.prompt}
                    className="mx-auto max-h-[55vh] w-auto object-contain"
                  />
                ) : (
                  <div className="flex h-72 items-center justify-center text-xs text-neutral-400">
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    Loading preview…
                  </div>
                )}
              </div>

              <div className="flex w-full items-start justify-between gap-3 rounded-lg border border-neutral-200 bg-neutral-50/60 p-3 dark:border-neutral-800 dark:bg-neutral-900/50">
                <div className="min-w-0 flex-1 space-y-1">
                  <p className="text-xs leading-relaxed text-neutral-800 dark:text-neutral-200">
                    {activeRecord.prompt}
                  </p>
                  <div className="text-[11px] text-neutral-500">
                    {activeRecord.modelName} · {activeRecord.width}×{activeRecord.height} ·{" "}
                    {activeRecord.steps} steps · {(activeRecord.elapsedMs / 1000).toFixed(1)}s
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    onClick={() => handleCopyPrompt(activeRecord.id, activeRecord.prompt)}
                    title="Copy prompt"
                    className="rounded-md p-1.5 text-neutral-500 transition hover:bg-neutral-200/70 hover:text-neutral-900 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                  >
                    {copiedId === activeRecord.id ? (
                      <Check className="h-3.5 w-3.5 text-emerald-500" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                  </button>
                  <button
                    onClick={() => void api.revealFileInFolder(activeRecord.filePath)}
                    title="Show in folder"
                    className="rounded-md p-1.5 text-neutral-500 transition hover:bg-neutral-200/70 hover:text-neutral-900 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                  </button>
                  <button
                    onClick={() => void handleDelete(activeRecord.id)}
                    title="Delete image"
                    className="rounded-md p-1.5 text-neutral-500 transition hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/40 dark:hover:text-red-400"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </div>
          ) : (
            <div className="m-auto text-center text-xs text-neutral-400">
              Enter a prompt below to generate your first local image.
            </div>
          )}
        </div>

        {/* History Rail */}
        {records.length > 0 && (
          <div className="w-44 shrink-0 overflow-y-auto border-l border-neutral-200 p-3 dark:border-neutral-800">
            <div className="mb-2 text-[11px] font-medium text-neutral-500">
              History ({records.length})
            </div>
            <div className="space-y-2">
              {records.map((rec) => (
                <button
                  key={rec.id}
                  onClick={() => setSelectedId(rec.id)}
                  className={`block w-full overflow-hidden rounded-lg border text-left transition ${
                    activeRecord?.id === rec.id
                      ? "border-neutral-900 dark:border-neutral-100"
                      : "border-neutral-200 hover:border-neutral-400 dark:border-neutral-800 dark:hover:border-neutral-600"
                  }`}
                >
                  {previews[rec.id] ? (
                    <img
                      src={previews[rec.id]}
                      alt={rec.prompt}
                      className="aspect-square w-full object-cover"
                    />
                  ) : (
                    <div className="aspect-square w-full bg-neutral-100 dark:bg-neutral-900" />
                  )}
                  <div className="truncate px-2 py-1 text-[10px] text-neutral-600 dark:text-neutral-400">
                    {rec.prompt}
                  </div>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Bottom Composer */}
      <div className="border-t border-neutral-200 bg-neutral-50/50 px-6 py-4 dark:border-neutral-800 dark:bg-neutral-950">
        <div className="mx-auto max-w-3xl space-y-2.5">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <select
              value={sizeIdx}
              onChange={(e) => setSizeIdx(Number(e.target.value))}
              className="rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs text-neutral-700 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-300"
            >
              {SIZE_PRESETS.map((p, idx) => (
                <option key={p.label} value={idx}>
                  {p.label}
                </option>
              ))}
            </select>

            <label className="flex items-center gap-1.5 rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-neutral-600 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-300">
              <span>Steps</span>
              <input
                type="number"
                min={1}
                max={30}
                value={steps}
                onChange={(e) => setSteps(Math.max(1, Math.min(30, Number(e.target.value) || 8)))}
                className="w-10 bg-transparent text-right font-mono text-neutral-900 focus:outline-none dark:text-neutral-100"
              />
            </label>

            <input
              type="text"
              value={seedText}
              onChange={(e) => setSeedText(e.target.value.replace(/[^0-9-]/g, ""))}
              placeholder="Seed (random)"
              className="w-28 rounded-md border border-neutral-200 bg-white px-2.5 py-1 font-mono text-xs text-neutral-700 placeholder:font-sans placeholder:text-neutral-400 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-300"
            />
          </div>

          <div className="flex items-end gap-2">
            <textarea
              rows={2}
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  void handleGenerate();
                }
              }}
              placeholder={
                isReady
                  ? "Describe the image you want to generate…"
                  : "Install the Image Engine and download Z-Image-Turbo first…"
              }
              disabled={!isReady || generating}
              className="flex-1 resize-none rounded-lg border border-neutral-200 bg-white px-3.5 py-2.5 text-sm text-neutral-900 placeholder:text-neutral-400 focus:border-neutral-400 focus:outline-none disabled:opacity-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-100 dark:focus:border-neutral-600"
            />
            {generating ? (
              <button
                onClick={() => void handleAbort()}
                className="flex h-10 shrink-0 items-center gap-1.5 rounded-lg bg-red-600 px-4 text-xs font-medium text-white transition hover:bg-red-700"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
                Stop
              </button>
            ) : (
              <button
                onClick={() => void handleGenerate()}
                disabled={!isReady || !prompt.trim()}
                className="flex h-10 shrink-0 items-center gap-1.5 rounded-lg bg-neutral-900 px-4 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-40 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                <Sparkles className="h-3.5 w-3.5" />
                Generate
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

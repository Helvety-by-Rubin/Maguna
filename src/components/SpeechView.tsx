import { open } from "@tauri-apps/plugin-dialog";
import {
  FolderOpen,
  Loader2,
  Mic,
  Square,
  Trash2,
  Volume2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { ModelCatalogEntry, RuntimeInfo, SpeechRecord } from "../types";
import { TranscribePanel } from "./TranscribePanel";

interface SpeechViewProps {
  models: ModelCatalogEntry[];
  runtime: RuntimeInfo | null;
  hasTtsRuntime: boolean;
  onGoToModels: () => void;
}

const KOKORO_VOICES = [
  { id: "af_heart", label: "Heart (US Female)" },
  { id: "af_bella", label: "Bella (US Female)" },
  { id: "af_sarah", label: "Sarah (US Female)" },
  { id: "am_michael", label: "Michael (US Male)" },
  { id: "am_adam", label: "Adam (US Male)" },
  { id: "bf_emma", label: "Emma (UK Female)" },
  { id: "bm_george", label: "George (UK Male)" },
] as const;

const QWEN_LANGUAGES = [
  { id: "en", label: "English" },
  { id: "de", label: "German" },
  { id: "fr", label: "French" },
  { id: "it", label: "Italian" },
  { id: "es", label: "Spanish" },
  { id: "pt", label: "Portuguese" },
  { id: "ja", label: "Japanese" },
  { id: "ko", label: "Korean" },
  { id: "zh", label: "Chinese" },
  { id: "ru", label: "Russian" },
] as const;

export function SpeechView({
  models,
  runtime,
  hasTtsRuntime,
  onGoToModels,
}: SpeechViewProps) {
  const speechModels = models.filter((m) => m.capability === "speech" && m.installed);
  const [selectedModelId, setSelectedModelId] = useState<string>(
    speechModels[0]?.id ?? ""
  );
  const [mode, setMode] = useState<"speak" | "transcribe">("speak");
  const [text, setText] = useState("");
  const [voice, setVoice] = useState<string>("af_heart");
  const [language, setLanguage] = useState<string>("en");
  const [speakerFile, setSpeakerFile] = useState<string | null>(null);
  const [speakerText, setSpeakerText] = useState("");
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [records, setRecords] = useState<SpeechRecord[]>([]);
  const [audioUrls, setAudioUrls] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!selectedModelId && speechModels.length > 0) {
      setSelectedModelId(speechModels[0].id);
    }
  }, [speechModels, selectedModelId]);

  useEffect(() => {
    let mounted = true;
    void api.listSpeechRecords().then((list) => {
      if (mounted) setRecords(list);
    });
    return () => {
      mounted = false;
    };
  }, []);

  useEffect(() => {
    for (const rec of records) {
      if (audioUrls[rec.id]) continue;
      void api
        .readMediaDataUrl(rec.filePath)
        .then((url) => {
          setAudioUrls((prev) => (prev[rec.id] ? prev : { ...prev, [rec.id]: url }));
        })
        .catch(() => {});
    }
  }, [records, audioUrls]);

  const isKokoro = selectedModelId.startsWith("kokoro-");
  const isReady = Boolean(runtime?.installed && hasTtsRuntime && selectedModelId);

  const handlePickSpeaker = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Audio Reference", extensions: ["wav", "mp3"] }],
    });
    if (typeof selected === "string" && selected.length > 0) {
      setSpeakerFile(selected);
    }
  };

  const handleSynthesize = async () => {
    const trimmed = text.trim();
    if (!trimmed || !isReady || generating) return;
    setError(null);
    setGenerating(true);
    try {
      const created = await api.synthesizeSpeech({
        modelId: selectedModelId,
        text: trimmed,
        voice: isKokoro ? voice : null,
        language: isKokoro ? null : language,
        speakerFile: isKokoro ? null : speakerFile,
        speakerText: isKokoro || !speakerFile ? null : speakerText.trim() || null,
      });
      setRecords((prev) => [created, ...prev]);
    } catch (err) {
      setError(String(err));
    } finally {
      setGenerating(false);
    }
  };

  const handleAbort = async () => {
    await api.abortSpeechSynthesis();
  };

  const handleDelete = async (id: string) => {
    await api.deleteSpeechRecord(id);
    setRecords((prev) => prev.filter((r) => r.id !== id));
  };

  return (
    <div className="flex h-full flex-1 flex-col overflow-hidden bg-white dark:bg-neutral-950">
      {/* Top Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-neutral-200 px-6 py-3 dark:border-neutral-800">
        <div className="flex items-center gap-2.5">
          <Volume2 className="h-4 w-4 text-neutral-500" />
          <h1 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            Speech
          </h1>
          <div className="flex rounded-lg border border-neutral-200 bg-neutral-50 p-0.5 dark:border-neutral-800 dark:bg-neutral-900">
            {(
              [
                { id: "speak", label: "Text to Speech" },
                { id: "transcribe", label: "Speech to Text" },
              ] as const
            ).map(({ id, label }) => (
              <button
                key={id}
                onClick={() => setMode(id)}
                disabled={generating}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition ${
                  mode === id
                    ? "bg-white text-neutral-950 shadow-xs dark:bg-neutral-800 dark:text-neutral-50"
                    : "text-neutral-500 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          <span className="rounded-full border border-neutral-200 bg-neutral-50 px-2 py-0.5 text-[10px] font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-900">
            100% local · llama.cpp
          </span>
        </div>

        <div className="flex items-center gap-2">
          {mode === "transcribe" ? null : speechModels.length > 0 ? (
            <select
              value={selectedModelId}
              onChange={(e) => setSelectedModelId(e.target.value)}
              className="rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-800 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
            >
              {speechModels.map((m) => (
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
              Download Speech Model
            </button>
          )}
        </div>
      </div>

      {/* Main Content */}
      {mode === "transcribe" ? (
        <div className="flex-1 overflow-y-auto px-6 py-5">
          <div className="mx-auto max-w-3xl">
            <TranscribePanel models={models} runtime={runtime} onGoToModels={onGoToModels} />
          </div>
        </div>
      ) : (
      <div className="flex-1 overflow-y-auto px-6 py-5">
        <div className="mx-auto max-w-3xl space-y-5">
          {error && (
            <div className="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
              {error}
            </div>
          )}

          {!runtime?.installed || !hasTtsRuntime ? (
            <div className="rounded-xl border border-neutral-200 bg-neutral-50/70 p-6 text-center dark:border-neutral-800 dark:bg-neutral-900/60">
              <Volume2 className="mx-auto h-7 w-7 text-neutral-400" />
              <h2 className="mt-3 text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                {runtime?.installed ? "Update Local Engine for Speech" : "Install Local Engine"}
              </h2>
              <p className="mt-1 text-xs text-neutral-500">
                Text-to-speech runs directly through <code className="font-mono">llama-tts</code> in your llama.cpp engine. Install or update it from the Model Library.
              </p>
              <button
                onClick={onGoToModels}
                className="mt-4 inline-flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                Open Model Library
              </button>
            </div>
          ) : speechModels.length === 0 ? (
            <div className="rounded-xl border border-neutral-200 bg-neutral-50/70 p-6 text-center dark:border-neutral-800 dark:bg-neutral-900/60">
              <Volume2 className="mx-auto h-7 w-7 text-neutral-400" />
              <h2 className="mt-3 text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                No Speech Model Installed
              </h2>
              <p className="mt-1 text-xs text-neutral-500">
                Download <strong>Kokoro 82M</strong> (fast English, ~270 MB) or{" "}
                <strong>Qwen3-TTS 1.7B</strong> (10 languages incl. German + voice cloning) from the Model Library.
              </p>
              <button
                onClick={onGoToModels}
                className="mt-4 inline-flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                Open Model Library
              </button>
            </div>
          ) : (
            <div className="space-y-3 rounded-xl border border-neutral-200 bg-neutral-50/50 p-4 dark:border-neutral-800 dark:bg-neutral-900/40">
              <div className="flex flex-wrap items-center gap-2 text-xs">
                {isKokoro ? (
                  <label className="flex items-center gap-2">
                    <span className="text-neutral-500">Voice</span>
                    <select
                      value={voice}
                      onChange={(e) => setVoice(e.target.value)}
                      className="rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs text-neutral-800 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
                    >
                      {KOKORO_VOICES.map((v) => (
                        <option key={v.id} value={v.id}>
                          {v.label}
                        </option>
                      ))}
                    </select>
                  </label>
                ) : (
                  <>
                    <label className="flex items-center gap-2">
                      <span className="text-neutral-500">Language</span>
                      <select
                        value={language}
                        onChange={(e) => setLanguage(e.target.value)}
                        className="rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs text-neutral-800 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
                      >
                        {QWEN_LANGUAGES.map((l) => (
                          <option key={l.id} value={l.id}>
                            {l.label}
                          </option>
                        ))}
                      </select>
                    </label>

                    <button
                      onClick={() => void handlePickSpeaker()}
                      className="flex items-center gap-1.5 rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-300 dark:hover:bg-neutral-800"
                    >
                      <Mic className="h-3.5 w-3.5" />
                      {speakerFile
                        ? speakerFile.split(/[\\/]/).pop()
                        : "Reference Voice (.wav/.mp3)"}
                    </button>

                    {speakerFile && (
                      <button
                        onClick={() => {
                          setSpeakerFile(null);
                          setSpeakerText("");
                        }}
                        title="Clear reference voice"
                        className="rounded p-1 text-neutral-400 hover:bg-neutral-200/70 hover:text-neutral-700 dark:hover:bg-neutral-800"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </>
                )}
              </div>

              {!isKokoro && speakerFile && (
                <input
                  type="text"
                  value={speakerText}
                  onChange={(e) => setSpeakerText(e.target.value)}
                  placeholder="Optional transcript of the reference clip (improves voice cloning fidelity)…"
                  className="w-full rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs text-neutral-800 placeholder:text-neutral-400 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
                />
              )}

              <textarea
                rows={4}
                value={text}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => {
                  if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                    e.preventDefault();
                    void handleSynthesize();
                  }
                }}
                placeholder="Enter text to convert to speech…"
                disabled={generating}
                className="w-full resize-none rounded-lg border border-neutral-200 bg-white px-3.5 py-2.5 text-sm text-neutral-900 placeholder:text-neutral-400 focus:border-neutral-400 focus:outline-none disabled:opacity-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-100"
              />

              <div className="flex items-center justify-between">
                <span className="text-[11px] text-neutral-500">
                  {text.length} characters · Ctrl/Cmd + Enter to generate
                </span>
                {generating ? (
                  <button
                    onClick={() => void handleAbort()}
                    className="flex items-center gap-1.5 rounded-lg bg-red-600 px-4 py-2 text-xs font-medium text-white transition hover:bg-red-700"
                  >
                    <Square className="h-3.5 w-3.5 fill-current" />
                    Stop
                  </button>
                ) : (
                  <button
                    onClick={() => void handleSynthesize()}
                    disabled={!text.trim()}
                    className="flex items-center gap-1.5 rounded-lg bg-neutral-900 px-4 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 disabled:opacity-40 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                  >
                    <Volume2 className="h-3.5 w-3.5" />
                    Generate Speech
                  </button>
                )}
              </div>
            </div>
          )}

          {/* Speech History */}
          {records.length > 0 && (
            <div className="space-y-2.5">
              <h2 className="text-xs font-medium text-neutral-500">
                Generated Audio ({records.length})
              </h2>
              {records.map((rec) => (
                <div
                  key={rec.id}
                  className="space-y-2.5 rounded-xl border border-neutral-200 bg-white p-3.5 dark:border-neutral-800 dark:bg-neutral-950"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0 flex-1 space-y-1">
                      <p className="text-xs leading-relaxed text-neutral-800 dark:text-neutral-200">
                        {rec.text}
                      </p>
                      <div className="text-[11px] text-neutral-500">
                        {rec.modelName}
                        {rec.voice ? ` · ${rec.voice}` : ""}
                        {rec.language ? ` · ${rec.language.toUpperCase()}` : ""} ·{" "}
                        {(rec.elapsedMs / 1000).toFixed(1)}s
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1">
                      <button
                        onClick={() => void api.revealFileInFolder(rec.filePath)}
                        title="Show WAV file in folder"
                        className="rounded-md p-1.5 text-neutral-500 transition hover:bg-neutral-100 hover:text-neutral-900 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => void handleDelete(rec.id)}
                        title="Delete recording"
                        className="rounded-md p-1.5 text-neutral-500 transition hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/40 dark:hover:text-red-400"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                  {audioUrls[rec.id] ? (
                    <audio controls src={audioUrls[rec.id]} className="h-8 w-full" />
                  ) : (
                    <div className="flex items-center gap-1.5 text-xs text-neutral-400">
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      Loading audio…
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
      )}
    </div>
  );
}

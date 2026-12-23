import { Check, Copy, FileAudio, Loader2, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { decodeRecording, encodeWav, splitAtPauses } from "../lib/audio";
import type { ModelCatalogEntry, RuntimeInfo } from "../types";

interface TranscribePanelProps {
  models: ModelCatalogEntry[];
  runtime: RuntimeInfo | null;
  onGoToModels: () => void;
}

const LANGUAGES = [
  { id: "", label: "Detect automatically" },
  { id: "en", label: "English" },
  { id: "de", label: "German" },
  { id: "fr", label: "French" },
  { id: "it", label: "Italian" },
  { id: "es", label: "Spanish" },
  { id: "pt", label: "Portuguese" },
  { id: "nl", label: "Dutch" },
  { id: "pl", label: "Polish" },
  { id: "el", label: "Greek" },
  { id: "ar", label: "Arabic" },
  { id: "ja", label: "Japanese" },
  { id: "ko", label: "Korean" },
  { id: "vi", label: "Vietnamese" },
  { id: "zh", label: "Chinese" },
] as const;

export function TranscribePanel({ models, runtime, onGoToModels }: TranscribePanelProps) {
  const model = models.find((m) => m.capability === "transcription" && m.installed);
  const [language, setLanguage] = useState("");
  const [fileName, setFileName] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [transcript, setTranscript] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const runRef = useRef(0);

  const stop = () => {
    if (runRef.current === 0) return;
    runRef.current = 0;
    setStatus(null);
    void api.stopTranscription();
  };

  // Leaving the tab ends the run and frees the memory.
  useEffect(() => stop, []);

  const handleFile = async (file: File) => {
    if (!model) return;
    const run = Date.now();
    runRef.current = run;
    const active = () => runRef.current === run;
    setFileName(file.name);
    setTranscript("");
    setError(null);
    setStatus("Reading the recording…");
    try {
      const clips = splitAtPauses(await decodeRecording(file));
      if (!active()) return;
      if (clips.length === 0) throw new Error("No sound found in this recording.");
      setStatus("Loading the speech model…");
      await api.startTranscription(model.id);
      for (let i = 0; i < clips.length; i++) {
        if (!active()) return;
        setStatus(`Transcribing part ${i + 1} of ${clips.length}…`);
        const text = await api.transcribeClip(encodeWav(clips[i]), language);
        if (!active()) return;
        if (text) setTranscript((prev) => (prev ? `${prev} ${text}` : text));
      }
    } catch (err) {
      if (active()) setError(err instanceof Error ? err.message : String(err));
    } finally {
      if (active()) stop();
    }
  };

  const handleCopy = () => {
    void navigator.clipboard.writeText(transcript);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  if (!runtime?.installed || !model) {
    return (
      <div className="rounded-xl border border-neutral-200 bg-neutral-50/70 p-6 text-center dark:border-neutral-800 dark:bg-neutral-900/60">
        <FileAudio className="mx-auto h-7 w-7 text-neutral-400" />
        <h2 className="mt-3 text-sm font-semibold text-neutral-900 dark:text-neutral-100">
          {runtime?.installed ? "No Speech to Text Model Installed" : "Install Local Engine"}
        </h2>
        <p className="mt-1 text-xs text-neutral-500">
          {runtime?.installed ? (
            <>
              Download <strong>Cohere Transcribe 2.0</strong> (14 languages incl. German, ~2.1 GB) from the Model Library.
            </>
          ) : (
            "Speech to text runs in your llama.cpp engine. Install it from the Model Library."
          )}
        </p>
        <button
          onClick={onGoToModels}
          className="mt-4 inline-flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
        >
          Open Model Library
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {error && (
        <div className="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
          {error}
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-neutral-200 bg-neutral-50/50 p-4 dark:border-neutral-800 dark:bg-neutral-900/40">
        <label className="flex items-center gap-2 text-xs">
          <span className="text-neutral-500">Language</span>
          <select
            value={language}
            disabled={status !== null}
            onChange={(e) => setLanguage(e.target.value)}
            className="rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs text-neutral-800 focus:border-neutral-400 focus:outline-none disabled:opacity-60 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
          >
            {LANGUAGES.map((l) => (
              <option key={l.id} value={l.id}>
                {l.label}
              </option>
            ))}
          </select>
        </label>

        <input
          ref={inputRef}
          type="file"
          accept="audio/*"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) void handleFile(file);
          }}
        />
        {status !== null ? (
          <button
            onClick={stop}
            className="flex items-center gap-1.5 rounded-lg bg-red-600 px-4 py-2 text-xs font-medium text-white transition hover:bg-red-700"
          >
            <Square className="h-3.5 w-3.5 fill-current" />
            Stop
          </button>
        ) : (
          <button
            onClick={() => inputRef.current?.click()}
            className="flex items-center gap-1.5 rounded-lg bg-neutral-900 px-4 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
          >
            <FileAudio className="h-3.5 w-3.5" />
            Choose Recording
          </button>
        )}
      </div>

      {(status !== null || transcript) && (
        <div className="space-y-2.5 rounded-xl border border-neutral-200 p-4 dark:border-neutral-800">
          <div className="flex items-center justify-between gap-3 text-[11px] text-neutral-500">
            <span className="truncate">{fileName}</span>
            {status !== null ? (
              <span className="flex shrink-0 items-center gap-1.5">
                <Loader2 className="h-3 w-3 animate-spin" />
                {status}
              </span>
            ) : (
              <button
                onClick={handleCopy}
                className="flex shrink-0 items-center gap-1 transition hover:text-neutral-800 dark:hover:text-neutral-200"
              >
                {copied ? (
                  <Check className="h-3 w-3 text-emerald-500" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
                {copied ? "Copied" : "Copy"}
              </button>
            )}
          </div>
          {transcript && (
            <p className="text-sm leading-relaxed whitespace-pre-wrap text-neutral-900 dark:text-neutral-100">
              {transcript}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

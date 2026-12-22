import { FolderOpen, Sparkles, X } from "lucide-react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { AppSettings, HardwareProfile } from "../types";
import { formatGbFromMb } from "../lib/api";
import { UpdateSettings } from "./UpdateSettings";

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
  settings: AppSettings;
  onSave: (next: AppSettings) => Promise<void>;
  hardware: HardwareProfile | null;
  dataDir: string;
}

export function SettingsModal({
  open,
  onClose,
  settings,
  onSave,
  hardware,
  dataDir,
}: SettingsModalProps) {
  if (!open) return null;

  const update = (patch: Partial<AppSettings>) => {
    void onSave({ ...settings, ...patch });
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]">
      <div className="w-full max-w-lg rounded-xl border border-neutral-200 bg-white shadow-2xl dark:border-neutral-800 dark:bg-neutral-900">
        <div className="flex items-center justify-between border-b border-neutral-200 px-5 py-3.5 dark:border-neutral-800">
          <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            Settings
          </h2>
          <button
            onClick={onClose}
            className="rounded-md p-1 text-neutral-400 transition hover:bg-neutral-100 hover:text-neutral-700 dark:hover:bg-neutral-800 dark:hover:text-neutral-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-5 p-5 text-sm">
          {/* Theme */}
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="font-medium text-neutral-900 dark:text-neutral-100">
                Appearance
              </div>
              <div className="text-xs text-neutral-500">
                Choose light, dark, or match your OS
              </div>
            </div>
            <div className="flex rounded-lg border border-neutral-200 p-0.5 dark:border-neutral-800">
              {(["system", "light", "dark"] as const).map((t) => (
                <button
                  key={t}
                  onClick={() => update({ theme: t })}
                  className={`rounded-md px-2.5 py-1 text-xs font-medium capitalize transition ${
                    settings.theme === t
                      ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                      : "text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                  }`}
                >
                  {t}
                </button>
              ))}
            </div>
          </div>

          {/* Context window */}
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="font-medium text-neutral-900 dark:text-neutral-100">
                Context Window
              </div>
              <div className="text-xs text-neutral-500">
                Lower values save GPU VRAM on smaller cards
              </div>
            </div>
            <select
              value={settings.contextSize}
              onChange={(e) => update({ contextSize: Number(e.target.value) })}
              className="rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-800 dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-200"
            >
              <option value={8192}>8,192 tokens (Light)</option>
              <option value={16384}>16,384 tokens (Balanced)</option>
              <option value={32768}>32,768 tokens (Long)</option>
            </select>
          </div>

          {/* GPU Backend */}
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="font-medium text-neutral-900 dark:text-neutral-100">
                Accelerator Backend
              </div>
              <div className="text-xs text-neutral-500">
                Used when installing or updating the local engine
              </div>
            </div>
            <select
              value={settings.gpuBackend}
              onChange={(e) =>
                update({
                  gpuBackend: e.target.value as AppSettings["gpuBackend"],
                })
              }
              className="rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-800 dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-200"
            >
              <option value="auto">
                Auto ({hardware?.recommendedBackend.toUpperCase() ?? "Detect"})
              </option>
              <option value="cuda">NVIDIA CUDA</option>
              <option value="vulkan">Vulkan (AMD / Intel / NVIDIA)</option>
              <option value="metal">Apple Metal</option>
              <option value="cpu">CPU Only</option>
            </select>
          </div>

          {/* Hardware summary */}
          {hardware && (
            <div className="rounded-lg border border-neutral-200 bg-neutral-50 p-3 text-xs dark:border-neutral-800 dark:bg-neutral-950">
              <div className="font-medium text-neutral-800 dark:text-neutral-200">
                Detected Hardware
              </div>
              <div className="mt-1 space-y-0.5 text-neutral-500">
                <div>
                  GPU: {hardware.gpuName ?? "None detected"}
                  {hardware.gpuVramMb
                    ? ` (${formatGbFromMb(hardware.gpuVramMb)}${hardware.unifiedMemory ? " unified" : " VRAM"})`
                    : ""}
                </div>
                <div>
                  RAM: {formatGbFromMb(hardware.totalRamMb)} total ·{" "}
                  {hardware.cpuCores} CPU cores ({hardware.os}/{hardware.arch})
                </div>
              </div>
            </div>
          )}

          {/* Local Storage */}
          <div className="flex items-center justify-between gap-4">
            <div className="min-w-0">
              <div className="font-medium text-neutral-900 dark:text-neutral-100">
                Local Data Folder
              </div>
              <div className="truncate text-xs text-neutral-500">{dataDir}</div>
            </div>
            <button
              onClick={() => void revealItemInDir(dataDir)}
              className="flex shrink-0 items-center gap-1.5 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Open
            </button>
          </div>

          <UpdateSettings
            automatic={settings.checkForUpdates}
            onAutomaticChange={(checkForUpdates) => update({ checkForUpdates })}
          />

          {/* Local Coding Agent note */}
          <div className="flex items-start gap-2.5 rounded-lg border border-dashed border-neutral-300 px-3 py-2.5 text-xs text-neutral-500 dark:border-neutral-700">
            <Sparkles className="mt-0.5 h-3.5 w-3.5 shrink-0 text-neutral-400" />
            <div>
              <span className="font-medium text-neutral-700 dark:text-neutral-300">
                Coding Agent:
              </span>{" "}
              Mount one or more folders in the Code tab to enable local file reading, search, edits, and shell commands. Edits and commands need your approval; approved commands are not sandboxed.
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

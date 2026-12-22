import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import { releaseUrl, updateLabel, useUpdate } from "../hooks/useUpdate";
import { api } from "../lib/api";

interface UpdateSettingsProps {
  automatic: boolean;
  onAutomaticChange: (automatic: boolean) => void;
}

const buttonClass =
  "shrink-0 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium tabular-nums text-neutral-700 transition hover:bg-neutral-100 disabled:opacity-60 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800";

export function UpdateSettings({ automatic, onAutomaticChange }: UpdateSettingsProps) {
  const { status, error, apply, busy } = useUpdate();
  const [version, setVersion] = useState("");
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<string | null>(null);

  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);

  const check = async () => {
    setChecking(true);
    setResult(null);
    try {
      const found = await api.checkForUpdates();
      if (found.state === "idle") setResult("You have the latest version.");
    } catch (e) {
      setResult(String(e));
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-4">
        <div>
          <div className="font-medium text-neutral-900 dark:text-neutral-100">
            Maguna {version}
          </div>
          <div role="status" className="text-xs text-neutral-500">
            {error ?? result ?? "Updates install only when you choose to"}
          </div>
        </div>
        {status.state === "idle" ? (
          <button className={buttonClass} disabled={checking} onClick={() => void check()}>
            {checking ? "Checking…" : "Check for updates"}
          </button>
        ) : (
          <div className="flex shrink-0 gap-2">
            <button
              className={buttonClass}
              onClick={() => void openUrl(releaseUrl(status.version))}
            >
              What's new
            </button>
            <button className={buttonClass} disabled={busy} onClick={() => void apply()}>
              {updateLabel(status)}
            </button>
          </div>
        )}
      </div>
      <label className="flex items-center gap-2 text-xs text-neutral-600 dark:text-neutral-400">
        <input
          type="checkbox"
          checked={automatic}
          onChange={(e) => onAutomaticChange(e.target.checked)}
        />
        Check GitHub for new Maguna versions automatically
      </label>
    </div>
  );
}

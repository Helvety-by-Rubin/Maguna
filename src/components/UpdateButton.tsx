import { Download, Loader2, RotateCw } from "lucide-react";
import { updateLabel, useUpdate } from "../hooks/useUpdate";

/** Shown in the sidebar only while there is an update to act on. */
export function UpdateButton() {
  const { status, error, apply, busy } = useUpdate();
  if (status.state === "idle") return null;

  const Icon = busy ? Loader2 : status.state === "ready" ? RotateCw : Download;
  return (
    <div className="px-3 pb-3">
      <button
        onClick={() => void apply()}
        disabled={busy}
        className="flex w-full items-center gap-2 rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-medium tabular-nums text-neutral-800 transition hover:bg-neutral-100 disabled:opacity-60 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
      >
        <Icon className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
        {updateLabel(status)}
      </button>
      {error && (
        <p role="alert" className="mt-1.5 text-[11px] text-red-600 dark:text-red-400">
          {error}
        </p>
      )}
    </div>
  );
}

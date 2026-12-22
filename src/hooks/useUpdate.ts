import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { UpdateStatus } from "../types";

export function releaseUrl(version: string) {
  return `https://github.com/Helvety-by-Rubin/Maguna/releases/tag/v${version}`;
}

export function useUpdate() {
  const [status, setStatus] = useState<UpdateStatus>({ state: "idle" });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const unlisten = listen<UpdateStatus>("app-update:status", (event) =>
      setStatus(event.payload)
    );
    void unlisten
      .then(api.getUpdateStatus)
      .then((current) => {
        if (active) setStatus(current);
      })
      .catch(() => {});
    return () => {
      active = false;
      void unlisten.then((stop) => stop());
    };
  }, []);

  const apply = async () => {
    setError(null);
    try {
      if (status.state === "available" && status.manual) {
        await openUrl(releaseUrl(status.version));
      } else {
        await api.installUpdate();
      }
    } catch (e) {
      setError(String(e));
    }
  };

  return {
    status,
    error,
    apply,
    busy: status.state === "downloading" || status.state === "installing",
  };
}

export function updateLabel(status: UpdateStatus) {
  switch (status.state) {
    case "idle":
      return "";
    case "available":
      return status.manual ? `Get ${status.version}` : `Update to ${status.version}`;
    case "downloading":
      return status.percent === null ? "Downloading…" : `Downloading ${status.percent}%`;
    case "ready":
      return "Restart to update";
    case "installing":
      return "Installing…";
  }
}

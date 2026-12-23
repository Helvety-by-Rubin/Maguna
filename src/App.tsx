import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { ChatView } from "./components/ChatView";
import { ImageView } from "./components/ImageView";
import { ModelsView } from "./components/ModelsView";
import { ProjectsView } from "./components/ProjectsView";
import { SettingsModal } from "./components/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import { SpeechView } from "./components/SpeechView";
import { api } from "./lib/api";
import type {
  AppSettings,
  ChatDeltaEvent,
  ChatDoneEvent,
  ChatErrorEvent,
  ChatToolEvent,
  Conversation,
  ConversationSummary,
  DownloadProgressEvent,
  HardwareProfile,
  ImageRuntimeInfo,
  ModelCatalogEntry,
  NavTab,
  Project,
  ReasoningEffort,
  RuntimeInfo,
  RuntimeProgressEvent,
  RuntimeUpdateStatus,
  TaskPreset,
  ToolApprovalRequest,
  ToolCallRecord,
} from "./types";

interface StreamingDraft {
  conversationId: string;
  messageId: string;
  content: string;
  reasoning: string;
  toolCalls: ToolCallRecord[];
}

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("chat");
  const [projects, setProjects] = useState<Project[]>([]);
  const [pendingApproval, setPendingApproval] =
    useState<ToolApprovalRequest | null>(null);
  const [hardware, setHardware] = useState<HardwareProfile | null>(null);
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [runtimeUpdate, setRuntimeUpdate] =
    useState<RuntimeUpdateStatus | null>(null);
  const [checkingRuntimeUpdate, setCheckingRuntimeUpdate] = useState(false);
  const [runtimeProgress, setRuntimeProgress] =
    useState<RuntimeProgressEvent | null>(null);
  const [installingRuntime, setInstallingRuntime] = useState(false);

  const [imageRuntime, setImageRuntime] = useState<ImageRuntimeInfo | null>(null);
  const [imageRuntimeProgress, setImageRuntimeProgress] =
    useState<RuntimeProgressEvent | null>(null);
  const [installingImageRuntime, setInstallingImageRuntime] = useState(false);
  const [hasTtsRuntime, setHasTtsRuntime] = useState(false);

  const [models, setModels] = useState<ModelCatalogEntry[]>([]);
  const [downloads, setDownloads] = useState<
    Record<string, DownloadProgressEvent>
  >({});
  const [loadingModelId, setLoadingModelId] = useState<string | null>(null);
  const [modelsError, setModelsError] = useState<string | null>(null);

  const [conversations, setConversations] = useState<ConversationSummary[]>([]);
  const [activeConv, setActiveConv] = useState<Conversation | null>(null);
  const [streaming, setStreaming] = useState<StreamingDraft | null>(null);
  const [chatError, setChatError] = useState<string | null>(null);

  const [settings, setSettings] = useState<AppSettings>({
    contextSize: 16384,
    gpuBackend: "auto",
    theme: "system",
    checkForUpdates: true,
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [dataDir, setDataDir] = useState("");

  // Theme application
  useEffect(() => {
    const root = document.documentElement;
    const apply = () => {
      const dark =
        settings.theme === "dark" ||
        (settings.theme === "system" &&
          window.matchMedia("(prefers-color-scheme: dark)").matches);
      root.classList.toggle("dark", dark);
    };
    apply();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings.theme]);

  const refreshModels = useCallback(async () => {
    const list = await api.listModels();
    setModels(list);
    return list;
  }, []);

  const refreshConversations = useCallback(async () => {
    const list = await api.listConversations();
    setConversations(list);
    return list;
  }, []);

  const refreshProjects = useCallback(async () => {
    const list = await api.listProjects();
    setProjects(list);
    return list;
  }, []);

  // Bootstrap app state
  useEffect(() => {
    let mounted = true;
    void (async () => {
      try {
        const [
          hw,
          rt,
          imgRt,
          ttsReady,
          modelList,
          convList,
          projectList,
          loadedSettings,
          dir,
        ] = await Promise.all([
          api.getHardwareProfile(),
          api.getRuntimeStatus(),
          api.getImageRuntimeStatus(),
          api.hasTtsRuntime(),
          api.listModels(),
          api.listConversations(),
          api.listProjects(),
          api.getSettings(),
          api.getDataDir(),
        ]);
        if (!mounted) return;
        setHardware(hw);
        setRuntime(rt);
        setImageRuntime(imgRt);
        setHasTtsRuntime(ttsReady);
        setModels(modelList);
        setConversations(convList);
        setProjects(projectList);
        setSettings(loadedSettings);
        setDataDir(dir);

        if (convList.length > 0) {
          const first = await api.getConversation(convList[0].id);
          if (mounted) setActiveConv(first);
        } else {
          const created = await api.createConversation("chat", null, "none");
          if (mounted) {
            setActiveConv(created);
            setConversations([
              {
                id: created.id,
                title: created.title,
                preset: created.preset,
                updatedAt: created.updatedAt,
                messageCount: 0,
              },
            ]);
          }
        }

        // If no runtime or no models installed yet, open Models tab on first run
        const hasInstalled = modelList.some((m) => m.installed);
        if (!rt.installed || !hasInstalled) {
          setActiveTab("models");
        }
      } catch (err) {
        console.error("Bootstrap error:", err);
      }
    })();
    return () => {
      mounted = false;
    };
  }, []);

  // Subscribe to Tauri backend events
  useEffect(() => {
    const unsubs: Array<() => void> = [];

    void listen<RuntimeProgressEvent>("runtime:progress", (ev) => {
      setRuntimeProgress(ev.payload);
    }).then((fn) => unsubs.push(fn));

    void listen<RuntimeProgressEvent>("image_runtime:progress", (ev) => {
      setImageRuntimeProgress(ev.payload);
    }).then((fn) => unsubs.push(fn));

    void listen<DownloadProgressEvent>("download:progress", (ev) => {
      const p = ev.payload;
      setDownloads((prev) => ({ ...prev, [p.modelId]: p }));
      if (p.status === "completed" || p.status === "cancelled") {
        void refreshModels();
      }
    }).then((fn) => unsubs.push(fn));

    void listen<ChatDeltaEvent>("chat:delta", (ev) => {
      const { conversationId, messageId, contentDelta, reasoningDelta } =
        ev.payload;
      setStreaming((prev) => {
        if (!prev || prev.messageId !== messageId) {
          return {
            conversationId,
            messageId,
            content: contentDelta,
            reasoning: reasoningDelta,
            toolCalls: [],
          };
        }
        return {
          ...prev,
          content: prev.content + contentDelta,
          reasoning: prev.reasoning + reasoningDelta,
        };
      });
    }).then((fn) => unsubs.push(fn));

    void listen<ChatToolEvent>("chat:tool_event", (ev) => {
      const { conversationId, messageId, toolCall } = ev.payload;
      setStreaming((prev) => {
        if (!prev || prev.messageId !== messageId) {
          return {
            conversationId,
            messageId,
            content: "",
            reasoning: "",
            toolCalls: [toolCall],
          };
        }
        const idx = prev.toolCalls.findIndex((t) => t.id === toolCall.id);
        const nextTools =
          idx >= 0
            ? prev.toolCalls.map((t, i) => (i === idx ? toolCall : t))
            : [...prev.toolCalls, toolCall];
        return { ...prev, toolCalls: nextTools };
      });
    }).then((fn) => unsubs.push(fn));

    void listen<ToolApprovalRequest>("tool:approval_request", (ev) => {
      setPendingApproval(ev.payload);
    }).then((fn) => unsubs.push(fn));

    void listen<ChatDoneEvent>("chat:done", (ev) => {
      const { conversationId, message } = ev.payload;
      setStreaming(null);
      setPendingApproval(null);
      setActiveConv((prev) => {
        if (!prev || prev.id !== conversationId) return prev;
        if (
          !message.content &&
          !message.reasoning &&
          message.toolCalls.length === 0
        ) {
          return prev;
        }
        return {
          ...prev,
          messages: [...prev.messages, message],
          updatedAt: message.createdAt,
        };
      });
      void refreshConversations();
    }).then((fn) => unsubs.push(fn));

    void listen<ChatErrorEvent>("chat:error", (ev) => {
      setStreaming(null);
      setPendingApproval(null);
      setChatError(ev.payload.error);
    }).then((fn) => unsubs.push(fn));

    return () => {
      for (const fn of unsubs) fn();
    };
  }, [refreshConversations, refreshModels]);

  const checkRuntimeForUpdates = useCallback(async () => {
    setCheckingRuntimeUpdate(true);
    try {
      const status = await api.checkRuntimeUpdate();
      setRuntimeUpdate(status);
    } catch {
      // Offline or GitHub rate limit — keep UI quiet and functional
    } finally {
      setCheckingRuntimeUpdate(false);
    }
  }, []);

  // Refresh model list when window regains focus (e.g. after deleting files in Explorer/Finder)
  useEffect(() => {
    const onFocus = () => {
      if (activeTab === "models") {
        void refreshModels();
      }
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [activeTab, refreshModels]);

  // Check for runtime updates when viewing Models tab or changing backend
  useEffect(() => {
    if (activeTab === "models" && runtime?.installed) {
      void checkRuntimeForUpdates();
    }
  }, [activeTab, runtime?.installed, settings.gpuBackend, checkRuntimeForUpdates]);

  const handleInstallRuntime = async () => {
    setModelsError(null);
    setInstallingRuntime(true);
    try {
      const info = await api.installRuntime();
      setRuntime(info);
      setHasTtsRuntime(await api.hasTtsRuntime());
      setRuntimeUpdate((prev) =>
        prev
          ? {
              ...prev,
              latestVersion: info.version ?? prev.latestVersion,
              updateAvailable: false,
              backendChanged: false,
              targetBackend: info.backend ?? prev.targetBackend,
            }
          : null
      );
    } catch (err) {
      setModelsError(String(err));
    } finally {
      setInstallingRuntime(false);
    }
  };

  const handleInstallImageRuntime = async () => {
    setModelsError(null);
    setInstallingImageRuntime(true);
    try {
      const info = await api.installImageRuntime();
      setImageRuntime(info);
    } catch (err) {
      setModelsError(String(err));
    } finally {
      setInstallingImageRuntime(false);
    }
  };

  const handleDownloadModel = async (modelId: string) => {
    setModelsError(null);
    setDownloads((prev) => {
      if (prev[modelId]?.status !== "error") return prev;
      const next = { ...prev };
      delete next[modelId];
      return next;
    });
    try {
      await api.downloadModel(modelId);
    } catch (err) {
      setModelsError(String(err));
    }
  };

  const handleCancelDownload = async (modelId: string) => {
    await api.cancelDownload(modelId);
  };

  const handleDeleteModel = async (modelId: string) => {
    setModelsError(null);
    try {
      await api.deleteModel(modelId);
      setRuntime(await api.getRuntimeStatus());
      await refreshModels();
    } catch (err) {
      setModelsError(String(err));
    }
  };

  const handleLoadModel = async (modelId: string) => {
    setModelsError(null);
    setChatError(null);
    setLoadingModelId(modelId);
    try {
      const info = await api.loadModel(modelId);
      setRuntime(info);
    } catch (err) {
      setModelsError(String(err));
      setChatError(String(err));
    } finally {
      setLoadingModelId(null);
    }
  };

  const handleUnloadModel = async () => {
    const info = await api.unloadModel();
    setRuntime(info);
  };

  const handleImportLocal = async (filePath: string) => {
    setModelsError(null);
    try {
      await api.importLocalGguf(filePath);
      await refreshModels();
    } catch (err) {
      setModelsError(String(err));
    }
  };

  const handleAddCustomHf = async (name: string, url: string) => {
    await api.addCustomHfModel(name, url);
    await refreshModels();
  };

  const handleNewConversation = async () => {
    setChatError(null);
    const created = await api.createConversation(
      activeConv?.preset ?? "chat",
      activeConv?.targetLanguage ?? null,
      activeConv?.reasoningEffort ?? "none"
    );
    setActiveConv(created);
    setActiveTab("chat");
    await refreshConversations();
  };

  const handleSelectConversation = async (id: string) => {
    setChatError(null);
    const conv = await api.getConversation(id);
    setActiveConv(conv);
  };

  const handleDeleteConversation = async (id: string) => {
    await api.deleteConversation(id);
    const list = await refreshConversations();
    if (activeConv?.id === id) {
      if (list.length > 0) {
        setActiveConv(await api.getConversation(list[0].id));
      } else {
        const created = await api.createConversation("chat", null, "none");
        setActiveConv(created);
        await refreshConversations();
      }
    }
  };

  const handleUpdatePreset = async (preset: TaskPreset) => {
    if (!activeConv) return;
    const defaultReasoning: ReasoningEffort =
      preset === "translate" ? "none" : activeConv.reasoningEffort;
    const updated = await api.updateConversationMeta({
      id: activeConv.id,
      preset,
      targetLanguage:
        preset === "translate"
          ? (activeConv.targetLanguage ?? "English")
          : activeConv.targetLanguage,
      reasoningEffort: defaultReasoning,
    });
    setActiveConv(updated);
    await refreshConversations();
  };

  const handleUpdateTargetLanguage = async (lang: string) => {
    if (!activeConv) return;
    const updated = await api.updateConversationMeta({
      id: activeConv.id,
      targetLanguage: lang,
    });
    setActiveConv(updated);
  };

  const handleUpdateReasoning = async (effort: ReasoningEffort) => {
    if (!activeConv) return;
    const updated = await api.updateConversationMeta({
      id: activeConv.id,
      reasoningEffort: effort,
    });
    setActiveConv(updated);
  };

  const handleSendMessage = async (prompt: string, images: string[]) => {
    if (!activeConv) return;
    setChatError(null);
    try {
      const updated = await api.sendMessage(activeConv.id, prompt, images);
      setActiveConv(updated);
      await refreshConversations();
    } catch (err) {
      setChatError(String(err));
    }
  };

  const handleAbort = async () => {
    setPendingApproval(null);
    await api.abortGeneration();
  };

  const handleRespondApproval = async (requestId: string, approved: boolean) => {
    setPendingApproval(null);
    await api.respondToolApproval(requestId, approved);
  };

  const handleUpdateProject = async (projectId: string | null) => {
    if (!activeConv) return;
    const updated = await api.updateConversationMeta({
      id: activeConv.id,
      projectId,
      clearProject: projectId === null,
    });
    setActiveConv(updated);
  };

  const handleCreateProject = async (name: string, roots: string[]) => {
    await api.createProject(name, roots);
    await refreshProjects();
  };

  const handleEditProject = async (id: string, name: string, roots: string[]) => {
    await api.updateProject(id, name, roots);
    await refreshProjects();
  };

  const handleDeleteProject = async (id: string) => {
    await api.deleteProject(id);
    await refreshProjects();
    if (activeConv?.projectId === id) {
      await handleUpdateProject(null);
    }
  };

  const handleStartCodeInProject = async (projectId: string) => {
    setChatError(null);
    const created = await api.createConversation("code", null, "none");
    const bound = await api.updateConversationMeta({
      id: created.id,
      preset: "code",
      projectId,
    });
    setActiveConv(bound);
    setActiveTab("chat");
    await refreshConversations();
  };

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await api.saveSettings(next);
    setSettings(saved);
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-white text-neutral-900 dark:bg-neutral-950 dark:text-neutral-100">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        conversations={conversations}
        activeConversationId={activeConv?.id ?? null}
        onSelectConversation={(id) => void handleSelectConversation(id)}
        onNewConversation={() => void handleNewConversation()}
        onDeleteConversation={(id) => void handleDeleteConversation(id)}
        runtime={runtime}
        models={models}
        projectCount={projects.length}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      {activeTab === "chat" ? (
        <ChatView
          conversation={activeConv}
          models={models}
          projects={projects}
          runtime={runtime}
          loadingModelId={loadingModelId}
          streaming={
            streaming && streaming.conversationId === activeConv?.id
              ? streaming
              : null
          }
          pendingApproval={pendingApproval}
          chatError={chatError}
          onSelectModel={(id) => void handleLoadModel(id)}
          onUpdatePreset={(p) => void handleUpdatePreset(p)}
          onUpdateProject={(pid) => void handleUpdateProject(pid)}
          onUpdateTargetLanguage={(l) => void handleUpdateTargetLanguage(l)}
          onUpdateReasoning={(r) => void handleUpdateReasoning(r)}
          onSendMessage={(p, images) => void handleSendMessage(p, images)}
          onAbort={() => void handleAbort()}
          onRespondApproval={(reqId, ok) => void handleRespondApproval(reqId, ok)}
          onGoToModels={() => setActiveTab("models")}
          onGoToProjects={() => setActiveTab("projects")}
        />
      ) : activeTab === "projects" ? (
        <ProjectsView
          projects={projects}
          onCreateProject={handleCreateProject}
          onUpdateProject={handleEditProject}
          onDeleteProject={handleDeleteProject}
          onOpenFolder={(p) => void api.openFolder(p)}
          onStartCodeChat={(pid) => void handleStartCodeInProject(pid)}
        />
      ) : activeTab === "image" ? (
        <ImageView
          models={models}
          imageRuntime={imageRuntime}
          imageRuntimeProgress={imageRuntimeProgress}
          installingImageRuntime={installingImageRuntime}
          onInstallImageRuntime={() => void handleInstallImageRuntime()}
          onGoToModels={() => setActiveTab("models")}
        />
      ) : activeTab === "speech" ? (
        <SpeechView
          models={models}
          runtime={runtime}
          hasTtsRuntime={hasTtsRuntime}
          onGoToModels={() => setActiveTab("models")}
        />
      ) : (
        <ModelsView
          hardware={hardware}
          runtime={runtime}
          runtimeUpdate={runtimeUpdate}
          checkingRuntimeUpdate={checkingRuntimeUpdate}
          runtimeProgress={runtimeProgress}
          installingRuntime={installingRuntime}
          imageRuntime={imageRuntime}
          imageRuntimeProgress={imageRuntimeProgress}
          installingImageRuntime={installingImageRuntime}
          models={models}
          downloads={downloads}
          loadingModelId={loadingModelId}
          errorBanner={modelsError}
          onInstallRuntime={() => void handleInstallRuntime()}
          onInstallImageRuntime={() => void handleInstallImageRuntime()}
          onCheckRuntimeUpdate={() => void checkRuntimeForUpdates()}
          onDownloadModel={(id) => void handleDownloadModel(id)}
          onCancelDownload={(id) => void handleCancelDownload(id)}
          onDeleteModel={(id) => void handleDeleteModel(id)}
          onLoadModel={(id) => void handleLoadModel(id)}
          onUnloadModel={() => void handleUnloadModel()}
          onOpenImageTab={() => setActiveTab("image")}
          onOpenSpeechTab={() => setActiveTab("speech")}
          onImportLocal={(path) => void handleImportLocal(path)}
          onAddCustomHf={handleAddCustomHf}
          onOpenModelsFolder={() => void api.openModelsFolder()}
          onRevealModel={(id) => void api.revealModelInFolder(id)}
        />
      )}

      <SettingsModal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        settings={settings}
        onSave={handleSaveSettings}
        hardware={hardware}
        dataDir={dataDir}
      />
    </div>
  );
}

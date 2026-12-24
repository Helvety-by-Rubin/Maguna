import {
  ArrowUp,
  Brain,
  Check,
  ChevronDown,
  ChevronRight,
  Code2,
  Copy,
  Download,
  FolderGit2,
  HelpCircle,
  ImagePlus,
  Languages,
  Loader2,
  MessageSquare,
  ShieldAlert,
  Square,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { MAX_IMAGES, toImageDataUrl } from "../lib/images";
import type {
  Conversation,
  ModelCatalogEntry,
  Project,
  ReasoningEffort,
  RuntimeInfo,
  TaskPreset,
  ToolApprovalRequest,
  ToolCallRecord,
} from "../types";
import { MagunaLogo } from "./MagunaLogo";

/** Replies must not reach the network on their own: images are never loaded, and links open in the browser on click. */
const MARKDOWN_COMPONENTS: Components = {
  img: ({ alt, src }) => <span>[Image: {alt || src}]</span>,
  a: ({ href, children }) => (
    <a
      href={href}
      title={href}
      onClick={(event) => {
        event.preventDefault();
        if (href && /^(https?|mailto):/i.test(href)) void openUrl(href);
      }}
      onAuxClick={(event) => event.preventDefault()}
    >
      {children}
    </a>
  ),
};

const LANGUAGES = [
  "English",
  "German",
  "French",
  "Italian",
  "Spanish",
  "Portuguese",
  "Japanese",
  "Chinese",
  "Dutch",
  "Polish",
];

interface StreamingDraft {
  messageId: string;
  content: string;
  reasoning: string;
  toolCalls: ToolCallRecord[];
}

interface ChatViewProps {
  conversation: Conversation | null;
  models: ModelCatalogEntry[];
  projects: Project[];
  runtime: RuntimeInfo | null;
  loadingModelId: string | null;
  streaming: StreamingDraft | null;
  pendingApproval: ToolApprovalRequest | null;
  chatError: string | null;
  onSelectModel: (modelId: string) => void;
  onUpdatePreset: (preset: TaskPreset) => void;
  onUpdateProject: (projectId: string | null) => void;
  onUpdateTargetLanguage: (lang: string) => void;
  onUpdateReasoning: (effort: ReasoningEffort) => void;
  onSendMessage: (prompt: string, images: string[]) => void;
  onAbort: () => void;
  onRespondApproval: (requestId: string, approved: boolean) => void;
  onGoToModels: () => void;
  onGoToProjects: () => void;
}

export function ChatView({
  conversation,
  models,
  projects,
  runtime,
  loadingModelId,
  streaming,
  pendingApproval,
  chatError,
  onSelectModel,
  onUpdatePreset,
  onUpdateProject,
  onUpdateTargetLanguage,
  onUpdateReasoning,
  onSendMessage,
  onAbort,
  onRespondApproval,
  onGoToModels,
  onGoToProjects,
}: ChatViewProps) {
  const [input, setInput] = useState("");
  const [images, setImages] = useState<string[]>([]);
  const [imageError, setImageError] = useState<string | null>(null);
  const imageInputRef = useRef<HTMLInputElement | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [expandedThinking, setExpandedThinking] = useState<Record<string, boolean>>({});
  const [expandedTools, setExpandedTools] = useState<Record<string, boolean>>({});
  const bottomRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const installedModels = models.filter(
    (m) => m.installed && m.capability === "chat"
  );
  const isReady = Boolean(runtime?.running && runtime.activeModelId);
  const canLoadModel = Boolean(runtime?.installed) && installedModels.length > 0;
  const loadingModel = models.find((m) => m.id === loadingModelId);
  const preset: TaskPreset = conversation?.preset ?? "chat";
  const targetLang = conversation?.targetLanguage ?? "English";
  const supportsImages = isReady && Boolean(runtime?.supportsImages);
  const alwaysReasons = models.some(
    (m) => m.id === runtime?.activeModelId && m.alwaysReasons
  );
  const savedEffort: ReasoningEffort = conversation?.reasoningEffort ?? "none";
  const reasoningEffort = alwaysReasons && savedEffort === "none" ? "low" : savedEffort;
  const activeProject =
    projects.find((p) => p.id === conversation?.projectId) ?? null;

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [
    conversation?.messages.length,
    streaming?.content,
    streaming?.reasoning,
    streaming?.toolCalls.length,
    pendingApproval?.requestId,
  ]);

  const canSend =
    isReady && Boolean(input.trim() || (supportsImages && images.length > 0));

  const handleAddImages = async (files: File[]) => {
    setImageError(null);
    try {
      const added = await Promise.all(files.slice(0, MAX_IMAGES).map(toImageDataUrl));
      setImages((prev) => [...prev, ...added].slice(0, MAX_IMAGES));
    } catch (err) {
      setImageError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSubmit = () => {
    const trimmed = input.trim();
    if (!canSend || streaming) return;
    setInput("");
    setImages([]);
    setImageError(null);
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
    }
    onSendMessage(trimmed, supportsImages ? images : []);
  };

  const handleCopy = (id: string, text: string) => {
    void navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1500);
  };

  const placeholder =
    preset === "translate"
      ? `Paste text to translate into ${targetLang}…`
      : preset === "qa"
        ? "Ask a question…"
        : preset === "code"
          ? activeProject
            ? `Ask Maguna to inspect or edit ${activeProject.name}…`
            : "Select a project above to grant folder access…"
          : "Message Maguna…";

  const renderToolCalls = (toolCalls: ToolCallRecord[]) => {
    if (!toolCalls || toolCalls.length === 0) return null;
    return (
      <div className="space-y-1.5">
        {toolCalls.map((tc) => {
          const open = Boolean(expandedTools[tc.id]);
          const statusDot =
            tc.status === "running"
              ? "bg-amber-400 animate-pulse"
              : tc.status === "done"
                ? "bg-emerald-500"
                : tc.status === "rejected"
                  ? "bg-neutral-400"
                  : "bg-red-500";
          return (
            <div
              key={tc.id}
              className="rounded-lg border border-neutral-200 bg-neutral-50/80 text-xs dark:border-neutral-800 dark:bg-neutral-900/60"
            >
              <button
                onClick={() =>
                  setExpandedTools((prev) => ({ ...prev, [tc.id]: !prev[tc.id] }))
                }
                className="flex w-full items-center justify-between gap-2 px-3 py-1.5 text-left"
              >
                <div className="flex min-w-0 items-center gap-2">
                  {open ? (
                    <ChevronDown className="h-3.5 w-3.5 shrink-0 text-neutral-400" />
                  ) : (
                    <ChevronRight className="h-3.5 w-3.5 shrink-0 text-neutral-400" />
                  )}
                  <Wrench className="h-3 w-3 shrink-0 text-neutral-500" />
                  <span className="font-mono font-medium text-neutral-800 dark:text-neutral-200">
                    {tc.name}
                  </span>
                  <span className="truncate font-mono text-[11px] text-neutral-500">
                    {tc.arguments}
                  </span>
                </div>
                <span className="flex shrink-0 items-center gap-1.5 text-[11px] capitalize text-neutral-500">
                  <span className={`h-1.5 w-1.5 rounded-full ${statusDot}`} />
                  {tc.status}
                </span>
              </button>
              {open && (
                <div className="space-y-2 border-t border-neutral-200 px-3 py-2 font-mono text-[11px] dark:border-neutral-800">
                  <div>
                    <div className="mb-0.5 text-[10px] uppercase text-neutral-400">
                      Arguments
                    </div>
                    <pre className="overflow-x-auto rounded bg-neutral-100 p-2 text-neutral-700 dark:bg-neutral-950 dark:text-neutral-300">
                      {tc.arguments}
                    </pre>
                  </div>
                  {tc.output && (
                    <div>
                      <div className="mb-0.5 text-[10px] uppercase text-neutral-400">
                        Result
                      </div>
                      <pre className="max-h-48 overflow-auto rounded bg-neutral-100 p-2 whitespace-pre-wrap text-neutral-700 dark:bg-neutral-950 dark:text-neutral-300">
                        {tc.output}
                      </pre>
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
    );
  };

  return (
    <div className="flex h-full flex-1 flex-col bg-white dark:bg-neutral-950">
      {/* Top Workspace Bar */}
      <header className="flex flex-wrap items-center justify-between gap-2 border-b border-neutral-200 px-5 py-2.5 dark:border-neutral-800">
        {/* Model Switcher */}
        <div className="flex items-center gap-2">
          {installedModels.length > 0 ? (
            <div className="relative flex items-center gap-2">
              <select
                value={runtime?.activeModelId ?? ""}
                disabled={Boolean(loadingModelId) || Boolean(streaming)}
                onChange={(e) => {
                  if (e.target.value) onSelectModel(e.target.value);
                }}
                className="max-w-[230px] truncate rounded-md border border-neutral-200 bg-neutral-50 px-2.5 py-1.5 text-xs font-medium text-neutral-900 focus:border-neutral-400 focus:outline-none disabled:opacity-60 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-100"
              >
                {!runtime?.activeModelId && (
                  <option value="">Select a model to load…</option>
                )}
                {installedModels.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} ({m.quantization})
                  </option>
                ))}
              </select>
              {loadingModelId && (
                <span className="flex items-center gap-1.5 text-xs text-neutral-500">
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  Loading…
                </span>
              )}
            </div>
          ) : (
            <button
              onClick={onGoToModels}
              className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
            >
              <Download className="h-3.5 w-3.5" />
              Get a Model
            </button>
          )}
        </div>

        {/* Presets & Reasoning */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex rounded-lg border border-neutral-200 bg-neutral-50 p-0.5 dark:border-neutral-800 dark:bg-neutral-900">
            {(
              [
                { id: "chat", label: "Chat", icon: MessageSquare },
                { id: "translate", label: "Translate", icon: Languages },
                { id: "qa", label: "Q&A", icon: HelpCircle },
                { id: "code", label: "Code", icon: Code2 },
              ] as const
            ).map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                onClick={() => onUpdatePreset(id)}
                className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
                  preset === id
                    ? "bg-white text-neutral-950 shadow-xs dark:bg-neutral-800 dark:text-neutral-50"
                    : "text-neutral-500 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>

          {preset === "translate" && (
            <select
              value={targetLang}
              onChange={(e) => onUpdateTargetLanguage(e.target.value)}
              className="rounded-md border border-neutral-200 bg-white px-2 py-1 text-xs font-medium text-neutral-800 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
            >
              {LANGUAGES.map((l) => (
                <option key={l} value={l}>
                  → {l}
                </option>
              ))}
            </select>
          )}

          {preset === "code" && (
            <div className="flex items-center gap-1.5">
              {projects.length > 0 ? (
                <select
                  value={conversation?.projectId ?? ""}
                  onChange={(e) => onUpdateProject(e.target.value || null)}
                  className="max-w-[180px] truncate rounded-md border border-neutral-200 bg-white px-2 py-1 text-xs font-medium text-neutral-800 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
                >
                  <option value="">No project mounted</option>
                  {projects.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name} ({p.roots.length})
                    </option>
                  ))}
                </select>
              ) : (
                <button
                  onClick={onGoToProjects}
                  className="flex items-center gap-1 rounded-md border border-neutral-200 bg-white px-2 py-1 text-xs font-medium text-neutral-700 hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
                >
                  <FolderGit2 className="h-3 w-3" />
                  Add Project
                </button>
              )}
            </div>
          )}

          <div
            title="Reasoning effort (thinking mode)"
            className="flex items-center gap-1 rounded-md border border-neutral-200 bg-neutral-50 px-2 py-1 text-xs dark:border-neutral-800 dark:bg-neutral-900"
          >
            <Brain className="h-3 w-3 text-neutral-500" />
            <select
              value={reasoningEffort}
              onChange={(e) =>
                onUpdateReasoning(e.target.value as ReasoningEffort)
              }
              className="bg-transparent text-xs font-medium text-neutral-700 focus:outline-none dark:text-neutral-300"
            >
              {!alwaysReasons && <option value="none">Direct</option>}
              <option value="low">Think: Low</option>
              <option value="high">Think: High</option>
            </select>
          </div>
        </div>
      </header>

      {/* Messages Area */}
      <div className="flex-1 overflow-y-auto px-4 py-6">
        <div className="mx-auto max-w-3xl space-y-5">
          {!conversation ||
          (conversation.messages.length === 0 && !streaming) ? (
            <div className="flex flex-col items-center justify-center py-20 text-center">
              <MagunaLogo className="mb-4 h-12 w-12" />
              <h1 className="text-lg font-semibold tracking-tight text-neutral-900 dark:text-neutral-100">
                {isReady
                  ? preset === "translate"
                    ? `Translate to ${targetLang}`
                    : preset === "qa"
                      ? "Ask anything locally"
                      : preset === "code"
                        ? activeProject
                          ? `Coding in ${activeProject.name}`
                          : "Select a project for Code mode"
                        : "Ready on your device"
                  : loadingModel
                    ? `Loading ${loadingModel.name}`
                    : canLoadModel
                      ? "Choose a model to start"
                      : "Set up your local model"}
              </h1>
              <p className="mt-1.5 max-w-md text-xs leading-relaxed text-neutral-500">
                {isReady
                  ? preset === "code"
                    ? activeProject
                      ? `File tools are limited to ${activeProject.roots.length} folder${activeProject.roots.length === 1 ? "" : "s"}. Edits and commands always ask for your approval. Approved commands run with your user permissions and are not sandboxed.`
                      : "Create or select a project to give this session scoped access to specific local folders."
                    : "All prompts and responses stay strictly on this machine. Switch presets above for fast translations, direct chat, or deeper reasoning."
                  : loadingModel
                    ? "You can start as soon as the model is in memory."
                    : canLoadModel
                      ? "Your installed models are in the list at the top of this page."
                      : "Install the lightweight local engine and download an open-weight model matched to your GPU or Apple Silicon chip."}
              </p>

              {!isReady && !canLoadModel && !loadingModel && (
                <button
                  onClick={onGoToModels}
                  className="mt-5 flex items-center gap-2 rounded-lg bg-neutral-900 px-4 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                >
                  <Download className="h-3.5 w-3.5" />
                  Open Model Library
                </button>
              )}
            </div>
          ) : (
            <>
              {conversation.messages.map((msg) => {
                const isUser = msg.role === "user";
                const showThought = Boolean(expandedThinking[msg.id]);

                return (
                  <div
                    key={msg.id}
                    className={`flex ${isUser ? "justify-end" : "justify-start"}`}
                  >
                    <div
                      className={
                        isUser
                          ? "max-w-[82%] rounded-2xl rounded-br-sm bg-neutral-900 px-4 py-2.5 text-sm text-white dark:bg-neutral-100 dark:text-neutral-950"
                          : "w-full max-w-full space-y-2"
                      }
                    >
                      {!isUser && msg.reasoning && (
                        <div className="rounded-lg border border-neutral-200 bg-neutral-50/80 dark:border-neutral-800 dark:bg-neutral-900/60">
                          <button
                            onClick={() =>
                              setExpandedThinking((prev) => ({
                                ...prev,
                                [msg.id]: !prev[msg.id],
                              }))
                            }
                            className="flex w-full items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-neutral-500 hover:text-neutral-800 dark:hover:text-neutral-200"
                          >
                            {showThought ? (
                              <ChevronDown className="h-3.5 w-3.5" />
                            ) : (
                              <ChevronRight className="h-3.5 w-3.5" />
                            )}
                            <Brain className="h-3 w-3" />
                            Thought process
                          </button>
                          {showThought && (
                            <div className="border-t border-neutral-200 px-3 py-2 text-xs leading-relaxed whitespace-pre-wrap text-neutral-500 dark:border-neutral-800 dark:text-neutral-400">
                              {msg.reasoning}
                            </div>
                          )}
                        </div>
                      )}

                      {!isUser && renderToolCalls(msg.toolCalls)}

                      {isUser ? (
                        <div className="space-y-2 whitespace-pre-wrap leading-relaxed">
                          {msg.images && msg.images.length > 0 && (
                            <div className="flex flex-wrap gap-2">
                              {msg.images.map((src, i) => (
                                <img
                                  key={i}
                                  src={src}
                                  alt={`Attached image ${i + 1}`}
                                  className="max-h-48 rounded-lg"
                                />
                              ))}
                            </div>
                          )}
                          {msg.content && <div>{msg.content}</div>}
                        </div>
                      ) : (
                        <div className="maguna-prose text-neutral-900 dark:text-neutral-100">
                          <ReactMarkdown remarkPlugins={[remarkGfm]} components={MARKDOWN_COMPONENTS}>
                            {msg.content}
                          </ReactMarkdown>
                        </div>
                      )}

                      {!isUser && (
                        <div className="flex items-center gap-3 pt-0.5 text-[11px] text-neutral-400">
                          <button
                            onClick={() => handleCopy(msg.id, msg.content)}
                            className="flex items-center gap-1 transition hover:text-neutral-700 dark:hover:text-neutral-200"
                          >
                            {copiedId === msg.id ? (
                              <>
                                <Check className="h-3 w-3 text-emerald-500" />
                                Copied
                              </>
                            ) : (
                              <>
                                <Copy className="h-3 w-3" />
                                Copy
                              </>
                            )}
                          </button>
                          {msg.tokensPerSec && (
                            <span className="flex items-center gap-1">
                              <Zap className="h-3 w-3" />
                              {msg.tokensPerSec.toFixed(1)} tok/s
                            </span>
                          )}
                        </div>
                      )}
                    </div>
                  </div>
                );
              })}

              {/* Live streaming response */}
              {streaming && (
                <div className="space-y-2">
                  {streaming.reasoning && (
                    <div className="rounded-lg border border-neutral-200 bg-neutral-50/80 px-3 py-2 dark:border-neutral-800 dark:bg-neutral-900/60">
                      <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-neutral-500">
                        <Loader2 className="h-3 w-3 animate-spin" />
                        Thinking…
                      </div>
                      <div className="max-h-40 overflow-y-auto text-xs leading-relaxed whitespace-pre-wrap text-neutral-500 dark:text-neutral-400">
                        {streaming.reasoning}
                      </div>
                    </div>
                  )}
                  {renderToolCalls(streaming.toolCalls)}
                  <div className="maguna-prose text-neutral-900 dark:text-neutral-100">
                    {streaming.content ? (
                      <ReactMarkdown remarkPlugins={[remarkGfm]} components={MARKDOWN_COMPONENTS}>
                        {streaming.content}
                      </ReactMarkdown>
                    ) : !streaming.reasoning && streaming.toolCalls.length === 0 ? (
                      <span className="inline-flex items-center gap-1.5 text-xs text-neutral-400">
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        Generating…
                      </span>
                    ) : null}
                  </div>
                </div>
              )}

              {/* Pending Tool Approval Card */}
              {pendingApproval &&
                pendingApproval.conversationId === conversation?.id && (
                  <div className="rounded-xl border border-amber-300 bg-amber-50/80 p-4 shadow-xs dark:border-amber-800 dark:bg-amber-950/40">
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-2">
                        <ShieldAlert className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
                        <div>
                          <div className="text-xs font-semibold text-neutral-900 dark:text-neutral-100">
                            Approval required ·{" "}
                            <span className="font-mono">
                              {pendingApproval.toolName}
                            </span>
                          </div>
                          <div className="text-xs text-neutral-600 dark:text-neutral-300">
                            {pendingApproval.summary}
                          </div>
                        </div>
                      </div>
                      <div className="flex shrink-0 items-center gap-2">
                        <button
                          onClick={() =>
                            onRespondApproval(pendingApproval.requestId, false)
                          }
                          className="flex items-center gap-1 rounded-md border border-neutral-300 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
                        >
                          <X className="h-3.5 w-3.5" />
                          Reject
                        </button>
                        <button
                          onClick={() =>
                            onRespondApproval(pendingApproval.requestId, true)
                          }
                          className="flex items-center gap-1 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                        >
                          <Check className="h-3.5 w-3.5" />
                          Approve
                        </button>
                      </div>
                    </div>
                    {pendingApproval.detail && (
                      <pre className="mt-3 max-h-52 overflow-auto rounded-lg border border-amber-200/80 bg-white/90 p-2.5 font-mono text-[11px] whitespace-pre-wrap text-neutral-800 dark:border-amber-900/60 dark:bg-neutral-950 dark:text-neutral-200">
                        {pendingApproval.detail}
                      </pre>
                    )}
                  </div>
                )}
            </>
          )}

          {chatError && (
            <div className="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
              {chatError}
            </div>
          )}

          <div ref={bottomRef} />
        </div>
      </div>

      {/* Composer */}
      <div className="border-t border-neutral-200 px-4 py-3 dark:border-neutral-800">
        <div className="mx-auto max-w-3xl">
          {imageError && (
            <div className="mb-2 text-xs text-red-600 dark:text-red-400">{imageError}</div>
          )}
          {supportsImages && images.length > 0 && (
            <div className="mb-2 flex flex-wrap gap-2">
              {images.map((src, i) => (
                <div key={i} className="relative">
                  <img
                    src={src}
                    alt={`Image ${i + 1} to send`}
                    className="h-16 w-16 rounded-lg border border-neutral-200 object-cover dark:border-neutral-800"
                  />
                  <button
                    onClick={() => setImages((prev) => prev.filter((_, idx) => idx !== i))}
                    title="Remove image"
                    className="absolute -top-1.5 -right-1.5 rounded-full bg-neutral-900 p-0.5 text-white dark:bg-neutral-100 dark:text-neutral-950"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          )}
          <div className="flex items-end gap-2 rounded-xl border border-neutral-200 bg-neutral-50 p-2 focus-within:border-neutral-400 dark:border-neutral-800 dark:bg-neutral-900 dark:focus-within:border-neutral-600">
            {supportsImages && (
              <>
                <input
                  ref={imageInputRef}
                  type="file"
                  accept="image/*"
                  multiple
                  className="hidden"
                  onChange={(e) => {
                    const files = Array.from(e.target.files ?? []);
                    e.target.value = "";
                    if (files.length > 0) void handleAddImages(files);
                  }}
                />
                <button
                  onClick={() => imageInputRef.current?.click()}
                  disabled={images.length >= MAX_IMAGES}
                  title={`Attach images (up to ${MAX_IMAGES})`}
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-neutral-500 transition hover:bg-neutral-200/70 hover:text-neutral-900 disabled:opacity-35 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                >
                  <ImagePlus className="h-4 w-4" />
                </button>
              </>
            )}
            <textarea
              ref={textareaRef}
              rows={1}
              value={input}
              disabled={!isReady}
              onChange={(e) => {
                setInput(e.target.value);
                e.target.style.height = "auto";
                e.target.style.height = `${Math.min(e.target.scrollHeight, 180)}px`;
              }}
              onPaste={(e) => {
                const files = Array.from(e.clipboardData.files).filter((f) =>
                  f.type.startsWith("image/")
                );
                if (!supportsImages || files.length === 0) return;
                e.preventDefault();
                void handleAddImages(files);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  handleSubmit();
                }
              }}
              placeholder={
                isReady
                  ? placeholder
                  : "Load a local model first to start chatting…"
              }
              className="max-h-44 flex-1 resize-none bg-transparent px-2 py-1.5 text-sm text-neutral-900 placeholder:text-neutral-400 focus:outline-none disabled:cursor-not-allowed disabled:opacity-60 dark:text-neutral-100"
            />
            {streaming ? (
              <button
                onClick={onAbort}
                title="Stop generating"
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-red-600 text-white transition hover:bg-red-500"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
              </button>
            ) : (
              <button
                onClick={handleSubmit}
                disabled={!canSend}
                title="Send (Enter)"
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-neutral-900 text-white transition hover:bg-neutral-800 disabled:opacity-35 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                <ArrowUp className="h-4 w-4" />
              </button>
            )}
          </div>
          <div className="mt-1.5 flex items-center justify-between px-1 text-[11px] text-neutral-400">
            <span>Enter to send · Shift+Enter for new line</span>
            <span>Private · On-device inference</span>
          </div>
        </div>
      </div>
    </div>
  );
}

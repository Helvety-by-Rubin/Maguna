import {
  Boxes,
  Cpu,
  FolderGit2,
  Image as ImageIcon,
  MessageSquare,
  Plus,
  Search,
  Settings,
  Trash2,
  Volume2,
} from "lucide-react";
import { useState } from "react";
import type {
  ConversationSummary,
  ModelCatalogEntry,
  NavTab,
  RuntimeInfo,
} from "../types";
import { MagunaLogo } from "./MagunaLogo";
import { UpdateButton } from "./UpdateButton";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  conversations: ConversationSummary[];
  activeConversationId: string | null;
  onSelectConversation: (id: string) => void;
  onNewConversation: () => void;
  onDeleteConversation: (id: string) => void;
  runtime: RuntimeInfo | null;
  models: ModelCatalogEntry[];
  projectCount: number;
  onOpenSettings: () => void;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  conversations,
  activeConversationId,
  onSelectConversation,
  onNewConversation,
  onDeleteConversation,
  runtime,
  models,
  projectCount,
  onOpenSettings,
}: SidebarProps) {
  const [query, setQuery] = useState("");

  const filtered = query.trim()
    ? conversations.filter((c) =>
        c.title.toLowerCase().includes(query.trim().toLowerCase())
      )
    : conversations;

  const activeModel = models.find((m) => m.id === runtime?.activeModelId);
  const installedCount = models.filter((m) => m.installed).length;

  return (
    <aside className="flex h-full w-64 shrink-0 flex-col border-r border-neutral-200 bg-neutral-50/80 dark:border-neutral-800 dark:bg-neutral-950">
      {/* Header */}
      <div className="flex items-center justify-between px-4 pt-4 pb-3">
        <div className="flex items-center gap-2.5">
          <MagunaLogo className="h-7 w-7 shrink-0" />
          <div>
            <div className="text-sm font-semibold tracking-tight text-neutral-900 dark:text-neutral-100">
              Maguna
            </div>
            <div className="text-[11px] text-neutral-500">100% local</div>
          </div>
        </div>
        <button
          onClick={onNewConversation}
          title="New conversation"
          className="flex h-7 w-7 items-center justify-center rounded-md border border-neutral-200 bg-white text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          <Plus className="h-4 w-4" />
        </button>
      </div>

      {/* Primary Nav */}
      <div className="space-y-1 px-3 pb-3">
        <div className="grid grid-cols-2 gap-1">
          <button
            onClick={() => onSelectTab("chat")}
            className={`flex items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-medium transition ${
              activeTab === "chat"
                ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                : "text-neutral-600 hover:bg-neutral-200/70 dark:text-neutral-400 dark:hover:bg-neutral-800/70"
            }`}
          >
            <MessageSquare className="h-3.5 w-3.5" />
            Chat
          </button>
          <button
            onClick={() => onSelectTab("projects")}
            className={`flex items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-medium transition ${
              activeTab === "projects"
                ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                : "text-neutral-600 hover:bg-neutral-200/70 dark:text-neutral-400 dark:hover:bg-neutral-800/70"
            }`}
          >
            <FolderGit2 className="h-3.5 w-3.5" />
            Code
            {projectCount > 0 && (
              <span
                className={`rounded-full px-1 text-[10px] ${
                  activeTab === "projects"
                    ? "bg-white/20 text-white dark:bg-neutral-900/20 dark:text-neutral-900"
                    : "bg-neutral-200 text-neutral-600 dark:bg-neutral-800 dark:text-neutral-400"
                }`}
              >
                {projectCount}
              </span>
            )}
          </button>
          <button
            onClick={() => onSelectTab("image")}
            className={`flex items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-medium transition ${
              activeTab === "image"
                ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                : "text-neutral-600 hover:bg-neutral-200/70 dark:text-neutral-400 dark:hover:bg-neutral-800/70"
            }`}
          >
            <ImageIcon className="h-3.5 w-3.5" />
            Image
          </button>
          <button
            onClick={() => onSelectTab("speech")}
            className={`flex items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-medium transition ${
              activeTab === "speech"
                ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
                : "text-neutral-600 hover:bg-neutral-200/70 dark:text-neutral-400 dark:hover:bg-neutral-800/70"
            }`}
          >
            <Volume2 className="h-3.5 w-3.5" />
            Speech
          </button>
        </div>

        <button
          onClick={() => onSelectTab("models")}
          className={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-xs font-medium transition ${
            activeTab === "models"
              ? "bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950"
              : "text-neutral-600 hover:bg-neutral-200/70 dark:text-neutral-400 dark:hover:bg-neutral-800/70"
          }`}
        >
          <span className="flex items-center gap-1.5">
            <Boxes className="h-3.5 w-3.5" />
            Models
          </span>
          <span
            className={`rounded-full px-1.5 text-[10px] ${
              activeTab === "models"
                ? "bg-white/20 text-white dark:bg-neutral-900/20 dark:text-neutral-900"
                : "bg-neutral-200 text-neutral-600 dark:bg-neutral-800 dark:text-neutral-400"
            }`}
          >
            {installedCount}
          </span>
        </button>
      </div>

      {/* Search */}
      <div className="px-3 pb-2">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-neutral-400" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search chats…"
            className="w-full rounded-md border border-neutral-200 bg-white py-1.5 pr-2.5 pl-8 text-xs text-neutral-800 placeholder:text-neutral-400 focus:border-neutral-400 focus:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:focus:border-neutral-600"
          />
        </div>
      </div>

      {/* Conversation List */}
      <div className="flex-1 overflow-y-auto px-2 py-1">
        {filtered.length === 0 ? (
          <div className="px-3 py-6 text-center text-xs text-neutral-400">
            {conversations.length === 0 ? "No conversations yet" : "No matches"}
          </div>
        ) : (
          <div className="space-y-0.5">
            {filtered.map((conv) => {
              const isSelected =
                activeTab === "chat" && conv.id === activeConversationId;
              return (
                <div
                  key={conv.id}
                  onClick={() => {
                    onSelectTab("chat");
                    onSelectConversation(conv.id);
                  }}
                  className={`group flex cursor-pointer items-center justify-between gap-2 rounded-md px-2.5 py-2 text-xs transition ${
                    isSelected
                      ? "bg-neutral-200/80 font-medium text-neutral-950 dark:bg-neutral-800 dark:text-neutral-50"
                      : "text-neutral-600 hover:bg-neutral-200/40 dark:text-neutral-400 dark:hover:bg-neutral-900"
                  }`}
                >
                  <div className="min-w-0 flex-1 truncate">{conv.title}</div>
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDeleteConversation(conv.id);
                    }}
                    title="Delete conversation"
                    className="shrink-0 rounded p-0.5 text-neutral-400 opacity-0 transition hover:bg-neutral-300/60 hover:text-red-600 group-hover:opacity-100 dark:hover:bg-neutral-700 dark:hover:text-red-400"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <UpdateButton />

      {/* Footer Status & Settings */}
      <div className="border-t border-neutral-200 p-3 dark:border-neutral-800">
        <div className="flex items-center justify-between gap-2">
          <button
            onClick={() => onSelectTab("models")}
            className="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left transition hover:bg-neutral-200/60 dark:hover:bg-neutral-800/70"
          >
            <span
              className={`h-2 w-2 shrink-0 rounded-full ${
                runtime?.running
                  ? "bg-emerald-500"
                  : runtime?.installed
                    ? "bg-amber-400"
                    : "bg-neutral-300 dark:bg-neutral-700"
              }`}
            />
            <div className="min-w-0 flex-1">
              <div className="truncate text-xs font-medium text-neutral-800 dark:text-neutral-200">
                {activeModel
                  ? activeModel.name
                  : runtime?.installed
                    ? "No model loaded"
                    : "Engine not installed"}
              </div>
              <div className="flex items-center gap-1 text-[10px] text-neutral-500">
                <Cpu className="h-2.5 w-2.5" />
                {runtime?.backend
                  ? runtime.backend.toUpperCase()
                  : "Setup needed"}
              </div>
            </div>
          </button>
          <button
            onClick={onOpenSettings}
            title="Settings"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-neutral-500 transition hover:bg-neutral-200/70 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>
      </div>
    </aside>
  );
}

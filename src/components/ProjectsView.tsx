import { open } from "@tauri-apps/plugin-dialog";
import {
  Code2,
  FolderGit2,
  FolderOpen,
  FolderPlus,
  Plus,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { useState } from "react";
import type { Project } from "../types";

interface ProjectsViewProps {
  projects: Project[];
  onCreateProject: (name: string, roots: string[]) => Promise<void>;
  onUpdateProject: (id: string, name: string, roots: string[]) => Promise<void>;
  onDeleteProject: (id: string) => Promise<void>;
  onOpenFolder: (path: string) => void;
  onStartCodeChat: (projectId: string) => void;
}

export function ProjectsView({
  projects,
  onCreateProject,
  onUpdateProject,
  onDeleteProject,
  onOpenFolder,
  onStartCodeChat,
}: ProjectsViewProps) {
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [newRoots, setNewRoots] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);

  const pickFolders = async (): Promise<string[]> => {
    const selected = await open({
      directory: true,
      multiple: true,
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  };

  const handleAddDraftFolder = async () => {
    const picked = await pickFolders();
    if (picked.length === 0) return;
    setNewRoots((prev) => {
      const merged = [...prev];
      for (const p of picked) {
        if (!merged.includes(p)) merged.push(p);
      }
      return merged;
    });
    if (!newName.trim() && picked[0]) {
      const parts = picked[0].split(/[/\\]/).filter(Boolean);
      const last = parts[parts.length - 1];
      if (last) setNewName(last);
    }
  };

  const handleCreate = async () => {
    setError(null);
    try {
      await onCreateProject(newName, newRoots);
      setNewName("");
      setNewRoots([]);
      setCreating(false);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleAddFolderToProject = async (project: Project) => {
    setError(null);
    const picked = await pickFolders();
    if (picked.length === 0) return;
    const merged = [...project.roots];
    for (const p of picked) {
      if (!merged.includes(p)) merged.push(p);
    }
    try {
      await onUpdateProject(project.id, project.name, merged);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRemoveFolderFromProject = async (
    project: Project,
    folder: string
  ) => {
    setError(null);
    const next = project.roots.filter((r) => r !== folder);
    if (next.length === 0) {
      setError("A project must keep at least one folder (or delete the project).");
      return;
    }
    try {
      await onUpdateProject(project.id, project.name, next);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="flex h-full flex-1 flex-col overflow-y-auto bg-white dark:bg-neutral-950">
      <div className="mx-auto w-full max-w-4xl space-y-6 px-6 py-6">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-lg font-semibold tracking-tight text-neutral-900 dark:text-neutral-100">
              Projects
            </h1>
            <p className="text-xs text-neutral-500">
              Define workspace folder scopes for local coding sessions. One repository or multiple folders.
            </p>
          </div>
          <button
            onClick={() => {
              setError(null);
              setCreating(true);
            }}
            className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
          >
            <Plus className="h-3.5 w-3.5" />
            New Project
          </button>
        </div>

        {/* Project access note */}
        <div className="flex items-start gap-2.5 rounded-xl border border-neutral-200 bg-neutral-50/80 p-3.5 text-xs text-neutral-600 dark:border-neutral-800 dark:bg-neutral-900/60 dark:text-neutral-400">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
          <div>
            <span className="font-medium text-neutral-900 dark:text-neutral-100">
              Folder access:
            </span>{" "}
            Coding sessions can only read, search, and edit files inside the folders attached to the selected project. Every file write, edit, and terminal command requires your explicit approval. Approved commands start in a project folder but are not sandboxed: they run with your user permissions and can reach anything you can.
          </div>
        </div>

        {error && (
          <div className="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300">
            {error}
          </div>
        )}

        {/* New Project Composer */}
        {creating && (
          <div className="rounded-xl border border-neutral-300 bg-neutral-50/60 p-4 space-y-3 dark:border-neutral-700 dark:bg-neutral-900/70">
            <div className="flex items-center justify-between">
              <h2 className="text-xs font-semibold text-neutral-900 dark:text-neutral-100">
                Create Project
              </h2>
              <button
                onClick={() => setCreating(false)}
                className="rounded p-1 text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-neutral-700 dark:text-neutral-300">
                Project Name
              </label>
              <input
                type="text"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="e.g. Maguna App"
                className="w-full rounded-md border border-neutral-200 bg-white px-3 py-1.5 text-xs text-neutral-900 focus:border-neutral-400 focus:outline-none dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-100"
              />
            </div>

            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <label className="text-xs font-medium text-neutral-700 dark:text-neutral-300">
                  Allowed Folders ({newRoots.length})
                </label>
                <button
                  onClick={() => void handleAddDraftFolder()}
                  className="flex items-center gap-1 rounded-md border border-neutral-200 bg-white px-2.5 py-1 text-xs font-medium text-neutral-700 transition hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-950 dark:text-neutral-200 dark:hover:bg-neutral-800"
                >
                  <FolderPlus className="h-3.5 w-3.5" />
                  Add Folder
                </button>
              </div>
              {newRoots.length === 0 ? (
                <div className="rounded-md border border-dashed border-neutral-300 px-3 py-3 text-center text-xs text-neutral-400 dark:border-neutral-700">
                  No folders selected yet. Click “Add Folder” to mount one or more repositories.
                </div>
              ) : (
                <div className="space-y-1">
                  {newRoots.map((root) => (
                    <div
                      key={root}
                      className="flex items-center justify-between gap-2 rounded-md border border-neutral-200 bg-white px-2.5 py-1.5 text-xs font-mono text-neutral-700 dark:border-neutral-800 dark:bg-neutral-950 dark:text-neutral-300"
                    >
                      <span className="truncate">{root}</span>
                      <button
                        onClick={() =>
                          setNewRoots((prev) => prev.filter((r) => r !== root))
                        }
                        className="shrink-0 text-neutral-400 hover:text-red-500"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="flex justify-end gap-2 pt-1">
              <button
                onClick={() => setCreating(false)}
                className="rounded-md border border-neutral-200 px-3 py-1.5 text-xs font-medium text-neutral-700 dark:border-neutral-700 dark:text-neutral-300"
              >
                Cancel
              </button>
              <button
                onClick={() => void handleCreate()}
                disabled={!newName.trim() || newRoots.length === 0}
                className="rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white disabled:opacity-40 dark:bg-neutral-100 dark:text-neutral-950"
              >
                Create Project
              </button>
            </div>
          </div>
        )}

        {/* Project List */}
        {projects.length === 0 && !creating ? (
          <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-neutral-200 py-16 text-center dark:border-neutral-800">
            <FolderGit2 className="mb-3 h-9 w-9 text-neutral-300 dark:text-neutral-700" />
            <div className="text-sm font-semibold text-neutral-800 dark:text-neutral-200">
              No projects yet
            </div>
            <p className="mt-1 max-w-sm text-xs text-neutral-500">
              Create a project and select one or more local folders to give Maguna’s coding mode access.
            </p>
            <button
              onClick={() => setCreating(true)}
              className="mt-4 flex items-center gap-1.5 rounded-md bg-neutral-900 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950"
            >
              <Plus className="h-3.5 w-3.5" />
              Create First Project
            </button>
          </div>
        ) : (
          <div className="space-y-3 pb-6">
            {projects.map((project) => (
              <div
                key={project.id}
                className="rounded-xl border border-neutral-200 bg-white p-4 dark:border-neutral-800 dark:bg-neutral-950"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5">
                    <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-neutral-100 text-neutral-700 dark:bg-neutral-900 dark:text-neutral-300">
                      <FolderGit2 className="h-4 w-4" />
                    </div>
                    <div>
                      <h3 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                        {project.name}
                      </h3>
                      <div className="text-[11px] text-neutral-500">
                        {project.roots.length}{" "}
                        {project.roots.length === 1 ? "folder" : "folders"} mounted
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => void handleAddFolderToProject(project)}
                      className="flex items-center gap-1 rounded-md border border-neutral-200 px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50 dark:border-neutral-800 dark:text-neutral-200 dark:hover:bg-neutral-900"
                    >
                      <FolderPlus className="h-3.5 w-3.5" />
                      Add Folder
                    </button>
                    <button
                      onClick={() => onStartCodeChat(project.id)}
                      className="flex items-center gap-1.5 rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
                    >
                      <Code2 className="h-3.5 w-3.5" />
                      Code in Project
                    </button>
                    <button
                      onClick={() => void onDeleteProject(project.id)}
                      title="Delete project"
                      className="rounded-md border border-neutral-200 p-1.5 text-neutral-400 transition hover:border-red-300 hover:bg-red-50 hover:text-red-600 dark:border-neutral-800 dark:hover:border-red-900 dark:hover:bg-red-950/50 dark:hover:text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {/* Mounted folders */}
                <div className="mt-3 space-y-1.5 border-t border-neutral-100 pt-3 dark:border-neutral-800/80">
                  {project.roots.map((root) => (
                    <div
                      key={root}
                      className="flex items-center justify-between gap-2 rounded-md bg-neutral-50 px-2.5 py-1.5 text-xs dark:bg-neutral-900/70"
                    >
                      <span className="truncate font-mono text-neutral-700 dark:text-neutral-300">
                        {root}
                      </span>
                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          onClick={() => onOpenFolder(root)}
                          title="Open in Explorer / Finder"
                          className="rounded p-1 text-neutral-400 transition hover:bg-neutral-200/70 hover:text-neutral-700 dark:hover:bg-neutral-800 dark:hover:text-neutral-200"
                        >
                          <FolderOpen className="h-3.5 w-3.5" />
                        </button>
                        {project.roots.length > 1 && (
                          <button
                            onClick={() =>
                              void handleRemoveFolderFromProject(project, root)
                            }
                            title="Remove folder from project"
                            className="rounded p-1 text-neutral-400 transition hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/50 dark:hover:text-red-400"
                          >
                            <X className="h-3.5 w-3.5" />
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

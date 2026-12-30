import React, { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  ChevronDown,
  ChevronRight,
  Copy,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderPlus,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import { methodColor, shortMethodLabel, type CollectionTreeNode, type LoadedCollection } from "@/types/solaris";

export const CollectionSidebar: React.FC = () => {
  const {
    collections,
    activeCollectionRoot,
    setActiveCollectionRoot,
    openRequestFromCollection,
    openCollectionByPath,
    createCollection,
    refreshCollection,
    removeCollectionFromView,
    appPaths,
    toast,
  } = useAppStore();

  const [filter, setFilter] = useState("");
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [newColOpen, setNewColOpen] = useState(false);
  const [colName, setColName] = useState("");
  const [colDesc, setColDesc] = useState("");
  const [dragInfo, setDragInfo] = useState<{ root: string; path: string } | null>(null);

  const toggleExpand = (key: string) =>
    setExpanded((e) => ({ ...e, [key]: !(e[key] ?? true) }));

  const handleOpenFolder = async () => {
    if (!isTauri()) {
      toast("Native folder dialog requires the desktop app", "warning");
      return;
    }
    const selected = await openDialog({ directory: true, multiple: false, title: "Open SOLARIS Collection Folder" });
    if (typeof selected === "string") {
      await openCollectionByPath(selected);
    }
  };

  const handleCreateCollection = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!colName.trim()) return;
    const parentDir = appPaths?.collectionsDir ?? "";
    if (!parentDir) {
      toast("Desktop runtime required to create collections on disk", "warning");
      return;
    }
    await createCollection(parentDir, colName.trim(), colDesc.trim(), true);
    setColName("");
    setColDesc("");
    setNewColOpen(false);
  };

  const handleNewRequest = async (col: LoadedCollection, folderRel: string | null) => {
    try {
      const created = await ipc.createRequest(
        col.rootPath,
        folderRel,
        "New Request",
        "GET",
        "{{base_url}}/",
      );
      await refreshCollection(col.rootPath);
      await openRequestFromCollection(col.rootPath, created.relativePath);
    } catch (err) {
      toast("Failed to create request", "error", String(err));
    }
  };

  const handleNewFolder = async (col: LoadedCollection, parentRel: string | null) => {
    const name = window.prompt("New folder name:");
    if (!name?.trim()) return;
    try {
      await ipc.createFolder(col.rootPath, parentRel, name.trim());
      await refreshCollection(col.rootPath);
    } catch (err) {
      toast("Failed to create folder", "error", String(err));
    }
  };

  const handleDuplicate = async (col: LoadedCollection, rel: string) => {
    try {
      const dup = await ipc.duplicateRequest(col.rootPath, rel);
      await refreshCollection(col.rootPath);
      await openRequestFromCollection(col.rootPath, dup.relativePath);
    } catch (err) {
      toast("Failed to duplicate request", "error", String(err));
    }
  };

  const handleDelete = async (col: LoadedCollection, rel: string, label: string) => {
    if (!window.confirm(`Delete "${label}" from disk?`)) return;
    try {
      await ipc.deleteEntry(col.rootPath, rel);
      await refreshCollection(col.rootPath);
      toast(`Deleted ${label}`, "info");
    } catch (err) {
      toast("Failed to delete item", "error", String(err));
    }
  };

  const handleDropIntoFolder = async (col: LoadedCollection, targetFolderRel: string) => {
    if (!dragInfo || dragInfo.root !== col.rootPath) return;
    const fileName = dragInfo.path.split("/").pop();
    if (!fileName) return;
    const toRel = `${targetFolderRel}/${fileName}`;
    if (toRel === dragInfo.path) return;
    try {
      await ipc.moveEntry(col.rootPath, dragInfo.path, toRel);
      await refreshCollection(col.rootPath);
      toast(`Moved to ${targetFolderRel}`, "success");
    } catch (err) {
      toast("Move failed", "error", String(err));
    } finally {
      setDragInfo(null);
    }
  };

  const renderNode = (col: LoadedCollection, node: CollectionTreeNode, depth: number) => {
    const q = filter.trim().toLowerCase();
    if (node.nodeType === "request") {
      if (
        q &&
        !node.name.toLowerCase().includes(q) &&
        !(node.url ?? "").toLowerCase().includes(q) &&
        !(node.method ?? "").toLowerCase().includes(q)
      ) {
        return null;
      }
      return (
        <div
          key={node.id}
          draggable
          onDragStart={() => setDragInfo({ root: col.rootPath, path: node.path })}
          onClick={() => void openRequestFromCollection(col.rootPath, node.path)}
          style={{ paddingLeft: `${12 + depth * 14}px` }}
          className="group flex items-center gap-2 pr-2 py-1.5 cursor-pointer text-[12px] text-[var(--text-secondary)] hover:bg-[var(--bg-2)] hover:text-[var(--text-primary)] rounded-sm transition-colors"
        >
          <span
            className="font-mono-code text-[9.5px] font-bold w-9 shrink-0 tracking-tight"
            style={{ color: methodColor(node.method ?? "GET") }}
          >
            {shortMethodLabel(node.method ?? "GET")}
          </span>
          <span className="truncate flex-1">{node.name}</span>
          <div className="hidden group-hover:flex items-center gap-0.5">
            <button
              title="Duplicate"
              onClick={(e) => {
                e.stopPropagation();
                void handleDuplicate(col, node.path);
              }}
              className="p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            >
              <Copy className="w-3 h-3" />
            </button>
            <button
              title="Delete"
              onClick={(e) => {
                e.stopPropagation();
                void handleDelete(col, node.path, node.name);
              }}
              className="p-0.5 text-[var(--text-muted)] hover:text-[var(--danger)]"
            >
              <Trash2 className="w-3 h-3" />
            </button>
          </div>
        </div>
      );
    }

    const key = `${col.id}:${node.path}`;
    const isOpen = expanded[key] ?? true;
    const children = node.children
      .map((c) => renderNode(col, c, depth + 1))
      .filter(Boolean);
    if (q && children.length === 0) return null;

    return (
      <div
        key={node.id}
        onDragOver={(e) => e.preventDefault()}
        onDrop={(e) => {
          e.preventDefault();
          void handleDropIntoFolder(col, node.path);
        }}
      >
        <div
          onClick={() => toggleExpand(key)}
          style={{ paddingLeft: `${8 + depth * 14}px` }}
          className="group flex items-center gap-1.5 pr-2 py-1.5 cursor-pointer text-[12px] text-[var(--text-secondary)] hover:bg-[var(--bg-2)] hover:text-[var(--text-primary)] rounded-sm"
        >
          {isOpen ? (
            <ChevronDown className="w-3 h-3 text-[var(--text-muted)] shrink-0" />
          ) : (
            <ChevronRight className="w-3 h-3 text-[var(--text-muted)] shrink-0" />
          )}
          {isOpen ? (
            <FolderOpen className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
          ) : (
            <Folder className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
          )}
          <span className="truncate flex-1 font-medium">{node.name}</span>
          <div className="hidden group-hover:flex items-center gap-0.5">
            <button
              title="New Request in Folder"
              onClick={(e) => {
                e.stopPropagation();
                void handleNewRequest(col, node.path);
              }}
              className="p-0.5 text-[var(--text-muted)] hover:text-[var(--accent)]"
            >
              <FilePlus2 className="w-3 h-3" />
            </button>
            <button
              title="New Subfolder"
              onClick={(e) => {
                e.stopPropagation();
                void handleNewFolder(col, node.path);
              }}
              className="p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            >
              <FolderPlus className="w-3 h-3" />
            </button>
          </div>
        </div>
        {isOpen && <div>{children}</div>}
      </div>
    );
  };

  return (
    <div className="h-full flex flex-col bg-[var(--bg-1)]">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-[var(--border)]">
        <span className="text-[11px] font-semibold tracking-wider uppercase text-[var(--text-muted)]">
          Collections
        </span>
        <div className="flex items-center gap-1">
          <button
            onClick={() => setNewColOpen((v) => !v)}
            title="New YAML Collection"
            className="p-1 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            <Plus className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => void handleOpenFolder()}
            title="Open Existing Collection Folder"
            className="p-1 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            <FolderOpen className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Inline New Collection Form */}
      {newColOpen && (
        <form
          onSubmit={(e) => void handleCreateCollection(e)}
          className="p-2.5 border-b border-[var(--border)] bg-[var(--bg-2)] flex flex-col gap-2"
        >
          <input
            autoFocus
            value={colName}
            onChange={(e) => setColName(e.target.value)}
            placeholder="Collection name (e.g. Orders API)"
            className="px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)] text-[var(--text-primary)]"
          />
          <input
            value={colDesc}
            onChange={(e) => setColDesc(e.target.value)}
            placeholder="Description (optional)"
            className="px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)] text-[var(--text-primary)]"
          />
          <div className="flex items-center justify-end gap-1.5">
            <button
              type="button"
              onClick={() => setNewColOpen(false)}
              className="px-2 py-1 text-[11px] rounded text-[var(--text-secondary)] hover:bg-[var(--bg-3)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="px-2.5 py-1 text-[11px] font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] hover:bg-[var(--accent-hover)]"
            >
              Create
            </button>
          </div>
        </form>
      )}

      {/* Search filter */}
      <div className="px-2.5 py-2 border-b border-[var(--border)]">
        <div className="flex items-center gap-1.5 px-2 py-1 rounded bg-[var(--bg-0)] border border-[var(--border)]">
          <Search className="w-3 h-3 text-[var(--text-muted)]" />
          <input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter requests..."
            className="flex-1 bg-transparent text-[11.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          {filter && (
            <button onClick={() => setFilter("")} className="text-[var(--text-muted)] hover:text-[var(--text-primary)]">
              <X className="w-3 h-3" />
            </button>
          )}
        </div>
      </div>

      {/* Tree */}
      <div className="flex-1 overflow-y-auto px-1.5 py-1.5">
        {collections.length === 0 ? (
          <div className="px-3 py-8 text-center">
            <p className="text-xs text-[var(--text-secondary)] mb-1">No local collections open</p>
            <p className="text-[11px] text-[var(--text-muted)] mb-3">
              Create a Git-friendly YAML collection or open an existing folder.
            </p>
            <button
              onClick={() => setNewColOpen(true)}
              className="px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] hover:bg-[var(--accent-hover)]"
            >
              New Collection
            </button>
          </div>
        ) : (
          collections.map((col) => {
            const isActive = col.rootPath === activeCollectionRoot;
            const isOpen = expanded[`col:${col.id}`] ?? true;
            return (
              <div key={col.id} className="mb-2">
                <div
                  onClick={() => {
                    setActiveCollectionRoot(col.rootPath);
                    toggleExpand(`col:${col.id}`);
                  }}
                  className={`group flex items-center gap-1.5 px-1.5 py-1.5 rounded-sm cursor-pointer text-[12px] ${
                    isActive
                      ? "bg-[var(--bg-2)] text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-2)]"
                  }`}
                >
                  {isOpen ? (
                    <ChevronDown className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
                  )}
                  <span className="font-semibold truncate flex-1">{col.config.info.name}</span>
                  <div className="hidden group-hover:flex items-center gap-0.5">
                    <button
                      title="New Request"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleNewRequest(col, "folders");
                      }}
                      className="p-0.5 text-[var(--text-muted)] hover:text-[var(--accent)]"
                    >
                      <FilePlus2 className="w-3 h-3" />
                    </button>
                    <button
                      title="New Folder"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleNewFolder(col, "folders");
                      }}
                      className="p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                    >
                      <FolderPlus className="w-3 h-3" />
                    </button>
                    <button
                      title="Reload from Disk"
                      onClick={(e) => {
                        e.stopPropagation();
                        void refreshCollection(col.rootPath);
                      }}
                      className="p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                    >
                      <RefreshCw className="w-3 h-3" />
                    </button>
                    <button
                      title="Close Collection"
                      onClick={(e) => {
                        e.stopPropagation();
                        removeCollectionFromView(col.rootPath);
                      }}
                      className="p-0.5 text-[var(--text-muted)] hover:text-[var(--danger)]"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </div>
                </div>
                {isOpen && (
                  <div className="mt-0.5">
                    {col.tree.map((node) => renderNode(col, node, 0))}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};

import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowRight,
  Clock,
  Cookie,
  FileCode2,
  FolderPlus,
  Globe,
  Import,
  KeyRound,
  Moon,
  Play,
  Plus,
  Radio,
  Search,
  Settings,
  Sun,
  Wrench,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { methodColor } from "@/types/solaris";

interface CommandItem {
  id: string;
  group: string;
  label: string;
  shortcut?: string;
  method?: string;
  icon: React.ReactNode;
  run: () => void;
}

export const CommandPalette: React.FC = () => {
  const {
    commandPaletteOpen,
    setCommandPaletteOpen,
    collections,
    openRequestFromCollection,
    openNewTab,
    saveActiveTab,
    sendActiveTab,
    toggleSidebar,
    toggleContextPanel,
    toggleSplitLayout,
    setActiveView,
    settings,
    updateSettings,
    setActiveEnvironment,
    activeCollectionRoot,
  } = useAppStore();

  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (commandPaletteOpen) {
      setQuery("");
      setSelected(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [commandPaletteOpen]);

  const items = useMemo<CommandItem[]>(() => {
    const base: CommandItem[] = [
      { id: "send", group: "Actions", label: "Send Active Request", shortcut: "Ctrl+Enter", icon: <Play className="w-3.5 h-3.5" />, run: () => void sendActiveTab() },
      { id: "new-req", group: "Actions", label: "New Request Tab", shortcut: "Ctrl+N", icon: <Plus className="w-3.5 h-3.5" />, run: () => openNewTab() },
      { id: "save", group: "Actions", label: "Save Active Request (YAML)", shortcut: "Ctrl+S", icon: <FileCode2 className="w-3.5 h-3.5" />, run: () => void saveActiveTab() },
      { id: "sidebar", group: "View", label: "Toggle Left Sidebar", shortcut: "Ctrl+B", icon: <ArrowRight className="w-3.5 h-3.5" />, run: toggleSidebar },
      { id: "ctx", group: "View", label: "Toggle Contextual Docs & Vars Panel", icon: <ArrowRight className="w-3.5 h-3.5" />, run: toggleContextPanel },
      { id: "split", group: "View", label: "Switch Vertical / Horizontal Split", icon: <ArrowRight className="w-3.5 h-3.5" />, run: toggleSplitLayout },
      {
        id: "theme",
        group: "View",
        label: settings.theme === "dark" ? "Switch to Light Theme" : "Switch to Dark Theme",
        icon: settings.theme === "dark" ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />,
        run: () => void updateSettings({ theme: settings.theme === "dark" ? "light" : "dark" }),
      },
      { id: "v-col", group: "Navigate", label: "Go to Collections", icon: <FolderPlus className="w-3.5 h-3.5" />, run: () => setActiveView("collections") },
      { id: "v-env", group: "Navigate", label: "Go to Environments & Variables", icon: <Globe className="w-3.5 h-3.5" />, run: () => setActiveView("environments") },
      { id: "v-auth", group: "Navigate", label: "Go to Authentication Profiles", icon: <KeyRound className="w-3.5 h-3.5" />, run: () => setActiveView("auth") },
      { id: "v-hist", group: "Navigate", label: "Go to Request History", icon: <Clock className="w-3.5 h-3.5" />, run: () => setActiveView("history") },
      { id: "v-cook", group: "Navigate", label: "Go to Cookie Manager", icon: <Cookie className="w-3.5 h-3.5" />, run: () => setActiveView("cookies") },
      { id: "v-ws", group: "Navigate", label: "Go to WebSocket Client", icon: <Radio className="w-3.5 h-3.5" />, run: () => setActiveView("websocket") },
      { id: "v-run", group: "Navigate", label: "Go to Collection Runner", icon: <Play className="w-3.5 h-3.5" />, run: () => setActiveView("runner") },
      { id: "v-tools", group: "Navigate", label: "Go to Developer Toolbox", icon: <Wrench className="w-3.5 h-3.5" />, run: () => setActiveView("toolbox") },
      { id: "v-imp", group: "Navigate", label: "Go to Import / Export", icon: <Import className="w-3.5 h-3.5" />, run: () => setActiveView("import-export") },
      { id: "v-set", group: "Navigate", label: "Go to Settings", icon: <Settings className="w-3.5 h-3.5" />, run: () => setActiveView("settings") },
    ];

    const activeCol = collections.find((c) => c.rootPath === activeCollectionRoot);
    if (activeCol) {
      for (const env of activeCol.environments) {
        base.push({
          id: `env-${env.id}`,
          group: "Environments",
          label: `Switch Environment: ${env.data.name}`,
          icon: <Globe className="w-3.5 h-3.5" />,
          run: () => setActiveEnvironment(env.id),
        });
      }
    }

    for (const col of collections) {
      for (const r of col.requests) {
        base.push({
          id: `req-${col.id}-${r.path}`,
          group: col.config.info.name,
          label: `${r.name}  —  ${r.url}`,
          method: r.method,
          icon: <FileCode2 className="w-3.5 h-3.5" />,
          run: () => void openRequestFromCollection(col.rootPath, r.path),
        });
      }
    }

    const q = query.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (i) =>
        i.label.toLowerCase().includes(q) ||
        i.group.toLowerCase().includes(q) ||
        (i.method && i.method.toLowerCase().includes(q)),
    );
  }, [collections, query, settings.theme, activeCollectionRoot]);

  if (!commandPaletteOpen) return null;

  const exec = (item: CommandItem) => {
    setCommandPaletteOpen(false);
    item.run();
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/55 flex items-start justify-center pt-[12vh]"
      onMouseDown={() => setCommandPaletteOpen(false)}
    >
      <div
        className="w-full max-w-xl bg-[var(--bg-1)] border border-[var(--border-strong)] rounded-md shadow-2xl overflow-hidden animate-fade-in"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2 px-3 py-2.5 border-b border-[var(--border)]">
          <Search className="w-4 h-4 text-[var(--text-muted)]" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelected(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") setCommandPaletteOpen(false);
              else if (e.key === "ArrowDown") {
                e.preventDefault();
                setSelected((s) => Math.min(items.length - 1, s + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSelected((s) => Math.max(0, s - 1));
              } else if (e.key === "Enter" && items[selected]) {
                e.preventDefault();
                exec(items[selected]);
              }
            }}
            placeholder="Type a command, request name, URL, or environment..."
            className="flex-1 bg-transparent text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <kbd className="text-[10px] font-mono-code px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--text-muted)]">
            ESC
          </kbd>
        </div>
        <div className="max-h-80 overflow-y-auto py-1">
          {items.length === 0 ? (
            <div className="px-4 py-8 text-center text-xs text-[var(--text-muted)]">
              No matching commands or requests.
            </div>
          ) : (
            items.map((item, idx) => (
              <button
                key={item.id}
                onMouseEnter={() => setSelected(idx)}
                onClick={() => exec(item)}
                className={`w-full flex items-center gap-2.5 px-3 py-2 text-left text-xs transition-colors ${
                  idx === selected
                    ? "bg-[var(--accent-soft)] text-[var(--text-primary)]"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-2)]"
                }`}
              >
                {item.method ? (
                  <span
                    className="font-mono-code text-[10px] font-semibold w-11 shrink-0"
                    style={{ color: methodColor(item.method) }}
                  >
                    {item.method.slice(0, 6)}
                  </span>
                ) : (
                  <span className="text-[var(--text-muted)] shrink-0">{item.icon}</span>
                )}
                <span className="flex-1 truncate">{item.label}</span>
                <span className="text-[10.5px] text-[var(--text-muted)] shrink-0">{item.group}</span>
                {item.shortcut && (
                  <kbd className="text-[10px] font-mono-code px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--text-muted)]">
                    {item.shortcut}
                  </kbd>
                )}
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
};

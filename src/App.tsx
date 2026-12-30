import React, { useEffect, useRef, useState } from "react";
import {
  Clock,
  Columns2,
  Command,
  Cookie,
  FolderKanban,
  Globe,
  Import,
  KeyRound,
  Moon,
  PanelRight,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Rows2,
  Settings,
  Sun,
  Wrench,
  X,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { SolarisLogo } from "@/components/SolarisLogo";
import { CommandPalette } from "@/components/CommandPalette";
import { ToastHost } from "@/components/ToastHost";
import { CollectionSidebar } from "@/features/collections/CollectionSidebar";
import { RequestPane } from "@/features/requests/RequestPane";
import { ResponsePane } from "@/features/responses/ResponsePane";
import { EnvironmentsView } from "@/features/environments/EnvironmentsView";
import { AuthProfilesView } from "@/features/auth/AuthProfilesView";
import { HistoryView } from "@/features/history/HistoryView";
import { CookiesView } from "@/features/cookies/CookiesView";
import { WebSocketView } from "@/features/websocket/WebSocketView";
import { RunnerView } from "@/features/runner/RunnerView";
import { ToolboxView } from "@/features/toolbox/ToolboxView";
import { ImportExportView } from "@/features/import-export/ImportExportView";
import { SettingsView } from "@/features/settings/SettingsView";
import { methodColor, shortMethodLabel, type ActiveView } from "@/types/solaris";

const NAV_ITEMS: { id: ActiveView; label: string; icon: React.ReactNode }[] = [
  { id: "collections", label: "Collections", icon: <FolderKanban className="w-[18px] h-[18px]" /> },
  { id: "environments", label: "Environments", icon: <Globe className="w-[18px] h-[18px]" /> },
  { id: "auth", label: "Auth Profiles", icon: <KeyRound className="w-[18px] h-[18px]" /> },
  { id: "history", label: "History", icon: <Clock className="w-[18px] h-[18px]" /> },
  { id: "cookies", label: "Cookies", icon: <Cookie className="w-[18px] h-[18px]" /> },
  { id: "websocket", label: "WebSockets", icon: <Radio className="w-[18px] h-[18px]" /> },
  { id: "runner", label: "Runner", icon: <Play className="w-[18px] h-[18px]" /> },
  { id: "toolbox", label: "Toolbox", icon: <Wrench className="w-[18px] h-[18px]" /> },
  { id: "import-export", label: "Import / Export", icon: <Import className="w-[18px] h-[18px]" /> },
];

export const App: React.FC = () => {
  const {
    initialized,
    init,
    activeView,
    setActiveView,
    sidebarOpen,
    sidebarWidth,
    setSidebarWidth,
    toggleSidebar,
    contextPanelOpen,
    contextPanelWidth,
    setContextPanelWidth,
    toggleContextPanel,
    splitLayout,
    toggleSplitLayout,
    settings,
    updateSettings,
    collections,
    activeCollectionRoot,
    activeEnvironment,
    tabs,
    activeTabId,
    setActiveTab,
    openNewTab,
    closeTab,
    reopenClosedTab,
    reorderTabs,
    saveActiveTab,
    sendActiveTab,
    setCommandPaletteOpen,
    externalChange,
    dismissExternalChange,
    refreshCollection,
  } = useAppStore();

  const [dragTabId, setDragTabId] = useState<string | null>(null);
  const [reqSplitPct, setReqSplitPct] = useState(48);
  const splitContainerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void init();
  }, [init]);

  // Global developer keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        setCommandPaletteOpen(true);
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setCommandPaletteOpen(true);
      } else if (mod && e.key === "Enter") {
        e.preventDefault();
        void sendActiveTab();
      } else if (mod && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void saveActiveTab();
      } else if (mod && e.key.toLowerCase() === "n" && !e.shiftKey) {
        e.preventDefault();
        setActiveView("collections");
        openNewTab();
      } else if (mod && e.key.toLowerCase() === "w") {
        e.preventDefault();
        if (activeTabId) closeTab(activeTabId);
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        reopenClosedTab();
      } else if (mod && e.key.toLowerCase() === "b") {
        e.preventDefault();
        toggleSidebar();
      } else if (mod && e.key === "Tab" && tabs.length > 1) {
        e.preventDefault();
        const curIdx = tabs.findIndex((t) => t.id === activeTabId);
        const dir = e.shiftKey ? -1 : 1;
        const nextIdx = (curIdx + dir + tabs.length) % tabs.length;
        setActiveTab(tabs[nextIdx].id);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeTabId, tabs, setActiveTab, closeTab, openNewTab, reopenClosedTab, saveActiveTab, sendActiveTab, setActiveView, setCommandPaletteOpen, toggleSidebar]);

  const startResizeSidebar = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = sidebarWidth;
    const onMove = (me: MouseEvent) => setSidebarWidth(startW + (me.clientX - startX));
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const startResizeSplit = (e: React.MouseEvent) => {
    e.preventDefault();
    const rect = splitContainerRef.current?.getBoundingClientRect();
    if (!rect) return;
    const onMove = (me: MouseEvent) => {
      if (splitLayout === "vertical") {
        const pct = ((me.clientY - rect.top) / rect.height) * 100;
        setReqSplitPct(Math.max(20, Math.min(80, pct)));
      } else {
        const pct = ((me.clientX - rect.left) / rect.width) * 100;
        setReqSplitPct(Math.max(20, Math.min(80, pct)));
      }
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const startResizeContext = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = contextPanelWidth;
    const onMove = (me: MouseEvent) => setContextPanelWidth(startW - (me.clientX - startX));
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const activeTab = tabs.find((t) => t.id === activeTabId) ?? null;
  const activeCol = collections.find((c) => c.rootPath === activeCollectionRoot) ?? null;
  const activeEnvObj = activeCol?.environments.find((e) => e.id === activeEnvironment) ?? null;

  if (!initialized) {
    return (
      <div className="h-screen w-screen flex flex-col items-center justify-center bg-[var(--bg-0)] gap-3">
        <SolarisLogo size={42} />
        <div className="text-sm font-semibold tracking-[0.22em] text-[var(--text-primary)]">
          SOLARIS
        </div>
        <div className="text-[11px] text-[var(--text-muted)]">Loading local YAML workspace...</div>
      </div>
    );
  }

  return (
    <div className="h-screen w-screen flex flex-col bg-[var(--bg-0)] text-[var(--text-primary)] overflow-hidden">
      {/* Top compact bar */}
      <header className="h-10 shrink-0 flex items-center justify-between px-3 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <div className="flex items-center gap-2.5">
          <SolarisLogo size={20} />
          <span className="text-[12px] font-bold tracking-[0.18em] text-[var(--text-primary)]">
            SOLARIS
          </span>
          <span className="text-[10px] font-mono-code px-1.5 py-0.5 rounded bg-[var(--bg-2)] border border-[var(--border)] text-[var(--text-muted)]">
            YAML v1
          </span>
          {activeCol && (
            <span className="text-[11.5px] text-[var(--text-secondary)] truncate max-w-[220px]">
              / {activeCol.config.info.name}
            </span>
          )}
        </div>

        <button
          onClick={() => setCommandPaletteOpen(true)}
          className="hidden sm:flex items-center gap-2 px-3 py-1 rounded border border-[var(--border)] bg-[var(--bg-0)] text-[11.5px] text-[var(--text-muted)] hover:border-[var(--border-strong)] hover:text-[var(--text-secondary)] w-80 justify-between transition-colors whitespace-nowrap"
        >
          <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
            <Command className="w-3 h-3 shrink-0" /> Search or run command...
          </span>
          <kbd className="font-mono-code text-[10px] shrink-0">Ctrl+Shift+P</kbd>
        </button>

        <div className="flex items-center gap-1">
          <button
            onClick={toggleSplitLayout}
            title="Toggle Vertical / Horizontal Split"
            className="p-1.5 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            {splitLayout === "vertical" ? (
              <Rows2 className="w-3.5 h-3.5" />
            ) : (
              <Columns2 className="w-3.5 h-3.5" />
            )}
          </button>
          <button
            onClick={() =>
              void updateSettings({ theme: settings.theme === "dark" ? "light" : "dark" })
            }
            title="Toggle Dark / Light Theme"
            className="p-1.5 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            {settings.theme === "dark" ? (
              <Sun className="w-3.5 h-3.5" />
            ) : (
              <Moon className="w-3.5 h-3.5" />
            )}
          </button>
          <button
            onClick={toggleContextPanel}
            title="Toggle Contextual Docs & Variables Panel"
            className={`p-1.5 rounded hover:bg-[var(--bg-2)] ${
              contextPanelOpen ? "text-[var(--accent)]" : "text-[var(--text-secondary)]"
            }`}
          >
            <PanelRight className="w-3.5 h-3.5" />
          </button>
        </div>
      </header>

      {/* External File Modification Banner */}
      {externalChange && (
        <div className="flex items-center justify-between px-3 py-1.5 bg-[var(--info-soft)] border-b border-[var(--info)]/30 text-[11.5px] text-[var(--info)]">
          <span className="truncate">
            External YAML edit detected ({externalChange.paths.length} file(s) changed on disk).
          </span>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={async () => {
                await refreshCollection(externalChange.collectionRoot);
                dismissExternalChange();
              }}
              className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[var(--info)] text-white text-[11px] font-medium"
            >
              <RefreshCw className="w-3 h-3" /> Reload
            </button>
            <button onClick={dismissExternalChange} className="hover:opacity-75">
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Main Workspace Area */}
      <div className="flex-1 flex min-h-0 overflow-hidden">
        {/* Left Activity Rail */}
        <nav
          aria-label="Primary navigation"
          className="w-11 shrink-0 flex flex-col items-center justify-between py-2 border-r border-[var(--border)] bg-[var(--bg-1)]"
        >
          <div className="flex flex-col items-center gap-1">
            {NAV_ITEMS.map((item) => {
              const active = activeView === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveView(item.id)}
                  title={item.label}
                  className={`relative w-8 h-8 flex items-center justify-center rounded transition-colors ${
                    active
                      ? "text-[var(--accent)] bg-[var(--accent-soft)]"
                      : "text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
                  }`}
                >
                  {active && (
                    <span className="absolute left-[-6px] top-1.5 bottom-1.5 w-[2px] rounded-r bg-[var(--accent)]" />
                  )}
                  {item.icon}
                </button>
              );
            })}
          </div>
          <button
            onClick={() => setActiveView("settings")}
            title="Settings"
            className={`w-8 h-8 flex items-center justify-center rounded transition-colors ${
              activeView === "settings"
                ? "text-[var(--accent)] bg-[var(--accent-soft)]"
                : "text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
            }`}
          >
            <Settings className="w-[18px] h-[18px]" />
          </button>
        </nav>

        {/* Center content depends on activeView */}
        {activeView === "collections" ? (
          <>
            {/* Resizable Left Sidebar */}
            {sidebarOpen && (
              <>
                <aside
                  style={{ width: sidebarWidth }}
                  className="shrink-0 h-full border-r border-[var(--border)] overflow-hidden"
                >
                  <CollectionSidebar />
                </aside>
                <div className="resize-handle-h" onMouseDown={startResizeSidebar} />
              </>
            )}

            {/* Tabbed Request / Response Workspace */}
            <main className="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
              {/* Tab Strip */}
              <div className="h-9 shrink-0 flex items-center bg-[var(--bg-1)] border-b border-[var(--border)] overflow-x-auto">
                {tabs.map((tab) => {
                  const active = tab.id === activeTabId;
                  return (
                    <div
                      key={tab.id}
                      draggable
                      onDragStart={() => setDragTabId(tab.id)}
                      onDragOver={(e) => e.preventDefault()}
                      onDrop={() => {
                        if (dragTabId) reorderTabs(dragTabId, tab.id);
                        setDragTabId(null);
                      }}
                      onClick={() => setActiveTab(tab.id)}
                      className={`group h-full flex items-center gap-1.5 px-3 border-r border-[var(--border)] cursor-pointer text-[12px] shrink-0 max-w-[200px] border-t-2 transition-colors ${
                        active
                          ? "bg-[var(--bg-0)] text-[var(--text-primary)] border-t-[var(--accent)]"
                          : "bg-[var(--bg-1)] text-[var(--text-secondary)] border-t-transparent hover:bg-[var(--bg-2)]"
                      }`}
                    >
                      <span
                        className="font-mono-code text-[9.5px] font-bold shrink-0"
                        style={{ color: methodColor(tab.request.request.method) }}
                      >
                        {shortMethodLabel(tab.request.request.method)}
                      </span>
                      <span className="truncate">{tab.title}</span>
                      {tab.dirty && (
                        <span className="w-1.5 h-1.5 rounded-full bg-[var(--accent)] shrink-0" title="Unsaved changes" />
                      )}
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          closeTab(tab.id);
                        }}
                        title="Close Tab (Ctrl+W)"
                        className="ml-0.5 p-0.5 rounded opacity-0 group-hover:opacity-100 text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-3)]"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    </div>
                  );
                })}
                <button
                  onClick={() => openNewTab()}
                  title="New Request Tab (Ctrl+N)"
                  className="h-full px-2.5 text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)] shrink-0"
                >
                  <Plus className="w-3.5 h-3.5" />
                </button>
              </div>

              {/* Active Tab Split Request/Response */}
              {activeTab ? (
                <div
                  ref={splitContainerRef}
                  className={`flex-1 flex min-h-0 overflow-hidden ${
                    splitLayout === "vertical" ? "flex-col" : "flex-row"
                  }`}
                >
                  <div
                    style={
                      splitLayout === "vertical"
                        ? { height: `${reqSplitPct}%` }
                        : { width: `${reqSplitPct}%` }
                    }
                    className="min-h-0 min-w-0 overflow-hidden"
                  >
                    <RequestPane tab={activeTab} />
                  </div>
                  <div
                    className={
                      splitLayout === "vertical"
                        ? "resize-handle-v border-t border-[var(--border)]"
                        : "resize-handle-h border-l border-[var(--border)]"
                    }
                    onMouseDown={startResizeSplit}
                  />
                  <div className="flex-1 min-h-0 min-w-0 overflow-hidden">
                    <ResponsePane tab={activeTab} />
                  </div>
                </div>
              ) : (
                <div className="flex-1 flex flex-col items-center justify-center text-center gap-3 p-6">
                  <SolarisLogo size={38} />
                  <h2 className="text-sm font-semibold text-[var(--text-primary)]">
                    No open request tabs
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)] max-w-sm">
                    Open a YAML request from your collection tree or press <kbd className="font-mono-code px-1 rounded border border-[var(--border)]">Ctrl+N</kbd> to start.
                  </p>
                  <button
                    onClick={() => openNewTab()}
                    className="px-3.5 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
                  >
                    New Request
                  </button>
                </div>
              )}
            </main>

            {/* Optional Right Contextual Panel */}
            {contextPanelOpen && (
              <>
                <div className="resize-handle-h" onMouseDown={startResizeContext} />
                <aside
                  style={{ width: contextPanelWidth }}
                  className="shrink-0 h-full border-l border-[var(--border)] bg-[var(--bg-1)] overflow-auto p-3 flex flex-col gap-4 text-xs"
                >
                  <div>
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                      Request Info
                    </div>
                    {activeTab ? (
                      <div className="flex flex-col gap-1 text-[var(--text-secondary)]">
                        <div className="font-medium text-[var(--text-primary)]">
                          {activeTab.request.info.name}
                        </div>
                        <div className="font-mono-code text-[10.5px] text-[var(--text-muted)] break-all">
                          {activeTab.relativePath ?? "Unsaved draft"}
                        </div>
                        {activeTab.request.info.description && (
                          <p className="text-[11.5px] mt-1">{activeTab.request.info.description}</p>
                        )}
                      </div>
                    ) : (
                      <div className="text-[var(--text-muted)]">Select a request.</div>
                    )}
                  </div>

                  <div>
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                      Active Variables ({activeEnvObj?.data.name ?? "Collection"})
                    </div>
                    <div className="flex flex-col gap-1 font-mono-code text-[11px]">
                      {Object.entries({
                        ...(activeCol?.config.variables ?? {}),
                        ...(activeEnvObj?.data.variables ?? {}),
                      }).map(([k, v]) => (
                        <div
                          key={k}
                          className="flex justify-between gap-2 py-1 border-b border-[var(--border)]"
                        >
                          <span className="text-[var(--info)] truncate">{k}</span>
                          <span className="text-[var(--text-muted)] truncate">
                            {v.secret ? "••••••••" : v.value ?? ""}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                </aside>
              </>
            )}
          </>
        ) : (
          <main className="flex-1 min-w-0 min-h-0 overflow-hidden">
            {activeView === "environments" && <EnvironmentsView />}
            {activeView === "auth" && <AuthProfilesView />}
            {activeView === "history" && <HistoryView />}
            {activeView === "cookies" && <CookiesView />}
            {activeView === "websocket" && <WebSocketView />}
            {activeView === "runner" && <RunnerView />}
            {activeView === "toolbox" && <ToolboxView />}
            {activeView === "import-export" && <ImportExportView />}
            {activeView === "settings" && <SettingsView />}
          </main>
        )}
      </div>

      {/* Bottom Status Bar */}
      <footer className="h-6 shrink-0 flex items-center justify-between px-3 border-t border-[var(--border)] bg-[var(--bg-1)] text-[10.5px] text-[var(--text-muted)]">
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1 text-[var(--success)] font-medium">
            <span className="w-1.5 h-1.5 rounded-full bg-[var(--success)]" />
            OFFLINE-FIRST · LOCAL
          </span>
          <span>Env: <strong className="text-[var(--text-secondary)]">{activeEnvObj?.data.name ?? "None"}</strong></span>
          {activeCol && (
            <span className="font-mono-code truncate max-w-xs hidden md:inline">
              {activeCol.rootPath}
            </span>
          )}
        </div>
        <div className="flex items-center gap-3 font-mono-code">
          <span>Rust · reqwest · rustls · oneyaml</span>
          <span>v0.2.0</span>
        </div>
      </footer>

      <CommandPalette />
      <ToastHost />
    </div>
  );
};
export default App;

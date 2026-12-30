import { create } from "zustand";
import { ipc, isTauri, type AppPaths, type CollectionChangedEvent } from "@/lib/ipc";
import {
  createBlankRequest,
  type ActiveView,
  type AppSettings,
  type CookieRecord,
  type HistoryEntry,
  type LoadedCollection,
  type OpenTab,
  type RequestFile,
  type WorkspaceRecord,
} from "@/types/solaris";

export interface ToastMessage {
  id: string;
  title: string;
  description?: string;
  tone: "info" | "success" | "warning" | "error";
}

interface AppState {
  initialized: boolean;
  appPaths: AppPaths | null;
  activeView: ActiveView;
  sidebarOpen: boolean;
  sidebarWidth: number;
  contextPanelOpen: boolean;
  contextPanelWidth: number;
  splitLayout: "vertical" | "horizontal";

  settings: AppSettings;
  workspaces: WorkspaceRecord[];
  activeWorkspaceId: string | null;

  collections: LoadedCollection[];
  activeCollectionRoot: string | null;
  activeEnvironment: string | null;

  tabs: OpenTab[];
  activeTabId: string | null;
  closedTabs: OpenTab[];

  history: HistoryEntry[];
  cookies: CookieRecord[];

  toasts: ToastMessage[];
  commandPaletteOpen: boolean;
  searchOpen: boolean;
  externalChange: CollectionChangedEvent | null;
  loadingLabel: string | null;

  // Actions
  init: () => Promise<void>;
  setActiveView: (view: ActiveView) => void;
  toggleSidebar: () => void;
  setSidebarWidth: (w: number) => void;
  toggleContextPanel: () => void;
  setContextPanelWidth: (w: number) => void;
  toggleSplitLayout: () => void;
  setCommandPaletteOpen: (open: boolean) => void;
  setSearchOpen: (open: boolean) => void;
  setActiveEnvironment: (env: string | null) => void;
  setActiveCollectionRoot: (root: string | null) => void;
  dismissExternalChange: () => void;

  toast: (title: string, tone?: ToastMessage["tone"], description?: string) => void;
  dismissToast: (id: string) => void;

  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  refreshCollection: (rootPath: string) => Promise<LoadedCollection | null>;
  openCollectionByPath: (rootPath: string) => Promise<LoadedCollection | null>;
  createCollection: (parentDir: string, name: string, description: string, gitignore: boolean) => Promise<void>;
  removeCollectionFromView: (rootPath: string) => void;

  openNewTab: (initial?: Partial<OpenTab>) => void;
  openRequestFromCollection: (collectionRoot: string, relativePath: string) => Promise<void>;
  openHistoryEntryInTab: (entry: HistoryEntry) => void;
  setActiveTab: (id: string) => void;
  closeTab: (id: string) => void;
  reopenClosedTab: () => void;
  reorderTabs: (fromId: string, toId: string) => void;
  updateTabRequest: (tabId: string, updater: (req: RequestFile) => RequestFile, rawYaml?: string) => void;
  updateTabRawYaml: (tabId: string, rawYaml: string, parsed?: RequestFile) => void;
  updateTabMeta: (tabId: string, patch: Partial<OpenTab>) => void;
  saveActiveTab: (forceRaw?: boolean, ignoreConflict?: boolean) => Promise<void>;
  reloadActiveTabFromDisk: () => Promise<void>;
  sendActiveTab: () => Promise<void>;
  cancelActiveTab: () => Promise<void>;

  refreshHistory: (search?: string, method?: string) => Promise<void>;
  refreshCookies: (domain?: string) => Promise<void>;
  refreshWorkspaces: () => Promise<void>;
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  accentColor: "#E09F3E",
  editorFont: "Cascadia Code, JetBrains Mono, Consolas, monospace",
  editorFontSize: 13,
  editorLineNumbers: true,
  editorWordWrap: true,
  editorTabSize: 2,
  editorAutocomplete: true,
  autosave: false,
  defaultTimeoutMs: 30_000,
  followRedirects: true,
  validateCertificates: true,
  maxRedirects: 10,
  maxResponseBytes: 50 * 1024 * 1024,
  globalProxy: { enabled: false, protocol: "http", host: "", port: 8080, bypass: [] },
  defaultHeaders: [{ key: "Accept", value: "*/*", enabled: true }],
  historyRetentionDays: 30,
  historyMaxEntries: 1000,
  historyExcludeSensitive: true,
  historySaveResponseBody: true,
  updateChecksEnabled: false,
  telemetryEnabled: false,
  shortcuts: {
    sendRequest: "Ctrl+Enter",
    newRequest: "Ctrl+N",
    saveRequest: "Ctrl+S",
    newCollection: "Ctrl+Shift+N",
    search: "Ctrl+Shift+F",
    commandPalette: "Ctrl+Shift+P",
    closeTab: "Ctrl+W",
    reopenTab: "Ctrl+Shift+T",
    switchTab: "Ctrl+Tab",
    toggleSidebar: "Ctrl+B",
    formatDocument: "Shift+Alt+F",
  },
};

function applyThemeClass(theme: AppSettings["theme"], accent: string) {
  const root = document.documentElement;
  const resolved =
    theme === "system"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light"
      : theme;
  root.classList.remove("dark", "light");
  root.classList.add(resolved);
  if (accent) {
    root.style.setProperty("--accent", accent);
  }
}

function makeId(): string {
  return Math.random().toString(36).slice(2) + Date.now().toString(36);
}

const initialSampleTab: OpenTab = {
  id: "tab-welcome",
  title: "Get Sample Post",
  request: createBlankRequest("Get Sample Post", "GET", "https://jsonplaceholder.typicode.com/posts/1"),
  rawYaml: `formatVersion: "1"\n\ninfo:\n  name: Get Sample Post\n  description: Sample starter request\n\nrequest:\n  method: GET\n  url: "{{base_url}}/posts/1"\n  auth:\n    type: inherit\n  body:\n    type: none\n`,
  dirty: false,
  sending: false,
  activeSubTab: "params",
  activeRespTab: "pretty",
};

export const useAppStore = create<AppState>((set, get) => ({
  initialized: false,
  appPaths: null,
  activeView: "collections",
  sidebarOpen: true,
  sidebarWidth: 272,
  contextPanelOpen: false,
  contextPanelWidth: 290,
  splitLayout: "vertical",

  settings: DEFAULT_SETTINGS,
  workspaces: [],
  activeWorkspaceId: null,

  collections: [],
  activeCollectionRoot: null,
  activeEnvironment: null,

  tabs: [initialSampleTab],
  activeTabId: initialSampleTab.id,
  closedTabs: [],

  history: [],
  cookies: [],

  toasts: [],
  commandPaletteOpen: false,
  searchOpen: false,
  externalChange: null,
  loadingLabel: null,

  init: async () => {
    applyThemeClass(DEFAULT_SETTINGS.theme, DEFAULT_SETTINGS.accentColor);
    if (!isTauri()) {
      set({ initialized: true });
      return;
    }
    try {
      const [appPaths, settings, workspaces] = await Promise.all([
        ipc.getAppPaths(),
        ipc.getSettings(),
        ipc.listWorkspaces(),
      ]);
      applyThemeClass(settings.theme, settings.accentColor);
      set({ appPaths, settings, workspaces });

      // Ensure starter sample collection exists on first launch
      const sample = await ipc.ensureSampleCollection();
      const savedPathsRaw = await ipc.getKv("open_collections");
      const savedEnv = await ipc.getKv("active_environment");
      let loadedCols: LoadedCollection[] = [sample];
      if (savedPathsRaw) {
        try {
          const paths: string[] = JSON.parse(savedPathsRaw);
          const unique = Array.from(new Set(paths));
          const results = await Promise.allSettled(unique.map((p) => ipc.loadCollection(p)));
          const ok = results
            .filter((r): r is PromiseFulfilledResult<LoadedCollection> => r.status === "fulfilled")
            .map((r) => r.value);
          if (ok.length > 0) loadedCols = ok;
        } catch {
          // ignore malformed saved paths
        }
      }

      const activeCol = loadedCols[0] ?? null;
      let initialTabs: OpenTab[] = [];
      if (activeCol && activeCol.requests.length > 0) {
        const firstReq = await ipc.loadRequest(activeCol.rootPath, activeCol.requests[0].path);
        initialTabs = [
          {
            id: makeId(),
            title: firstReq.data.info.name,
            collectionRoot: firstReq.collectionRoot,
            relativePath: firstReq.relativePath,
            fileHash: firstReq.fileHash,
            request: firstReq.data,
            rawYaml: firstReq.rawYaml,
            dirty: false,
            sending: false,
            activeSubTab: "params",
            activeRespTab: "pretty",
          },
        ];
      } else {
        initialTabs = [initialSampleTab];
      }

      set({
        collections: loadedCols,
        activeCollectionRoot: activeCol?.rootPath ?? null,
        activeEnvironment: savedEnv ?? activeCol?.environments[0]?.id ?? null,
        tabs: initialTabs,
        activeTabId: initialTabs[0]?.id ?? null,
        initialized: true,
      });

      // Listen for external YAML edits (VS Code, git pull, etc.)
      await ipc.onCollectionChanged((ev) => {
        set({ externalChange: ev });
      });

      void get().refreshHistory();
      void get().refreshCookies();
    } catch (err) {
      get().toast("Failed to initialize backend", "error", String(err));
      set({ initialized: true });
    }
  },

  setActiveView: (activeView) => set({ activeView }),
  toggleSidebar: () => set((s) => ({ sidebarOpen: !s.sidebarOpen })),
  setSidebarWidth: (sidebarWidth) => set({ sidebarWidth: Math.max(200, Math.min(480, sidebarWidth)) }),
  toggleContextPanel: () => set((s) => ({ contextPanelOpen: !s.contextPanelOpen })),
  setContextPanelWidth: (contextPanelWidth) =>
    set({ contextPanelWidth: Math.max(220, Math.min(480, contextPanelWidth)) }),
  toggleSplitLayout: () =>
    set((s) => ({ splitLayout: s.splitLayout === "vertical" ? "horizontal" : "vertical" })),
  setCommandPaletteOpen: (commandPaletteOpen) => set({ commandPaletteOpen }),
  setSearchOpen: (searchOpen) => set({ searchOpen }),
  dismissExternalChange: () => set({ externalChange: null }),

  setActiveEnvironment: (activeEnvironment) => {
    set({ activeEnvironment });
    if (isTauri()) {
      void ipc.setKv("active_environment", activeEnvironment ?? "");
    }
  },

  setActiveCollectionRoot: (activeCollectionRoot) => set({ activeCollectionRoot }),

  toast: (title, tone = "info", description) => {
    const id = makeId();
    set((s) => ({ toasts: [...s.toasts.slice(-4), { id, title, tone, description }] }));
    window.setTimeout(() => get().dismissToast(id), tone === "error" ? 6000 : 3500);
  },

  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  updateSettings: async (patch) => {
    const next = { ...get().settings, ...patch };
    applyThemeClass(next.theme, next.accentColor);
    set({ settings: next });
    if (isTauri()) {
      try {
        await ipc.saveSettings(next);
      } catch (err) {
        get().toast("Failed to save settings", "error", String(err));
      }
    }
  },

  refreshCollection: async (rootPath) => {
    if (!isTauri()) return null;
    try {
      const col = await ipc.loadCollection(rootPath);
      set((s) => ({
        collections: s.collections.some((c) => c.rootPath === rootPath)
          ? s.collections.map((c) => (c.rootPath === rootPath ? col : c))
          : [...s.collections, col],
      }));
      return col;
    } catch (err) {
      get().toast("Failed to reload collection", "error", String(err));
      return null;
    }
  },

  openCollectionByPath: async (rootPath) => {
    if (!isTauri()) return null;
    try {
      const col = await ipc.loadCollection(rootPath);
      set((s) => {
        const exists = s.collections.some((c) => c.rootPath === col.rootPath);
        const nextCols = exists
          ? s.collections.map((c) => (c.rootPath === col.rootPath ? col : c))
          : [...s.collections, col];
        void ipc.setKv("open_collections", JSON.stringify(nextCols.map((c) => c.rootPath)));
        return {
          collections: nextCols,
          activeCollectionRoot: col.rootPath,
          activeEnvironment: s.activeEnvironment ?? col.environments[0]?.id ?? null,
        };
      });
      get().toast(`Opened collection "${col.config.info.name}"`, "success");
      return col;
    } catch (err) {
      get().toast("Could not open collection", "error", String(err));
      return null;
    }
  },

  createCollection: async (parentDir, name, description, gitignore) => {
    if (!isTauri()) return;
    try {
      const col = await ipc.createCollection(parentDir, name, description, gitignore);
      set((s) => {
        const nextCols = [...s.collections, col];
        void ipc.setKv("open_collections", JSON.stringify(nextCols.map((c) => c.rootPath)));
        return {
          collections: nextCols,
          activeCollectionRoot: col.rootPath,
          activeEnvironment: col.environments[0]?.id ?? null,
        };
      });
      get().toast(`Created collection "${col.config.info.name}"`, "success");
    } catch (err) {
      get().toast("Failed to create collection", "error", String(err));
    }
  },

  removeCollectionFromView: (rootPath) => {
    if (isTauri()) {
      void ipc.unwatchCollection(rootPath);
    }
    set((s) => {
      const next = s.collections.filter((c) => c.rootPath !== rootPath);
      if (isTauri()) {
        void ipc.setKv("open_collections", JSON.stringify(next.map((c) => c.rootPath)));
      }
      return {
        collections: next,
        activeCollectionRoot:
          s.activeCollectionRoot === rootPath ? next[0]?.rootPath ?? null : s.activeCollectionRoot,
      };
    });
  },

  openNewTab: (initial) => {
    const req = initial?.request ?? createBlankRequest("Untitled Request", "GET", "");
    const tab: OpenTab = {
      id: makeId(),
      title: initial?.title ?? req.info.name,
      collectionRoot: initial?.collectionRoot ?? get().activeCollectionRoot,
      relativePath: initial?.relativePath ?? null,
      fileHash: initial?.fileHash ?? null,
      request: req,
      rawYaml:
        initial?.rawYaml ??
        `formatVersion: "1"\n\ninfo:\n  name: ${req.info.name}\n\nrequest:\n  method: ${req.request.method}\n  url: "${req.request.url}"\n  auth:\n    type: inherit\n  body:\n    type: none\n`,
      dirty: initial?.dirty ?? true,
      sending: false,
      activeSubTab: initial?.activeSubTab ?? "params",
      activeRespTab: initial?.activeRespTab ?? "pretty",
    };
    set((s) => ({ tabs: [...s.tabs, tab], activeTabId: tab.id }));
  },

  openRequestFromCollection: async (collectionRoot, relativePath) => {
    const existing = get().tabs.find(
      (t) => t.collectionRoot === collectionRoot && t.relativePath === relativePath,
    );
    if (existing) {
      set({ activeTabId: existing.id, activeCollectionRoot: collectionRoot });
      return;
    }
    try {
      const loaded = await ipc.loadRequest(collectionRoot, relativePath);
      const tab: OpenTab = {
        id: makeId(),
        title: loaded.data.info.name,
        collectionRoot: loaded.collectionRoot,
        relativePath: loaded.relativePath,
        fileHash: loaded.fileHash,
        request: loaded.data,
        rawYaml: loaded.rawYaml,
        dirty: false,
        sending: false,
        activeSubTab: "params",
        activeRespTab: "pretty",
      };
      set((s) => ({
        tabs: [...s.tabs, tab],
        activeTabId: tab.id,
        activeCollectionRoot: collectionRoot,
      }));
    } catch (err) {
      get().toast("Failed to open request", "error", String(err));
    }
  },

  openHistoryEntryInTab: (entry) => {
    let headers = [];
    try {
      headers = JSON.parse(entry.requestHeadersJson || "[]");
    } catch {
      headers = [];
    }
    const req = createBlankRequest(`${entry.method} ${entry.url.slice(0, 28)}`, entry.method, entry.url);
    req.request.headers = headers;
    if (entry.requestBody) {
      req.request.body = { type: "raw", content: entry.requestBody };
    }
    get().openNewTab({ title: req.info.name, request: req, dirty: true });
  },

  setActiveTab: (activeTabId) => set({ activeTabId }),

  closeTab: (id) => {
    set((s) => {
      const idx = s.tabs.findIndex((t) => t.id === id);
      if (idx === -1) return s;
      const closed = s.tabs[idx];
      const next = s.tabs.filter((t) => t.id !== id);
      const nextActive =
        s.activeTabId === id
          ? next[Math.min(idx, next.length - 1)]?.id ?? null
          : s.activeTabId;
      return {
        tabs: next,
        activeTabId: nextActive,
        closedTabs: [closed, ...s.closedTabs].slice(0, 15),
      };
    });
  },

  reopenClosedTab: () => {
    set((s) => {
      if (s.closedTabs.length === 0) return s;
      const [restore, ...rest] = s.closedTabs;
      return {
        tabs: [...s.tabs, restore],
        activeTabId: restore.id,
        closedTabs: rest,
      };
    });
  },

  reorderTabs: (fromId, toId) => {
    if (fromId === toId) return;
    set((s) => {
      const arr = [...s.tabs];
      const fromIdx = arr.findIndex((t) => t.id === fromId);
      const toIdx = arr.findIndex((t) => t.id === toId);
      if (fromIdx === -1 || toIdx === -1) return s;
      const [moved] = arr.splice(fromIdx, 1);
      arr.splice(toIdx, 0, moved);
      return { tabs: arr };
    });
  },

  updateTabRequest: (tabId, updater, rawYaml) => {
    set((s) => ({
      tabs: s.tabs.map((t) => {
        if (t.id !== tabId) return t;
        const nextReq = updater(t.request);
        return {
          ...t,
          title: nextReq.info.name || t.title,
          request: nextReq,
          rawYaml: rawYaml ?? t.rawYaml,
          dirty: true,
        };
      }),
    }));
  },

  updateTabRawYaml: (tabId, rawYaml, parsed) => {
    set((s) => ({
      tabs: s.tabs.map((t) => {
        if (t.id !== tabId) return t;
        return {
          ...t,
          rawYaml,
          request: parsed ?? t.request,
          title: parsed?.info.name ?? t.title,
          dirty: true,
        };
      }),
    }));
  },

  updateTabMeta: (tabId, patch) => {
    set((s) => ({
      tabs: s.tabs.map((t) => (t.id === tabId ? { ...t, ...patch } : t)),
    }));
  },

  saveActiveTab: async (forceRaw = false, ignoreConflict = false) => {
    const state = get();
    const tab = state.tabs.find((t) => t.id === state.activeTabId);
    if (!tab) return;
    if (!isTauri()) {
      get().toast("Saved locally (browser preview mode)", "info");
      return;
    }
    const colRoot = tab.collectionRoot ?? state.activeCollectionRoot;
    if (!colRoot) {
      get().toast("Open or create a collection first to save YAML files", "warning");
      return;
    }
    try {
      if (!tab.relativePath) {
        const created = await ipc.createRequest(
          colRoot,
          "folders",
          tab.request.info.name || "Untitled Request",
          tab.request.request.method,
          tab.request.request.url,
        );
        const saved = await ipc.saveRequest(colRoot, created.relativePath, tab.request, created.fileHash);
        set((s) => ({
          tabs: s.tabs.map((t) =>
            t.id === tab.id
              ? {
                  ...t,
                  collectionRoot: colRoot,
                  relativePath: saved.relativePath,
                  fileHash: saved.fileHash,
                  rawYaml: saved.rawYaml,
                  dirty: false,
                  conflictDetected: false,
                }
              : t,
          ),
        }));
        await get().refreshCollection(colRoot);
        get().toast(`Saved ${saved.relativePath}`, "success");
        return;
      }

      const expectedHash = ignoreConflict ? null : tab.fileHash;
      if (forceRaw || tab.activeSubTab === "yaml") {
        const newHash = await ipc.saveRawYaml(colRoot, tab.relativePath, tab.rawYaml, expectedHash);
        let parsed = tab.request;
        try {
          parsed = await ipc.parseRequestYaml(tab.rawYaml);
        } catch {
          // Allow saving raw draft even while editing
        }
        set((s) => ({
          tabs: s.tabs.map((t) =>
            t.id === tab.id
              ? {
                  ...t,
                  fileHash: newHash,
                  request: parsed,
                  title: parsed.info.name,
                  dirty: false,
                  conflictDetected: false,
                }
              : t,
          ),
        }));
      } else {
        const saved = await ipc.saveRequest(colRoot, tab.relativePath, tab.request, expectedHash);
        set((s) => ({
          tabs: s.tabs.map((t) =>
            t.id === tab.id
              ? {
                  ...t,
                  fileHash: saved.fileHash,
                  rawYaml: saved.rawYaml,
                  dirty: false,
                  conflictDetected: false,
                }
              : t,
          ),
        }));
      }
      await get().refreshCollection(colRoot);
      get().toast(`Saved ${tab.relativePath}`, "success");
    } catch (err) {
      const msg = String(err);
      if (msg.toLowerCase().includes("conflict")) {
        set((s) => ({
          tabs: s.tabs.map((t) => (t.id === tab.id ? { ...t, conflictDetected: true } : t)),
        }));
        get().toast(
          "External modification conflict",
          "warning",
          "Use Reload or Overwrite in the request bar banner.",
        );
      } else {
        get().toast("Failed to save request", "error", msg);
      }
    }
  },

  reloadActiveTabFromDisk: async () => {
    const state = get();
    const tab = state.tabs.find((t) => t.id === state.activeTabId);
    if (!tab || !tab.collectionRoot || !tab.relativePath || !isTauri()) return;
    try {
      const loaded = await ipc.loadRequest(tab.collectionRoot, tab.relativePath);
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tab.id
            ? {
                ...t,
                title: loaded.data.info.name,
                fileHash: loaded.fileHash,
                request: loaded.data,
                rawYaml: loaded.rawYaml,
                dirty: false,
                conflictDetected: false,
              }
            : t,
        ),
      }));
      await get().refreshCollection(tab.collectionRoot);
      get().toast(`Reloaded ${tab.relativePath} from disk`, "info");
    } catch (err) {
      get().toast("Failed to reload request", "error", String(err));
    }
  },

  sendActiveTab: async () => {
    const state = get();
    const tab = state.tabs.find((t) => t.id === state.activeTabId);
    if (!tab || tab.sending) return;

    if (!isTauri()) {
      get().toast(
        "Desktop runtime required",
        "warning",
        "SOLARIS executes HTTP requests strictly in Rust via Tauri — never browser fetch.",
      );
      return;
    }

    const requestId = `req-${makeId()}`;
    set((s) => ({
      tabs: s.tabs.map((t) =>
        t.id === tab.id
          ? { ...t, sending: true, activeRequestId: requestId, error: null, response: null }
          : t,
      ),
    }));

    try {
      const resp = await ipc.executeRequest({
        requestId,
        collectionRoot: tab.collectionRoot ?? state.activeCollectionRoot,
        requestPath: tab.relativePath,
        environmentName: state.activeEnvironment,
        workspaceId: state.activeWorkspaceId,
        request: tab.request,
      });

      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tab.id
            ? {
                ...t,
                sending: false,
                activeRequestId: null,
                response: resp,
                error: null,
                activeRespTab:
                  resp.testResults.length > 0 && resp.testResults.some((tr) => !tr.passed)
                    ? "tests"
                    : "pretty",
              }
            : t,
        ),
      }));

      // Apply script environment updates back to active environment YAML
      const envUpdates = Object.entries(resp.envUpdates ?? {});
      if (envUpdates.length > 0 && state.activeCollectionRoot && state.activeEnvironment) {
        const col = state.collections.find((c) => c.rootPath === state.activeCollectionRoot);
        const env = col?.environments.find((e) => e.id === state.activeEnvironment);
        if (env) {
          const nextVars = { ...env.data.variables };
          for (const [k, v] of envUpdates) {
            if (v === null) {
              delete nextVars[k];
            } else {
              nextVars[k] = { value: v, secret: nextVars[k]?.secret ?? false, enabled: true };
            }
          }
          await ipc.saveEnvironment(
            env.filePath.replace(/[\\/]environments[\\/].*$/, ""),
            env.id,
            { ...env.data, variables: nextVars },
            env.fileHash,
          );
          await get().refreshCollection(state.activeCollectionRoot);
        }
      }

      void get().refreshHistory();
      void get().refreshCookies();
    } catch (err) {
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tab.id
            ? { ...t, sending: false, activeRequestId: null, error: String(err) }
            : t,
        ),
      }));
    }
  },

  cancelActiveTab: async () => {
    const tab = get().tabs.find((t) => t.id === get().activeTabId);
    if (!tab || !tab.sending) return;
    if (tab.activeRequestId && isTauri()) {
      await ipc.cancelRequest(tab.activeRequestId);
    }
    set((s) => ({
      tabs: s.tabs.map((t) =>
        t.id === tab.id ? { ...t, sending: false, activeRequestId: null } : t,
      ),
    }));
  },

  refreshHistory: async (search, method) => {
    if (!isTauri()) return;
    try {
      const history = await ipc.listHistory(search, method, 300);
      set({ history });
    } catch {
      // silent
    }
  },

  refreshCookies: async (domain) => {
    if (!isTauri()) return;
    try {
      const cookies = await ipc.listCookies(domain);
      set({ cookies });
    } catch {
      // silent
    }
  },

  refreshWorkspaces: async () => {
    if (!isTauri()) return;
    try {
      const workspaces = await ipc.listWorkspaces();
      set({ workspaces });
    } catch {
      // silent
    }
  },
}));

import React, { useEffect, useMemo, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  AlertTriangle,
  CheckCircle2,
  Code2,
  FolderOpen,
  KeyRound,
  Play,
  Plus,
  RefreshCw,
  Save,
  Send,
  ShieldAlert,
  Sparkles,
  Square,
  Terminal,
  Trash2,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import { CodeEditor } from "@/components/CodeEditor";
import { KeyValueEditor } from "./KeyValueEditor";
import {
  methodColor,
  type AuthConfig,
  type HeaderEntry,
  type OpenTab,
  type RequestBody,
  type TestAssertion,
  type YamlDiagnostic,
} from "@/types/solaris";

const HTTP_METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE"];
const COMMON_HEADERS = [
  "Accept",
  "Authorization",
  "Cache-Control",
  "Content-Type",
  "Cookie",
  "If-None-Match",
  "Origin",
  "User-Agent",
  "X-API-Key",
  "X-Request-ID",
];

function serializeHeadersBulk(headers: HeaderEntry[]): string {
  return headers
    .map((h) => `${h.enabled ? "" : "// "}${h.key}: ${h.value}`)
    .join("\n");
}

function parseHeadersBulk(text: string): HeaderEntry[] {
  const out: HeaderEntry[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const trimmed = raw.trim();
    if (!trimmed) continue;
    let enabled = true;
    let line = trimmed;
    if (line.startsWith("//") || line.startsWith("#")) {
      enabled = false;
      line = line.replace(/^(\/\/|#)\s*/, "");
    }
    const idx = line.indexOf(":");
    if (idx <= 0) continue;
    out.push({
      key: line.slice(0, idx).trim(),
      value: line.slice(idx + 1).trim(),
      enabled,
    });
  }
  return out;
}

interface RequestPaneProps {
  tab: OpenTab;
}

export const RequestPane: React.FC<RequestPaneProps> = ({ tab }) => {
  const {
    collections,
    activeCollectionRoot,
    activeEnvironment,
    setActiveEnvironment,
    updateTabRequest,
    updateTabRawYaml,
    updateTabMeta,
    saveActiveTab,
    reloadActiveTabFromDisk,
    sendActiveTab,
    cancelActiveTab,
    settings,
    toast,
  } = useAppStore();

  const [yamlDiags, setYamlDiags] = useState<YamlDiagnostic[]>([]);
  const [pkceState, setPkceState] = useState<{ codeVerifier: string; state: string } | null>(null);
  const [bulkHeaders, setBulkHeaders] = useState(false);
  const [bulkText, setBulkText] = useState("");
  const [oauthCode, setOauthCode] = useState("");

  const activeCol = useMemo(
    () => collections.find((c) => c.rootPath === (tab.collectionRoot ?? activeCollectionRoot)),
    [collections, tab.collectionRoot, activeCollectionRoot],
  );

  const availableVars = useMemo(() => {
    const names = new Set<string>();
    if (activeCol) {
      Object.keys(activeCol.config.variables ?? {}).forEach((k) => names.add(k));
      const env = activeCol.environments.find((e) => e.id === activeEnvironment);
      if (env) Object.keys(env.data.variables ?? {}).forEach((k) => names.add(k));
    }
    Object.keys(tab.request.variables ?? {}).forEach((k) => names.add(k));
    return Array.from(names).sort();
  }, [activeCol, activeEnvironment, tab.request.variables]);

  // Live Rust YAML schema validation whenever the YAML tab is open
  useEffect(() => {
    if (tab.activeSubTab !== "yaml" || !isTauri()) return;
    const timer = window.setTimeout(() => {
      void ipc.validateYaml(tab.rawYaml, "request").then(setYamlDiags).catch(() => {});
    }, 200);
    return () => window.clearTimeout(timer);
  }, [tab.rawYaml, tab.activeSubTab]);

  const handleFormatYaml = async () => {
    if (!isTauri()) return;
    try {
      const formatted = await ipc.formatYaml(tab.rawYaml);
      updateTabRawYaml(tab.id, formatted);
      toast("Formatted YAML (comments preserved)", "success");
    } catch (err) {
      toast("Format failed", "error", String(err));
    }
  };

  const handleFormatJsonBody = async () => {
    if (tab.request.request.body.type !== "json") return;
    try {
      const formatted = isTauri()
        ? await ipc.formatJson(tab.request.request.body.content)
        : JSON.stringify(JSON.parse(tab.request.request.body.content), null, 2);
      updateTabRequest(tab.id, (r) => ({
        ...r,
        request: { ...r.request, body: { type: "json", content: formatted } },
      }));
    } catch (err) {
      toast("Invalid JSON", "error", String(err));
    }
  };

  const setBodyType = (type: RequestBody["type"]) => {
    let next: RequestBody;
    switch (type) {
      case "json":
        next = { type: "json", content: "{\n  \n}" };
        break;
      case "xml":
        next = { type: "xml", content: "<root>\n  \n</root>" };
        break;
      case "text":
        next = { type: "text", content: "" };
        break;
      case "html":
        next = { type: "html", content: "" };
        break;
      case "javascript":
        next = { type: "javascript", content: "" };
        break;
      case "raw":
        next = { type: "raw", content: "", contentType: "text/plain" };
        break;
      case "form-urlencoded":
        next = { type: "form-urlencoded", fields: [{ key: "", value: "", fieldType: "text", enabled: true }] };
        break;
      case "multipart":
        next = { type: "multipart", fields: [{ key: "", value: "", fieldType: "text", enabled: true }] };
        break;
      case "binary":
        next = { type: "binary", filePath: "" };
        break;
      case "graphql":
        next = { type: "graphql", query: "query {\n  \n}", variables: "{}" };
        break;
      default:
        next = { type: "none" };
    }
    updateTabRequest(tab.id, (r) => ({ ...r, request: { ...r.request, body: next } }));
  };

  const auth = tab.request.request.auth;
  const setAuthType = (type: AuthConfig["type"]) => {
    let next: AuthConfig;
    switch (type) {
      case "none":
        next = { type: "none" };
        break;
      case "basic":
        next = { type: "basic", username: "", password: "" };
        break;
      case "bearer":
        next = { type: "bearer", token: "{{api_token}}", prefix: "Bearer" };
        break;
      case "api-key":
        next = { type: "api-key", key: "X-API-Key", value: "{{api_key}}", addTo: "header" };
        break;
      case "digest":
        next = { type: "digest", username: "", password: "" };
        break;
      case "oauth2":
        next = {
          type: "oauth2",
          grantType: "client_credentials",
          tokenUrl: "",
          clientId: "",
          usePkce: true,
        };
        break;
      case "custom-header":
        next = { type: "custom-header", headers: [{ key: "", value: "", enabled: true }] };
        break;
      case "profile":
        next = { type: "profile", name: activeCol?.authProfiles[0]?.id ?? "" };
        break;
      default:
        next = { type: "inherit" };
    }
    updateTabRequest(tab.id, (r) => ({ ...r, request: { ...r.request, auth: next } }));
  };

  const subTabs: { id: OpenTab["activeSubTab"]; label: string; badge?: number }[] = [
    { id: "params", label: "Params", badge: tab.request.request.query.filter((q) => q.enabled).length || undefined },
    { id: "headers", label: "Headers", badge: tab.request.request.headers.filter((h) => h.enabled).length || undefined },
    { id: "body", label: "Body" },
    { id: "auth", label: "Auth" },
    { id: "scripts", label: "Scripts" },
    { id: "tests", label: "Tests", badge: (tab.request.tests?.length ?? 0) || undefined },
    { id: "settings", label: "Settings" },
    { id: "yaml", label: "YAML", badge: yamlDiags.filter((d) => d.severity === "error").length || undefined },
  ];

  const tlsDisabled = tab.request.settings?.validateCertificates === false;

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)] min-h-0">
      {/* Top Request Bar */}
      <div className="flex items-center gap-2 px-3 py-2 border-b border-[var(--border)] bg-[var(--bg-1)]">
        {/* Editable method + URL group */}
        <div className="flex-1 flex items-center rounded border border-[var(--border-strong)] bg-[var(--bg-0)] overflow-hidden focus-within:border-[var(--accent)] transition-colors">
          <select
            value={HTTP_METHODS.includes(tab.request.request.method.toUpperCase()) ? tab.request.request.method.toUpperCase() : "__CUSTOM__"}
            onChange={(e) => {
              if (e.target.value === "__CUSTOM__") {
                const verb = window.prompt("Enter custom HTTP method (e.g. PROPFIND, PURGE, LINK):", tab.request.request.method);
                if (verb?.trim()) {
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    request: { ...r.request, method: verb.trim().toUpperCase() },
                  }));
                }
                return;
              }
              updateTabRequest(tab.id, (r) => ({
                ...r,
                request: { ...r.request, method: e.target.value },
              }));
            }}
            style={{ color: methodColor(tab.request.request.method) }}
            className="bg-transparent font-mono-code font-bold text-[12px] pl-2.5 pr-1 py-1.5 cursor-pointer border-r border-[var(--border)] focus:outline-none"
          >
            {HTTP_METHODS.map((m) => (
              <option key={m} value={m} className="bg-[var(--bg-1)] text-[var(--text-primary)]">
                {m}
              </option>
            ))}
            {!HTTP_METHODS.includes(tab.request.request.method.toUpperCase()) && (
              <option value="__CUSTOM__" className="bg-[var(--bg-1)] text-[var(--text-primary)]">
                {tab.request.request.method.toUpperCase()}
              </option>
            )}
            <option value="__CUSTOM__" className="bg-[var(--bg-1)] text-[var(--text-secondary)]">
              Custom…
            </option>
          </select>
          <input
            value={tab.request.request.url}
            onChange={(e) =>
              updateTabRequest(tab.id, (r) => ({
                ...r,
                request: { ...r.request, url: e.target.value },
              }))
            }
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.ctrlKey || e.metaKey || !e.shiftKey)) {
                e.preventDefault();
                void sendActiveTab();
              }
            }}
            placeholder="https://api.example.com/v1/resource  or  {{base_url}}/users"
            className="flex-1 px-2.5 py-1.5 bg-transparent font-mono-code text-[12.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
        </div>

        {/* Active Environment selector */}
        <select
          value={activeEnvironment ?? ""}
          onChange={(e) => setActiveEnvironment(e.target.value || null)}
          title="Active Environment"
          className="px-2 py-1.5 text-[11.5px] rounded border border-[var(--border)] bg-[var(--bg-0)] text-[var(--text-secondary)] max-w-[140px] cursor-pointer"
        >
          <option value="">No Env</option>
          {(activeCol?.environments ?? []).map((env) => (
            <option key={env.id} value={env.id}>
              {env.data.name}
            </option>
          ))}
        </select>

        {/* Copy as cURL */}
        <button
          onClick={async () => {
            try {
              const curl = isTauri()
                ? await ipc.exportCurl(tab.request)
                : `curl -X ${tab.request.request.method} '${tab.request.request.url}'`;
              await navigator.clipboard.writeText(curl);
              toast("Copied as cURL command", "success");
            } catch (err) {
              toast("Could not copy cURL", "error", String(err));
            }
          }}
          title="Copy Request as cURL"
          className="p-1.5 rounded border border-[var(--border)] text-[var(--text-secondary)] bg-[var(--bg-0)] hover:bg-[var(--bg-2)] hover:text-[var(--text-primary)]"
        >
          <Terminal className="w-3.5 h-3.5" />
        </button>

        {/* Save */}
        <button
          onClick={() => void saveActiveTab()}
          title="Save Request to YAML (Ctrl+S)"
          className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 text-[12px] font-medium rounded border transition-colors ${
            tab.dirty
              ? "border-[var(--accent)] text-[var(--accent)] bg-[var(--accent-soft)] hover:bg-[var(--accent)] hover:text-[var(--accent-text)]"
              : "border-[var(--border)] text-[var(--text-secondary)] bg-[var(--bg-0)] hover:bg-[var(--bg-2)]"
          }`}
        >
          <Save className="w-3.5 h-3.5" />
          Save
        </button>

        {/* Send / Cancel */}
        {tab.sending ? (
          <button
            onClick={() => void cancelActiveTab()}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12px] font-semibold rounded bg-[var(--danger)] text-white hover:opacity-90"
          >
            <Square className="w-3 h-3 fill-current" />
            Cancel
          </button>
        ) : (
          <button
            onClick={() => void sendActiveTab()}
            title="Send Request (Ctrl+Enter)"
            className="inline-flex items-center gap-1.5 px-4 py-1.5 text-[12px] font-semibold rounded bg-[var(--accent)] text-[var(--accent-text)] hover:bg-[var(--accent-hover)] transition-colors"
          >
            <Send className="w-3.5 h-3.5" />
            Send
          </button>
        )}
      </div>

      {/* External File Conflict Resolution Banner */}
      {tab.conflictDetected && (
        <div className="flex items-center justify-between gap-2 px-3 py-1.5 bg-[var(--danger-soft)] border-b border-[var(--danger)]/35 text-[11.5px] text-[var(--danger)]">
          <span className="inline-flex items-center gap-1.5">
            <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
            This YAML file was modified externally since you loaded it. Save blocked to protect your changes.
          </span>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              onClick={() => void reloadActiveTabFromDisk()}
              className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[var(--bg-0)] border border-[var(--border-strong)] text-[var(--text-primary)] text-[11px] font-medium hover:bg-[var(--bg-2)]"
            >
              <RefreshCw className="w-3 h-3" /> Reload from Disk
            </button>
            <button
              onClick={() => void saveActiveTab(false, true)}
              className="px-2 py-0.5 rounded bg-[var(--danger)] text-white text-[11px] font-medium hover:opacity-90"
            >
              Overwrite Disk
            </button>
          </div>
        </div>
      )}

      {/* TLS Warning Banner */}
      {tlsDisabled && (
        <div className="flex items-center gap-2 px-3 py-1.5 bg-[var(--warning-soft)] border-b border-[var(--warning)]/30 text-[11.5px] text-[var(--warning)]">
          <ShieldAlert className="w-3.5 h-3.5 shrink-0" />
          <span>TLS certificate verification is disabled for this request. Do not use with production secrets.</span>
        </div>
      )}

      {/* Request Sub-tabs */}
      <div className="flex items-center gap-0.5 px-2 border-b border-[var(--border)] bg-[var(--bg-1)] overflow-x-auto">
        {subTabs.map((st) => {
          const active = tab.activeSubTab === st.id;
          return (
            <button
              key={st.id}
              onClick={() => updateTabMeta(tab.id, { activeSubTab: st.id })}
              className={`inline-flex items-center gap-1.5 px-2.5 py-2 text-[12px] border-b-2 transition-colors whitespace-nowrap ${
                active
                  ? "border-[var(--accent)] text-[var(--text-primary)] font-medium"
                  : "border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              {st.id === "yaml" && <Code2 className="w-3 h-3 text-[var(--accent)]" />}
              {st.label}
              {st.badge !== undefined && (
                <span
                  className={`text-[10px] font-mono-code px-1 rounded ${
                    st.id === "yaml"
                      ? "bg-[var(--danger-soft)] text-[var(--danger)]"
                      : "bg-[var(--bg-3)] text-[var(--text-secondary)]"
                  }`}
                >
                  {st.badge}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {/* Sub-tab Body */}
      <div className="flex-1 min-h-0 overflow-hidden">
        {tab.activeSubTab === "params" && (
          <KeyValueEditor
            rows={tab.request.request.query}
            onChange={(query) =>
              updateTabRequest(tab.id, (r) => ({ ...r, request: { ...r.request, query } }))
            }
            keyPlaceholder="Parameter"
            valuePlaceholder="Value (supports {{var}})"
            addLabel="Add query param"
          />
        )}

        {tab.activeSubTab === "headers" && (
          <div className="h-full flex flex-col">
            <div className="flex items-center justify-between px-3 py-1 border-b border-[var(--border)] bg-[var(--bg-1)] text-[11px]">
              <span className="text-[var(--text-muted)]">
                {bulkHeaders ? "Bulk edit — prefix a line with // to disable" : "Repeated headers are preserved"}
              </span>
              <button
                onClick={() => {
                  if (!bulkHeaders) {
                    setBulkText(serializeHeadersBulk(tab.request.request.headers));
                    setBulkHeaders(true);
                  } else {
                    const parsed = parseHeadersBulk(bulkText);
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: { ...r.request, headers: parsed },
                    }));
                    setBulkHeaders(false);
                  }
                }}
                className="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
              >
                {bulkHeaders ? "Key-Value Edit" : "Bulk Edit"}
              </button>
            </div>
            <div className="flex-1 min-h-0">
              {bulkHeaders ? (
                <textarea
                  value={bulkText}
                  onChange={(e) => {
                    setBulkText(e.target.value);
                    const parsed = parseHeadersBulk(e.target.value);
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: { ...r.request, headers: parsed },
                    }));
                  }}
                  placeholder={"Accept: application/json\nX-Custom: value-1\n// Disabled-Header: ignored"}
                  className="w-full h-full p-3 bg-[var(--bg-0)] font-mono-code text-[12px] text-[var(--text-primary)] focus:outline-none resize-none"
                />
              ) : (
                <KeyValueEditor
                  rows={tab.request.request.headers}
                  onChange={(headers) =>
                    updateTabRequest(tab.id, (r) => ({ ...r, request: { ...r.request, headers } }))
                  }
                  keyPlaceholder="Header Name"
                  valuePlaceholder="Header Value"
                  keySuggestions={COMMON_HEADERS}
                  addLabel="Add header (duplicates preserved)"
                />
              )}
            </div>
          </div>
        )}

        {tab.activeSubTab === "body" && (
          <div className="h-full flex flex-col">
            <div className="flex items-center justify-between px-3 py-1.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
              <div className="flex items-center gap-1 flex-wrap">
                {(
                  [
                    "none",
                    "json",
                    "xml",
                    "text",
                    "html",
                    "javascript",
                    "form-urlencoded",
                    "multipart",
                    "graphql",
                    "binary",
                    "raw",
                  ] as RequestBody["type"][]
                ).map((bt) => (
                  <button
                    key={bt}
                    onClick={() => setBodyType(bt)}
                    className={`px-2 py-0.5 text-[11px] rounded transition-colors ${
                      tab.request.request.body.type === bt
                        ? "bg-[var(--accent-soft)] text-[var(--accent)] font-medium"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-2)]"
                    }`}
                  >
                    {bt}
                  </button>
                ))}
              </div>
              {tab.request.request.body.type === "json" && (
                <button
                  onClick={() => void handleFormatJsonBody()}
                  className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] rounded border border-[var(--border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                >
                  <Sparkles className="w-3 h-3" />
                  Format
                </button>
              )}
              {tab.request.request.body.type === "graphql" && (
                <button
                  onClick={async () => {
                    if (!isTauri()) return;
                    const q = await ipc.getGraphqlIntrospectionQuery();
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: {
                        ...r.request,
                        method: "POST",
                        body: { type: "graphql", query: q, operationName: "IntrospectionQuery" },
                      },
                    }));
                  }}
                  className="px-2 py-0.5 text-[11px] rounded border border-[var(--border)] text-[var(--accent)] hover:bg-[var(--accent-soft)]"
                >
                  Load Introspection Query
                </button>
              )}
            </div>
            <div className="flex-1 min-h-0">
              {tab.request.request.body.type === "none" && (
                <div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">
                  This request has no body. Select a body type above to attach a payload.
                </div>
              )}
              {(tab.request.request.body.type === "json" ||
                tab.request.request.body.type === "xml" ||
                tab.request.request.body.type === "text" ||
                tab.request.request.body.type === "html" ||
                tab.request.request.body.type === "javascript" ||
                tab.request.request.body.type === "raw") && (
                <CodeEditor
                  value={tab.request.request.body.content}
                  language={
                    tab.request.request.body.type === "raw"
                      ? "text"
                      : tab.request.request.body.type
                  }
                  variables={availableVars}
                  lineNumbers={settings.editorLineNumbers}
                  wordWrap={settings.editorWordWrap}
                  fontSize={settings.editorFontSize}
                  onFormat={() => void handleFormatJsonBody()}
                  onChange={(content) =>
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: {
                        ...r.request,
                        body: { ...r.request.body, content } as RequestBody,
                      },
                    }))
                  }
                />
              )}
              {tab.request.request.body.type === "graphql" && (
                <div className="h-full grid grid-cols-3 divide-x divide-[var(--border)]">
                  <div className="col-span-2 flex flex-col min-h-0">
                    <div className="px-2.5 py-1 text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] bg-[var(--bg-1)] border-b border-[var(--border)]">
                      Query / Mutation
                    </div>
                    <div className="flex-1 min-h-0">
                      <CodeEditor
                        value={tab.request.request.body.query}
                        language="text"
                        variables={availableVars}
                        onChange={(query) =>
                          updateTabRequest(tab.id, (r) => ({
                            ...r,
                            request: {
                              ...r.request,
                              body:
                                r.request.body.type === "graphql"
                                  ? { ...r.request.body, query }
                                  : { type: "graphql", query },
                            },
                          }))
                        }
                      />
                    </div>
                  </div>
                  <div className="flex flex-col min-h-0">
                    <div className="px-2.5 py-1 text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] bg-[var(--bg-1)] border-b border-[var(--border)]">
                      Variables (JSON)
                    </div>
                    <div className="flex-1 min-h-0">
                      <CodeEditor
                        value={tab.request.request.body.variables ?? "{}"}
                        language="json"
                        variables={availableVars}
                        onChange={(variables) =>
                          updateTabRequest(tab.id, (r) => ({
                            ...r,
                            request: {
                              ...r.request,
                              body:
                                r.request.body.type === "graphql"
                                  ? { ...r.request.body, variables }
                                  : { type: "graphql", query: "", variables },
                            },
                          }))
                        }
                      />
                    </div>
                  </div>
                </div>
              )}
              {(tab.request.request.body.type === "form-urlencoded" ||
                tab.request.request.body.type === "multipart") && (
                <KeyValueEditor
                  rows={tab.request.request.body.fields.map((f) => ({
                    key: f.key,
                    value: f.value,
                    enabled: f.enabled,
                  }))}
                  onChange={(rows) => {
                    const bodyType = tab.request.request.body.type as "form-urlencoded" | "multipart";
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: {
                        ...r.request,
                        body: {
                          type: bodyType,
                          fields: rows.map((row) => ({
                            key: row.key,
                            value: row.value,
                            fieldType: "text",
                            enabled: row.enabled,
                          })),
                        },
                      },
                    }));
                  }}
                  addLabel="Add form field"
                />
              )}
              {tab.request.request.body.type === "binary" && (
                <div className="p-4 flex flex-col gap-2 max-w-lg">
                  <label className="text-xs text-[var(--text-secondary)]">Local File Path</label>
                  <div className="flex items-center gap-2">
                    <input
                      value={tab.request.request.body.filePath}
                      onChange={(e) =>
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: {
                            ...r.request,
                            body: { type: "binary", filePath: e.target.value },
                          },
                        }))
                      }
                      placeholder="C:\path\to\file.bin"
                      className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    />
                    <button
                      onClick={async () => {
                        if (!isTauri()) return;
                        const selected = await openDialog({
                          multiple: false,
                          title: "Select Binary Request Body File",
                        });
                        if (typeof selected === "string") {
                          updateTabRequest(tab.id, (r) => ({
                            ...r,
                            request: {
                              ...r.request,
                              body: { type: "binary", filePath: selected },
                            },
                          }));
                        }
                      }}
                      className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs rounded border border-[var(--border)] bg-[var(--bg-1)] hover:bg-[var(--bg-2)]"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      Browse…
                    </button>
                  </div>
                </div>
              )}
            </div>
          </div>
        )}

        {tab.activeSubTab === "auth" && (
          <div className="p-4 overflow-auto h-full max-w-2xl">
            <div className="flex items-center gap-2 mb-4">
              <KeyRound className="w-4 h-4 text-[var(--accent)]" />
              <label className="text-xs font-medium text-[var(--text-secondary)]">Auth Scheme</label>
              <select
                value={auth.type}
                onChange={(e) => setAuthType(e.target.value as AuthConfig["type"])}
                className="px-2.5 py-1 text-xs rounded bg-[var(--bg-1)] border border-[var(--border-strong)]"
              >
                <option value="inherit">Inherit from collection/folder</option>
                <option value="none">No Authentication</option>
                <option value="bearer">Bearer Token</option>
                <option value="basic">Basic Auth</option>
                <option value="api-key">API Key</option>
                <option value="digest">Digest Auth (RFC 7616)</option>
                <option value="oauth2">OAuth 2.0 / PKCE</option>
                <option value="custom-header">Custom Headers</option>
                <option value="profile">Reusable Auth Profile</option>
              </select>
            </div>

            {auth.type === "inherit" && (
              <p className="text-xs text-[var(--text-muted)]">
                Inherits authentication from the parent folder or collection configuration (`collection.yaml`).
              </p>
            )}
            {auth.type === "bearer" && (
              <div className="grid gap-3">
                <Field label="Token (use {{secret_var}} to avoid plaintext in YAML)">
                  <input
                    value={auth.token}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, token: e.target.value } },
                      }))
                    }
                    className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <Field label="Prefix">
                  <input
                    value={auth.prefix}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, prefix: e.target.value } },
                      }))
                    }
                    className="w-40 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
              </div>
            )}
            {(auth.type === "basic" || auth.type === "digest") && (
              <div className="grid gap-3">
                <Field label="Username">
                  <input
                    value={auth.username}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, username: e.target.value } },
                      }))
                    }
                    className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <Field label="Password">
                  <input
                    type="password"
                    value={auth.password}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, password: e.target.value } },
                      }))
                    }
                    className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
              </div>
            )}
            {auth.type === "api-key" && (
              <div className="grid gap-3">
                <Field label="Key Name">
                  <input
                    value={auth.key}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, key: e.target.value } },
                      }))
                    }
                    className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <Field label="Value">
                  <input
                    value={auth.value}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, value: e.target.value } },
                      }))
                    }
                    className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <Field label="Add To">
                  <select
                    value={auth.addTo}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: {
                          ...r.request,
                          auth: { ...auth, addTo: e.target.value as "header" | "query" },
                        },
                      }))
                    }
                    className="px-2.5 py-1.5 text-xs rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  >
                    <option value="header">Header</option>
                    <option value="query">Query Parameter</option>
                  </select>
                </Field>
              </div>
            )}
            {auth.type === "oauth2" && (
              <div className="grid gap-3">
                <div className="grid grid-cols-2 gap-3">
                  <Field label="Grant Type">
                    <select
                      value={auth.grantType}
                      onChange={(e) =>
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: { ...r.request, auth: { ...auth, grantType: e.target.value } },
                        }))
                      }
                      className="w-full px-2 py-1.5 text-xs rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    >
                      <option value="client_credentials">Client Credentials</option>
                      <option value="authorization_code_pkce">Authorization Code + PKCE</option>
                      <option value="authorization_code">Authorization Code</option>
                    </select>
                  </Field>
                  <Field label="Scope">
                    <input
                      value={auth.scope ?? ""}
                      onChange={(e) =>
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: { ...r.request, auth: { ...auth, scope: e.target.value } },
                        }))
                      }
                      className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    />
                  </Field>
                </div>
                <Field label="Authorization URL">
                  <input
                    value={auth.authUrl ?? ""}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, authUrl: e.target.value } },
                      }))
                    }
                    className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <Field label="Token URL">
                  <input
                    value={auth.tokenUrl}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        request: { ...r.request, auth: { ...auth, tokenUrl: e.target.value } },
                      }))
                    }
                    className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                  />
                </Field>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="Client ID">
                    <input
                      value={auth.clientId}
                      onChange={(e) =>
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: { ...r.request, auth: { ...auth, clientId: e.target.value } },
                        }))
                      }
                      className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    />
                  </Field>
                  <Field label="Client Secret">
                    <input
                      type="password"
                      value={auth.clientSecret ?? ""}
                      onChange={(e) =>
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: { ...r.request, auth: { ...auth, clientSecret: e.target.value } },
                        }))
                      }
                      className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    />
                  </Field>
                </div>
                <div className="flex items-center gap-2 pt-1">
                  {auth.grantType === "authorization_code_pkce" && (
                    <button
                      onClick={async () => {
                        if (!isTauri() || !auth.authUrl) return;
                        try {
                          const pkce = await ipc.generatePkce();
                          setPkceState({ codeVerifier: pkce.codeVerifier, state: pkce.state });
                          const url = await ipc.buildOauthUrl(
                            auth.authUrl,
                            auth.clientId,
                            auth.redirectUri || "http://127.0.0.1:9876/callback",
                            auth.scope ?? null,
                            pkce,
                          );
                          await openUrl(url);
                          toast("Opened authorization URL in system browser", "info");
                        } catch (err) {
                          toast("PKCE launch failed", "error", String(err));
                        }
                      }}
                      className="px-3 py-1.5 text-xs rounded border border-[var(--accent)] text-[var(--accent)] hover:bg-[var(--accent-soft)]"
                    >
                      Start Browser PKCE Flow
                    </button>
                  )}
                  <button
                    onClick={async () => {
                      if (!isTauri() || !auth.tokenUrl) return;
                      const params: [string, string][] =
                        auth.grantType === "client_credentials"
                          ? [
                              ["grant_type", "client_credentials"],
                              ["client_id", auth.clientId],
                              ["client_secret", auth.clientSecret ?? ""],
                              ...(auth.scope ? [["scope", auth.scope] as [string, string]] : []),
                            ]
                          : [
                              ["grant_type", "authorization_code"],
                              ["code", oauthCode],
                              ["client_id", auth.clientId],
                              ["redirect_uri", auth.redirectUri || "http://127.0.0.1:9876/callback"],
                              ...(pkceState ? [["code_verifier", pkceState.codeVerifier] as [string, string]] : []),
                            ];
                      try {
                        const tok = await ipc.exchangeOauthToken(
                          auth.tokenUrl,
                          params,
                          tab.request.settings?.validateCertificates ?? true,
                        );
                        updateTabRequest(tab.id, (r) => ({
                          ...r,
                          request: {
                            ...r.request,
                            auth: {
                              ...auth,
                              accessToken: tok.accessToken,
                              refreshToken: tok.refreshToken ?? auth.refreshToken,
                              expiresAt: tok.expiresAt ?? auth.expiresAt,
                            },
                          },
                        }));
                        toast("OAuth 2.0 access token acquired", "success");
                      } catch (err) {
                        toast("OAuth token exchange failed", "error", String(err));
                      }
                    }}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
                  >
                    <Play className="w-3 h-3" />
                    Fetch Token
                  </button>
                </div>
                {pkceState && (
                  <Field label="Authorization Code (paste from callback URL)">
                    <input
                      value={oauthCode}
                      onChange={(e) => setOauthCode(e.target.value)}
                      className="w-full px-2 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                    />
                  </Field>
                )}
              </div>
            )}
            {auth.type === "profile" && (
              <Field label="Select Collection Auth Profile">
                <select
                  value={auth.name}
                  onChange={(e) =>
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      request: { ...r.request, auth: { type: "profile", name: e.target.value } },
                    }))
                  }
                  className="px-2.5 py-1.5 text-xs rounded bg-[var(--bg-1)] border border-[var(--border)]"
                >
                  {(activeCol?.authProfiles ?? []).map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.data.name}
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </div>
        )}

        {tab.activeSubTab === "scripts" && (
          <div className="h-full grid grid-cols-2 divide-x divide-[var(--border)]">
            <div className="flex flex-col min-h-0">
              <div className="px-3 py-1.5 text-[11px] font-medium text-[var(--text-secondary)] bg-[var(--bg-1)] border-b border-[var(--border)] flex justify-between">
                <span>Pre-request Script (QuickJS-NG Sandbox)</span>
                <span className="text-[10px] text-[var(--text-muted)]">2s / 32MB limit</span>
              </div>
              <div className="flex-1 min-h-0">
                <CodeEditor
                  value={tab.request.scripts?.preRequest ?? ""}
                  language="javascript"
                  onChange={(preRequest) =>
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      scripts: { ...r.scripts, preRequest },
                    }))
                  }
                />
              </div>
            </div>
            <div className="flex flex-col min-h-0">
              <div className="px-3 py-1.5 text-[11px] font-medium text-[var(--text-secondary)] bg-[var(--bg-1)] border-b border-[var(--border)] flex justify-between">
                <span>Post-response Script (pm.test / pm.expect)</span>
                <span className="text-[10px] text-[var(--text-muted)]">Zero FS/Net access</span>
              </div>
              <div className="flex-1 min-h-0">
                <CodeEditor
                  value={tab.request.scripts?.postResponse ?? ""}
                  language="javascript"
                  onChange={(postResponse) =>
                    updateTabRequest(tab.id, (r) => ({
                      ...r,
                      scripts: { ...r.scripts, postResponse },
                    }))
                  }
                />
              </div>
            </div>
          </div>
        )}

        {tab.activeSubTab === "tests" && (
          <div className="p-3 h-full overflow-auto">
            <div className="flex items-center justify-between mb-3">
              <span className="text-xs text-[var(--text-secondary)]">
                Declarative YAML Assertions (stored directly in the request file)
              </span>
              <button
                onClick={() => {
                  const next: TestAssertion = {
                    name: "Status is 200",
                    type: "status",
                    expected: 200,
                    enabled: true,
                  };
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    tests: [...(r.tests ?? []), next],
                  }));
                }}
                className="inline-flex items-center gap-1 px-2.5 py-1 text-xs rounded border border-[var(--border)] text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
              >
                <Plus className="w-3.5 h-3.5" />
                Add Assertion
              </button>
            </div>
            <div className="flex flex-col gap-2">
              {(tab.request.tests ?? []).map((t, i) => (
                <div
                  key={i}
                  className="grid grid-cols-12 gap-2 items-center p-2 rounded border border-[var(--border)] bg-[var(--bg-1)]"
                >
                  <input
                    type="checkbox"
                    checked={t.enabled}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).map((x, j) =>
                          j === i ? { ...x, enabled: e.target.checked } : x,
                        ),
                      }))
                    }
                    className="col-span-1 accent-[var(--accent)]"
                  />
                  <input
                    value={t.name}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).map((x, j) =>
                          j === i ? { ...x, name: e.target.value } : x,
                        ),
                      }))
                    }
                    className="col-span-3 px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
                  />
                  <select
                    value={t.type}
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).map((x, j) =>
                          j === i
                            ? { ...x, type: e.target.value as TestAssertion["type"] }
                            : x,
                        ),
                      }))
                    }
                    className="col-span-2 px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
                  >
                    <option value="status">status</option>
                    <option value="json-path">json-path</option>
                    <option value="header">header</option>
                    <option value="body-contains">body-contains</option>
                    <option value="body-equals">body-equals</option>
                    <option value="response-time-lt">response-time-lt</option>
                  </select>
                  <input
                    value={t.target ?? ""}
                    placeholder="target ($.id / header)"
                    onChange={(e) =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).map((x, j) =>
                          j === i ? { ...x, target: e.target.value } : x,
                        ),
                      }))
                    }
                    className="col-span-3 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
                  />
                  <input
                    value={String(t.expected ?? "")}
                    placeholder="expected"
                    onChange={(e) => {
                      const raw = e.target.value;
                      const parsed =
                        t.type === "status" || t.type === "response-time-lt"
                          ? Number(raw) || 0
                          : raw;
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).map((x, j) =>
                          j === i ? { ...x, expected: parsed } : x,
                        ),
                      }));
                    }}
                    className="col-span-2 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
                  />
                  <button
                    onClick={() =>
                      updateTabRequest(tab.id, (r) => ({
                        ...r,
                        tests: (r.tests ?? []).filter((_, j) => j !== i),
                      }))
                    }
                    className="col-span-1 flex justify-center text-[var(--text-muted)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab.activeSubTab === "settings" && (
          <div className="p-4 h-full overflow-auto max-w-xl grid gap-3">
            <Field label="Request Timeout (ms)">
              <input
                type="number"
                value={tab.request.settings?.timeoutMs ?? 30000}
                onChange={(e) =>
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    settings: {
                      timeoutMs: Number(e.target.value) || 30000,
                      followRedirects: r.settings?.followRedirects ?? true,
                      validateCertificates: r.settings?.validateCertificates ?? true,
                      maxRedirects: r.settings?.maxRedirects ?? 10,
                      ...r.settings,
                    },
                  }))
                }
                className="w-40 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
              />
            </Field>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={tab.request.settings?.followRedirects ?? true}
                onChange={(e) =>
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    settings: {
                      timeoutMs: 30000,
                      validateCertificates: true,
                      maxRedirects: 10,
                      ...r.settings,
                      followRedirects: e.target.checked,
                    },
                  }))
                }
                className="accent-[var(--accent)]"
              />
              Follow HTTP redirects automatically
            </label>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={tab.request.settings?.validateCertificates ?? true}
                onChange={(e) =>
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    settings: {
                      timeoutMs: 30000,
                      followRedirects: true,
                      maxRedirects: 10,
                      ...r.settings,
                      validateCertificates: e.target.checked,
                    },
                  }))
                }
                className="accent-[var(--accent)]"
              />
              Verify TLS / SSL certificates (recommended)
            </label>
            <Field label="Custom CA Certificate Path (PEM/DER)">
              <input
                value={tab.request.settings?.caCertPath ?? ""}
                onChange={(e) =>
                  updateTabRequest(tab.id, (r) => ({
                    ...r,
                    settings: {
                      timeoutMs: 30000,
                      followRedirects: true,
                      validateCertificates: true,
                      maxRedirects: 10,
                      ...r.settings,
                      caCertPath: e.target.value || null,
                    },
                  }))
                }
                placeholder="Optional path to internal CA bundle"
                className="w-full px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
              />
            </Field>
          </div>
        )}

        {tab.activeSubTab === "yaml" && (
          <div className="h-full flex flex-col">
            <div className="flex items-center justify-between px-3 py-1.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
              <div className="flex items-center gap-2 text-[11.5px]">
                <span className="font-mono-code text-[var(--text-secondary)]">
                  {tab.relativePath ?? "unsaved-request.yaml"}
                </span>
                {yamlDiags.length === 0 ? (
                  <span className="inline-flex items-center gap-1 text-[var(--success)]">
                    <CheckCircle2 className="w-3 h-3" /> Valid YAML v1
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1 text-[var(--warning)]">
                    <AlertTriangle className="w-3 h-3" /> {yamlDiags.length} diagnostic(s)
                  </span>
                )}
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  onClick={() => void handleFormatYaml()}
                  className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] rounded border border-[var(--border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                >
                  <Sparkles className="w-3 h-3" />
                  Format (Preserve Comments)
                </button>
                <button
                  onClick={() => void saveActiveTab(true)}
                  className="px-2 py-0.5 text-[11px] rounded bg-[var(--accent)] text-[var(--accent-text)] font-medium"
                >
                  Apply & Save YAML
                </button>
              </div>
            </div>
            <div className="flex-1 min-h-0">
              <CodeEditor
                value={tab.rawYaml}
                language="yaml"
                diagnostics={yamlDiags}
                variables={availableVars}
                lineNumbers={settings.editorLineNumbers}
                wordWrap={settings.editorWordWrap}
                fontSize={settings.editorFontSize}
                onFormat={() => void handleFormatYaml()}
                onChange={(rawYaml) => updateTabRawYaml(tab.id, rawYaml)}
              />
            </div>
            {yamlDiags.length > 0 && (
              <div className="max-h-28 overflow-auto border-t border-[var(--border)] bg-[var(--bg-1)] px-3 py-1.5 text-[11px] font-mono-code">
                {yamlDiags.map((d, i) => (
                  <div
                    key={i}
                    className={
                      d.severity === "error" ? "text-[var(--danger)]" : "text-[var(--warning)]"
                    }
                  >
                    [{d.severity.toUpperCase()}] {d.line ? `L${d.line}:${d.column ?? 1}` : ""} {d.code}: {d.message}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
};

const Field: React.FC<{ label: string; children: React.ReactNode }> = ({ label, children }) => (
  <div className="flex flex-col gap-1">
    <span className="text-[11px] text-[var(--text-secondary)]">{label}</span>
    {children}
  </div>
);

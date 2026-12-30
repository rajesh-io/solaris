import React, { useMemo, useState } from "react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Download,
  Loader2,
  ShieldAlert,
  Sparkles,
  XCircle,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import { CodeEditor, type EditorLanguage } from "@/components/CodeEditor";
import { formatBytes, type OpenTab } from "@/types/solaris";

interface ResponsePaneProps {
  tab: OpenTab;
}

export const ResponsePane: React.FC<ResponsePaneProps> = ({ tab }) => {
  const { updateTabMeta, settings, toast } = useAppStore();
  const [prettyMode, setPrettyMode] = useState<"formatted" | "minified">("formatted");

  const resp = tab.response;

  const detectedLang = useMemo<EditorLanguage>(() => {
    const ct = (resp?.contentType ?? "").toLowerCase();
    if (ct.includes("json")) return "json";
    if (ct.includes("xml") || ct.includes("svg")) return "xml";
    if (ct.includes("html")) return "html";
    if (ct.includes("javascript")) return "javascript";
    if (resp?.bodyText?.trimStart().startsWith("{") || resp?.bodyText?.trimStart().startsWith("[")) {
      return "json";
    }
    return "text";
  }, [resp?.contentType, resp?.bodyText]);

  const formattedBody = useMemo(() => {
    if (!resp?.bodyText) return "";
    if (detectedLang === "json") {
      try {
        const parsed = JSON.parse(resp.bodyText);
        return prettyMode === "formatted"
          ? JSON.stringify(parsed, null, 2)
          : JSON.stringify(parsed);
      } catch {
        return resp.bodyText;
      }
    }
    return resp.bodyText;
  }, [resp?.bodyText, detectedLang, prettyMode]);

  const handleCopy = async () => {
    const text = formattedBody || resp?.bodyText || "";
    try {
      await navigator.clipboard.writeText(text);
      toast("Response copied to clipboard", "success");
    } catch {
      toast("Could not copy response", "error");
    }
  };

  const handleSaveResponse = async () => {
    if (!resp?.bodyText || !isTauri()) return;
    const ext = detectedLang === "json" ? "json" : detectedLang === "xml" ? "xml" : "txt";
    const path = await saveDialog({
      defaultPath: `response.${ext}`,
      filters: [{ name: "Response", extensions: [ext, "*"] }],
    });
    if (path) {
      await ipc.saveTextFile(path, formattedBody || resp.bodyText);
      toast("Response saved to disk", "success");
    }
  };

  if (tab.sending) {
    return (
      <div className="h-full flex flex-col items-center justify-center bg-[var(--bg-0)] gap-2 text-[var(--text-secondary)]">
        <Loader2 className="w-5 h-5 animate-spin text-[var(--accent)]" />
        <span className="text-xs">Executing request in Rust engine...</span>
      </div>
    );
  }

  if (tab.error) {
    return (
      <div className="h-full flex items-center justify-center bg-[var(--bg-0)] p-6">
        <div className="max-w-lg w-full border border-[var(--danger)]/40 bg-[var(--danger-soft)] rounded-md p-4">
          <div className="flex items-center gap-2 text-[var(--danger)] font-semibold text-xs mb-1.5">
            <XCircle className="w-4 h-4" />
            Request Failed
          </div>
          <pre className="text-xs font-mono-code text-[var(--text-primary)] whitespace-pre-wrap break-words">
            {tab.error}
          </pre>
        </div>
      </div>
    );
  }

  if (!resp) {
    return (
      <div className="h-full flex flex-col items-center justify-center bg-[var(--bg-0)] text-center px-6">
        <div className="w-10 h-10 rounded-full border border-[var(--border-strong)] bg-[var(--bg-1)] flex items-center justify-center mb-3">
          <Sparkles className="w-4 h-4 text-[var(--accent)]" />
        </div>
        <div className="text-xs font-medium text-[var(--text-secondary)] mb-1">
          Ready to send
        </div>
        <div className="text-[11px] text-[var(--text-muted)]">
          Press <kbd className="font-mono-code px-1 py-0.5 rounded border border-[var(--border)]">Ctrl+Enter</kbd> to execute via Rust reqwest/rustls.
        </div>
      </div>
    );
  }

  const statusColor =
    resp.status >= 200 && resp.status < 300
      ? "var(--success)"
      : resp.status >= 300 && resp.status < 400
        ? "var(--info)"
        : resp.status >= 400 && resp.status < 500
          ? "var(--warning)"
          : "var(--danger)";

  const passedTests = resp.testResults.filter((t) => t.passed).length;

  const respTabs: { id: OpenTab["activeRespTab"]; label: string; badge?: string }[] = [
    { id: "pretty", label: "Pretty" },
    { id: "raw", label: "Raw" },
    { id: "preview", label: "Preview" },
    { id: "headers", label: "Headers", badge: String(resp.headers.length) },
    { id: "cookies", label: "Cookies", badge: resp.cookies.length ? String(resp.cookies.length) : undefined },
    {
      id: "tests",
      label: "Tests",
      badge: resp.testResults.length ? `${passedTests}/${resp.testResults.length}` : undefined,
    },
    { id: "timing", label: "Timing" },
    { id: "request", label: "Request" },
  ];

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)] min-h-0">
      {/* Status Strip */}
      <div className="flex items-center justify-between px-3 py-1.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <div className="flex items-center gap-3 text-[12px]">
          <span className="font-mono-code font-bold" style={{ color: statusColor }}>
            {resp.status} {resp.statusText}
          </span>
          <span className="text-[var(--text-secondary)] font-mono-code text-[11.5px]">
            {resp.timing.totalMs} ms
          </span>
          <span className="text-[var(--text-secondary)] font-mono-code text-[11.5px]">
            {formatBytes(resp.sizeBytes)}
          </span>
          {resp.truncated && (
            <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--warning-soft)] text-[var(--warning)]">
              Truncated
            </span>
          )}
          {resp.redirects.length > 0 && (
            <span className="text-[10.5px] text-[var(--text-muted)]">
              {resp.redirects.length} redirect(s)
            </span>
          )}
        </div>
        <div className="flex items-center gap-1">
          {detectedLang === "json" && tab.activeRespTab === "pretty" && (
            <button
              onClick={() => setPrettyMode((m) => (m === "formatted" ? "minified" : "formatted"))}
              className="px-2 py-0.5 text-[11px] rounded border border-[var(--border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              {prettyMode === "formatted" ? "Minify" : "Format"}
            </button>
          )}
          <button
            onClick={() => void handleCopy()}
            title="Copy Response"
            className="p-1 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            <Copy className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => void handleSaveResponse()}
            title="Save Response to File"
            className="p-1 rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
          >
            <Download className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Warnings */}
      {resp.tlsWarning && (
        <div className="flex items-center gap-2 px-3 py-1 bg-[var(--warning-soft)] text-[var(--warning)] text-[11px] border-b border-[var(--border)]">
          <ShieldAlert className="w-3.5 h-3.5 shrink-0" />
          <span>{resp.tlsWarning}</span>
        </div>
      )}
      {resp.resolvedRequest.missingVariables.length > 0 && (
        <div className="flex items-center gap-2 px-3 py-1 bg-[var(--warning-soft)] text-[var(--warning)] text-[11px] border-b border-[var(--border)]">
          <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
          <span>
            Unresolved variable(s): {resp.resolvedRequest.missingVariables.join(", ")}
          </span>
        </div>
      )}

      {/* Response Tabs */}
      <div className="flex items-center gap-0.5 px-2 border-b border-[var(--border)] bg-[var(--bg-1)] overflow-x-auto">
        {respTabs.map((rt) => (
          <button
            key={rt.id}
            onClick={() => updateTabMeta(tab.id, { activeRespTab: rt.id })}
            className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 text-[11.5px] border-b-2 transition-colors whitespace-nowrap ${
              tab.activeRespTab === rt.id
                ? "border-[var(--accent)] text-[var(--text-primary)] font-medium"
                : "border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            {rt.label}
            {rt.badge && (
              <span className="text-[10px] font-mono-code px-1 rounded bg-[var(--bg-3)] text-[var(--text-secondary)]">
                {rt.badge}
              </span>
            )}
          </button>
        ))}
      </div>

      {/* Body */}
      <div className="flex-1 min-h-0 overflow-hidden">
        {tab.activeRespTab === "pretty" && (
          resp.isBinary ? (
            <div className="p-6 text-xs text-[var(--text-secondary)]">
              Binary response ({formatBytes(resp.sizeBytes)}, {resp.contentType ?? "application/octet-stream"}).
              Switch to <strong>Preview</strong> to view images or use the Download button above.
            </div>
          ) : (
            <CodeEditor
              value={formattedBody}
              language={detectedLang}
              readOnly
              lineNumbers={settings.editorLineNumbers}
              wordWrap={settings.editorWordWrap}
              fontSize={settings.editorFontSize}
            />
          )
        )}

        {tab.activeRespTab === "raw" && (
          <CodeEditor
            value={resp.bodyText ?? `[Binary: ${resp.sizeBytes} bytes]`}
            language="text"
            readOnly
            lineNumbers={settings.editorLineNumbers}
            wordWrap={false}
            fontSize={settings.editorFontSize}
          />
        )}

        {tab.activeRespTab === "preview" && (
          <div className="h-full w-full overflow-auto bg-[var(--bg-0)]">
            {(resp.contentType ?? "").toLowerCase().includes("html") && resp.bodyText ? (
              <iframe
                title="Sandboxed HTML Response Preview"
                sandbox=""
                srcDoc={resp.bodyText}
                className="w-full h-full border-0 bg-white"
              />
            ) : (resp.contentType ?? "").toLowerCase().startsWith("image/") && resp.bodyBase64 ? (
              <div className="h-full flex items-center justify-center p-4">
                <img
                  src={`data:${resp.contentType};base64,${resp.bodyBase64}`}
                  alt="Response preview"
                  className="max-w-full max-h-full object-contain border border-[var(--border)] rounded"
                />
              </div>
            ) : (
              <div className="p-4 text-xs text-[var(--text-muted)]">
                Preview is available for HTML (sandboxed, scripts disabled) and image responses.
              </div>
            )}
          </div>
        )}

        {tab.activeRespTab === "headers" && (
          <div className="h-full overflow-auto">
            <table className="w-full text-xs border-collapse">
              <thead className="bg-[var(--bg-1)] sticky top-0 border-b border-[var(--border)] text-[10.5px] uppercase text-[var(--text-muted)]">
                <tr>
                  <th className="py-1.5 px-3 text-left font-medium w-[32%]">Header</th>
                  <th className="py-1.5 px-3 text-left font-medium">Value</th>
                </tr>
              </thead>
              <tbody>
                {resp.headers.map((h, i) => (
                  <tr key={i} className="border-b border-[var(--border)]">
                    <td className="py-1.5 px-3 font-mono-code text-[var(--info)]">{h.key}</td>
                    <td className="py-1.5 px-3 font-mono-code text-[var(--text-primary)] break-all select-text">
                      {h.value}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {tab.activeRespTab === "cookies" && (
          <div className="h-full overflow-auto">
            {resp.cookies.length === 0 ? (
              <div className="p-6 text-xs text-[var(--text-muted)]">No Set-Cookie headers returned.</div>
            ) : (
              <table className="w-full text-xs border-collapse">
                <thead className="bg-[var(--bg-1)] border-b border-[var(--border)] text-[10.5px] uppercase text-[var(--text-muted)]">
                  <tr>
                    <th className="py-1.5 px-3 text-left">Name</th>
                    <th className="py-1.5 px-3 text-left">Value</th>
                    <th className="py-1.5 px-3 text-left">Domain</th>
                    <th className="py-1.5 px-3 text-left">Flags</th>
                  </tr>
                </thead>
                <tbody>
                  {resp.cookies.map((c, i) => (
                    <tr key={i} className="border-b border-[var(--border)]">
                      <td className="py-1.5 px-3 font-mono-code text-[var(--accent)]">{c.name}</td>
                      <td className="py-1.5 px-3 font-mono-code break-all select-text">{c.value}</td>
                      <td className="py-1.5 px-3 text-[var(--text-secondary)]">{c.domain}</td>
                      <td className="py-1.5 px-3 text-[11px] text-[var(--text-muted)]">
                        {[c.httpOnly && "HttpOnly", c.secure && "Secure", c.sameSite]
                          .filter(Boolean)
                          .join(" · ")}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        )}

        {tab.activeRespTab === "tests" && (
          <div className="h-full overflow-auto p-3 flex flex-col gap-3">
            {resp.testResults.length === 0 ? (
              <div className="text-xs text-[var(--text-muted)]">
                No tests executed. Add declarative YAML assertions or `pm.test(...)` in the Scripts tab.
              </div>
            ) : (
              <div className="flex flex-col gap-1.5">
                {resp.testResults.map((tr, i) => (
                  <div
                    key={i}
                    className={`flex items-start gap-2 px-3 py-2 rounded border text-xs ${
                      tr.passed
                        ? "border-[var(--success)]/30 bg-[var(--success-soft)]"
                        : "border-[var(--danger)]/30 bg-[var(--danger-soft)]"
                    }`}
                  >
                    {tr.passed ? (
                      <CheckCircle2 className="w-4 h-4 text-[var(--success)] shrink-0 mt-0.5" />
                    ) : (
                      <XCircle className="w-4 h-4 text-[var(--danger)] shrink-0 mt-0.5" />
                    )}
                    <div className="flex-1 min-w-0">
                      <div className="font-medium text-[var(--text-primary)]">{tr.name}</div>
                      {tr.message && (
                        <div className="text-[11px] font-mono-code text-[var(--text-secondary)] mt-0.5">
                          {tr.message}
                        </div>
                      )}
                    </div>
                    <span className="text-[10.5px] font-mono-code text-[var(--text-muted)]">
                      {tr.durationMs}ms
                    </span>
                  </div>
                ))}
              </div>
            )}
            {resp.consoleLogs.length > 0 && (
              <div>
                <div className="text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                  Script Console Output
                </div>
                <div className="rounded border border-[var(--border)] bg-[var(--bg-1)] p-2 font-mono-code text-[11.5px] flex flex-col gap-1">
                  {resp.consoleLogs.map((l, i) => (
                    <div
                      key={i}
                      className={
                        l.level === "error"
                          ? "text-[var(--danger)]"
                          : l.level === "warn"
                            ? "text-[var(--warning)]"
                            : "text-[var(--text-secondary)]"
                      }
                    >
                      [{l.level}] {l.message}
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {tab.activeRespTab === "timing" && (
          <div className="p-4 max-w-lg flex flex-col gap-3">
            <div className="text-xs font-medium text-[var(--text-primary)]">
              Response Timing Breakdown ({resp.timing.totalMs} ms total)
            </div>
            <TimingBar label="Waiting (TTFB)" ms={resp.timing.ttfbMs} total={resp.timing.totalMs} color="var(--accent)" />
            <TimingBar label="Content Download" ms={resp.timing.downloadMs} total={resp.timing.totalMs} color="var(--info)" />
            {resp.redirects.length > 0 && (
              <div className="mt-2">
                <div className="text-[11px] uppercase tracking-wider text-[var(--text-muted)] mb-1">
                  Redirect Chain
                </div>
                {resp.redirects.map((r, i) => (
                  <div key={i} className="text-[11.5px] font-mono-code text-[var(--text-secondary)] py-0.5">
                    {r.status} {r.url} → {r.location}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab.activeRespTab === "request" && (
          <div className="p-4 overflow-auto h-full flex flex-col gap-3 select-text">
            <div className="text-[11px] text-[var(--text-muted)]">
              Redacted preview of the resolved request transmitted by Rust (secrets masked).
            </div>
            <div className="font-mono-code text-xs px-2.5 py-2 rounded bg-[var(--bg-1)] border border-[var(--border)] break-all">
              <strong className="text-[var(--accent)]">{resp.resolvedRequest.method}</strong>{" "}
              {resp.resolvedRequest.url}
            </div>
            <div>
              <div className="text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] mb-1">
                Sent Headers
              </div>
              {resp.resolvedRequest.headers.map((h, i) => (
                <div key={i} className="text-xs font-mono-code text-[var(--text-secondary)] py-0.5">
                  <span className="text-[var(--info)]">{h.key}:</span> {h.value}
                </div>
              ))}
            </div>
            {resp.resolvedRequest.bodyPreview && (
              <div>
                <div className="text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] mb-1">
                  Sent Body
                </div>
                <pre className="text-xs font-mono-code bg-[var(--bg-1)] border border-[var(--border)] rounded p-2.5 overflow-auto max-h-48">
                  {resp.resolvedRequest.bodyPreview}
                </pre>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
};

const TimingBar: React.FC<{ label: string; ms: number; total: number; color: string }> = ({
  label,
  ms,
  total,
  color,
}) => {
  const pct = total > 0 ? Math.max(2, Math.min(100, (ms / total) * 100)) : 0;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex justify-between text-xs">
        <span className="text-[var(--text-secondary)]">{label}</span>
        <span className="font-mono-code text-[var(--text-primary)]">{ms} ms</span>
      </div>
      <div className="h-2 rounded bg-[var(--bg-2)] overflow-hidden">
        <div className="h-full rounded" style={{ width: `${pct}%`, background: color }} />
      </div>
    </div>
  );
};

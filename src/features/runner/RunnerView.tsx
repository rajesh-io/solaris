import React, { useState } from "react";
import { CheckCircle2, Loader2, Play, XCircle } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import { formatBytes, methodColor, type CollectionRunReport } from "@/types/solaris";

export const RunnerView: React.FC = () => {
  const { collections, activeCollectionRoot, activeEnvironment, toast } = useAppStore();
  const col = collections.find((c) => c.rootPath === activeCollectionRoot) ?? collections[0];
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<CollectionRunReport | null>(null);

  const handleRun = async () => {
    if (!col || !isTauri()) return;
    setRunning(true);
    try {
      const rep = await ipc.runCollection(col.rootPath, activeEnvironment);
      setReport(rep);
    } catch (err) {
      toast("Collection run failed", "error", String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)]">
      <div className="flex items-center justify-between px-4 py-2.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <div>
          <h2 className="text-sm font-semibold">Collection Runner</h2>
          <p className="text-[11px] text-[var(--text-muted)]">
            Execute all YAML requests sequentially with declarative assertions & QuickJS-NG scripts.
          </p>
        </div>
        <button
          disabled={!col || running}
          onClick={() => void handleRun()}
          className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold rounded bg-[var(--accent)] text-[var(--accent-text)] disabled:opacity-40"
        >
          {running ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Play className="w-3.5 h-3.5" />}
          {running ? "Running..." : `Run "${col?.config.info.name ?? "Collection"}"`}
        </button>
      </div>

      <div className="flex-1 overflow-auto p-4">
        {!report ? (
          <div className="text-xs text-[var(--text-muted)]">
            {col
              ? `${col.requests.length} request(s) ready in "${col.config.info.name}" (Environment: ${activeEnvironment ?? "None"}).`
              : "Open a collection first."}
          </div>
        ) : (
          <div className="flex flex-col gap-3 max-w-4xl">
            <div className="flex items-center gap-5 px-4 py-3 rounded border border-[var(--border)] bg-[var(--bg-1)] text-xs">
              <span>Total: <strong>{report.totalRequests}</strong></span>
              <span className="text-[var(--success)]">Passed: <strong>{report.passedRequests}</strong></span>
              <span className="text-[var(--danger)]">Failed: <strong>{report.failedRequests}</strong></span>
              <span>Tests: <strong>{report.passedTests}/{report.totalTests}</strong></span>
              <span className="font-mono-code text-[var(--text-muted)]">{report.totalDurationMs} ms</span>
            </div>
            {report.items.map((item, i) => (
              <div
                key={i}
                className="flex items-center gap-3 px-3 py-2 rounded border border-[var(--border)] bg-[var(--bg-1)] text-xs"
              >
                {item.passed ? (
                  <CheckCircle2 className="w-4 h-4 text-[var(--success)] shrink-0" />
                ) : (
                  <XCircle className="w-4 h-4 text-[var(--danger)] shrink-0" />
                )}
                <span className="font-mono-code font-bold w-14" style={{ color: methodColor(item.method) }}>
                  {item.method}
                </span>
                <span className="font-medium flex-1 truncate">{item.requestName}</span>
                <span className="font-mono-code text-[var(--text-secondary)]">{item.status ?? "ERR"}</span>
                <span className="font-mono-code text-[var(--text-muted)]">{item.durationMs}ms</span>
                <span className="font-mono-code text-[var(--text-muted)]">{formatBytes(item.sizeBytes)}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};

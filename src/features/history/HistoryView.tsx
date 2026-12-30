import React, { useState } from "react";
import { Clock, RotateCcw, Search, Trash2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import { formatBytes, methodColor } from "@/types/solaris";

export const HistoryView: React.FC = () => {
  const { history, refreshHistory, openHistoryEntryInTab, toast } = useAppStore();
  const [search, setSearch] = useState("");
  const [method, setMethod] = useState("ALL");

  const runSearch = (s: string, m: string) => {
    setSearch(s);
    setMethod(m);
    void refreshHistory(s, m);
  };

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)]">
      <div className="flex items-center justify-between px-4 py-2.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <div className="flex items-center gap-2">
          <Clock className="w-4 h-4 text-[var(--accent)]" />
          <h2 className="text-sm font-semibold">Local Request History</h2>
          <span className="text-[11px] text-[var(--text-muted)] font-mono-code">({history.length})</span>
        </div>
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1.5 px-2 py-1 rounded bg-[var(--bg-0)] border border-[var(--border)]">
            <Search className="w-3.5 h-3.5 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => runSearch(e.target.value, method)}
              placeholder="Search URL..."
              className="bg-transparent text-xs focus:outline-none w-48"
            />
          </div>
          <select
            value={method}
            onChange={(e) => runSearch(search, e.target.value)}
            className="px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
          >
            {["ALL", "GET", "POST", "PUT", "PATCH", "DELETE"].map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
          <button
            onClick={async () => {
              if (!isTauri() || !window.confirm("Clear all local request history?")) return;
              await ipc.clearHistory();
              await refreshHistory();
              toast("History cleared", "info");
            }}
            className="inline-flex items-center gap-1 px-2.5 py-1 text-xs rounded border border-[var(--border)] text-[var(--danger)] hover:bg-[var(--danger-soft)]"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-auto">
        {history.length === 0 ? (
          <div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">
            No history entries yet. Send an API request to record it locally in SQLite.
          </div>
        ) : (
          <table className="w-full text-xs border-collapse">
            <thead className="sticky top-0 bg-[var(--bg-1)] border-b border-[var(--border)] text-[10.5px] uppercase text-[var(--text-muted)]">
              <tr>
                <th className="py-2 px-3 text-left w-20">Method</th>
                <th className="py-2 px-3 text-left">URL</th>
                <th className="py-2 px-3 text-left w-24">Status</th>
                <th className="py-2 px-3 text-right w-20">Time</th>
                <th className="py-2 px-3 text-right w-20">Size</th>
                <th className="py-2 px-3 text-right w-40">Timestamp</th>
                <th className="py-2 px-3 w-20"></th>
              </tr>
            </thead>
            <tbody>
              {history.map((h) => (
                <tr
                  key={h.id}
                  onClick={() => openHistoryEntryInTab(h)}
                  className="border-b border-[var(--border)] hover:bg-[var(--bg-2)] cursor-pointer"
                >
                  <td className="py-2 px-3 font-mono-code font-bold" style={{ color: methodColor(h.method) }}>
                    {h.method}
                  </td>
                  <td className="py-2 px-3 font-mono-code text-[var(--text-primary)] truncate max-w-md">
                    {h.url}
                  </td>
                  <td className="py-2 px-3 font-mono-code">
                    {h.status ? (
                      <span
                        style={{
                          color:
                            h.status < 300
                              ? "var(--success)"
                              : h.status < 400
                                ? "var(--info)"
                                : "var(--danger)",
                        }}
                      >
                        {h.status}
                      </span>
                    ) : (
                      <span className="text-[var(--danger)]">ERR</span>
                    )}
                  </td>
                  <td className="py-2 px-3 text-right font-mono-code text-[var(--text-secondary)]">
                    {h.durationMs}ms
                  </td>
                  <td className="py-2 px-3 text-right font-mono-code text-[var(--text-secondary)]">
                    {formatBytes(h.sizeBytes)}
                  </td>
                  <td className="py-2 px-3 text-right text-[var(--text-muted)]">
                    {new Date(h.timestamp * 1000).toLocaleString()}
                  </td>
                  <td className="py-2 px-3 text-right">
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        openHistoryEntryInTab(h);
                      }}
                      title="Re-open in tab"
                      className="p-1 text-[var(--text-muted)] hover:text-[var(--accent)]"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};

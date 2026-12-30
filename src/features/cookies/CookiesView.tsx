import React, { useState } from "react";
import { Cookie, Trash2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";

export const CookiesView: React.FC = () => {
  const { cookies, refreshCookies, toast } = useAppStore();
  const [domain, setDomain] = useState("");

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)]">
      <div className="flex items-center justify-between px-4 py-2.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <div className="flex items-center gap-2">
          <Cookie className="w-4 h-4 text-[var(--accent)]" />
          <h2 className="text-sm font-semibold">Cookie Manager</h2>
        </div>
        <div className="flex items-center gap-2">
          <input
            value={domain}
            onChange={(e) => {
              setDomain(e.target.value);
              void refreshCookies(e.target.value);
            }}
            placeholder="Filter by domain..."
            className="px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
          />
          <button
            onClick={async () => {
              if (!isTauri() || !window.confirm("Delete all stored cookies?")) return;
              await ipc.clearCookies();
              await refreshCookies();
              toast("Cookies cleared", "info");
            }}
            className="inline-flex items-center gap-1 px-2.5 py-1 text-xs rounded border border-[var(--border)] text-[var(--danger)]"
          >
            <Trash2 className="w-3.5 h-3.5" /> Clear All
          </button>
        </div>
      </div>
      <div className="flex-1 overflow-auto">
        {cookies.length === 0 ? (
          <div className="p-8 text-center text-xs text-[var(--text-muted)]">
            No cookies stored locally in SQLite yet.
          </div>
        ) : (
          <table className="w-full text-xs border-collapse">
            <thead className="bg-[var(--bg-1)] border-b border-[var(--border)] text-[10.5px] uppercase text-[var(--text-muted)]">
              <tr>
                <th className="py-2 px-3 text-left">Domain</th>
                <th className="py-2 px-3 text-left">Name</th>
                <th className="py-2 px-3 text-left">Value</th>
                <th className="py-2 px-3 text-left">Path</th>
                <th className="py-2 px-3 w-12"></th>
              </tr>
            </thead>
            <tbody>
              {cookies.map((c) => (
                <tr key={c.id} className="border-b border-[var(--border)]">
                  <td className="py-1.5 px-3 text-[var(--text-secondary)]">{c.domain}</td>
                  <td className="py-1.5 px-3 font-mono-code text-[var(--accent)]">{c.name}</td>
                  <td className="py-1.5 px-3 font-mono-code break-all max-w-md">{c.value}</td>
                  <td className="py-1.5 px-3 font-mono-code text-[var(--text-muted)]">{c.path}</td>
                  <td className="py-1.5 px-3 text-right">
                    <button
                      onClick={async () => {
                        if (!isTauri()) return;
                        await ipc.deleteCookie(c.id);
                        await refreshCookies(domain);
                      }}
                      className="text-[var(--text-muted)] hover:text-[var(--danger)]"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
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

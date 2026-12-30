import React, { useState } from "react";
import { KeyRound, Plus, Save } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";

export const AuthProfilesView: React.FC = () => {
  const { collections, activeCollectionRoot, refreshCollection, toast } = useAppStore();
  const col = collections.find((c) => c.rootPath === activeCollectionRoot) ?? collections[0];
  const [name, setName] = useState("");
  const [tokenVar, setTokenVar] = useState("{{api_token}}");

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!col || !name.trim() || !isTauri()) return;
    try {
      await ipc.saveAuthProfile(
        col.rootPath,
        name.trim(),
        {
          formatVersion: "1",
          name: name.trim(),
          description: "Reusable Bearer token profile",
          auth: { type: "bearer", token: tokenVar, prefix: "Bearer" },
        },
        null,
      );
      await refreshCollection(col.rootPath);
      setName("");
      toast(`Created auth profile "${name.trim()}"`, "success");
    } catch (err) {
      toast("Failed to save auth profile", "error", String(err));
    }
  };

  return (
    <div className="h-full overflow-auto p-6 bg-[var(--bg-0)]">
      <div className="max-w-2xl flex flex-col gap-5">
        <div>
          <h2 className="text-base font-semibold flex items-center gap-2">
            <KeyRound className="w-4 h-4 text-[var(--accent)]" />
            Reusable Authentication Profiles
          </h2>
          <p className="text-xs text-[var(--text-secondary)] mt-0.5">
            Stored under <code className="font-mono-code">auth/*.yaml</code> inside your collection. Reference them from any request with <code className="font-mono-code">type: profile</code>.
          </p>
        </div>

        <form onSubmit={(e) => void handleCreate(e)} className="border border-[var(--border)] rounded-md bg-[var(--bg-1)] p-4 grid gap-3">
          <div className="text-xs font-semibold flex items-center gap-1.5">
            <Plus className="w-3.5 h-3.5 text-[var(--accent)]" /> New Bearer Profile
          </div>
          <div className="grid grid-cols-2 gap-2">
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Profile name (e.g. Service Account)"
              className="px-2.5 py-1.5 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
            />
            <input
              value={tokenVar}
              onChange={(e) => setTokenVar(e.target.value)}
              placeholder="{{api_token}}"
              className="px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
            />
          </div>
          <button
            type="submit"
            disabled={!col}
            className="w-fit inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] disabled:opacity-40"
          >
            <Save className="w-3.5 h-3.5" /> Save Profile YAML
          </button>
        </form>

        <div className="flex flex-col gap-2">
          {(col?.authProfiles ?? []).length === 0 ? (
            <div className="text-xs text-[var(--text-muted)]">No auth profiles defined in this collection yet.</div>
          ) : (
            col?.authProfiles.map((p) => (
              <div key={p.id} className="p-3 rounded border border-[var(--border)] bg-[var(--bg-1)] text-xs">
                <div className="font-semibold">{p.data.name}</div>
                <div className="text-[11px] font-mono-code text-[var(--text-muted)] mt-0.5">
                  auth/{p.id}.yaml · type: {p.data.auth.type}
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};

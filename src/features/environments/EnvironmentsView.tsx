import React, { useState } from "react";
import { Eye, EyeOff, Lock, Plus, Save, Trash2 } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import type { VariableEntry } from "@/types/solaris";

export const EnvironmentsView: React.FC = () => {
  const { collections, activeCollectionRoot, activeEnvironment, setActiveEnvironment, refreshCollection, toast } =
    useAppStore();
  const col = collections.find((c) => c.rootPath === activeCollectionRoot) ?? collections[0];
  const env = col?.environments.find((e) => e.id === activeEnvironment) ?? col?.environments[0];

  const [newKey, setNewKey] = useState("");
  const [newEnvName, setNewEnvName] = useState("");
  const [draftVars, setDraftVars] = useState<Record<string, VariableEntry> | null>(null);
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [revealed, setRevealed] = useState<Record<string, string>>({});

  if (!col) {
    return (
      <div className="p-6 text-xs text-[var(--text-muted)]">
        Open or create a collection to manage YAML environments and OS-backed secrets.
      </div>
    );
  }

  const vars = draftVars ?? env?.data.variables ?? {};

  const handleSaveEnv = async () => {
    if (!env || !isTauri()) return;
    try {
      await ipc.saveEnvironment(col.rootPath, env.id, { ...env.data, variables: vars }, env.fileHash);
      // Persist any entered secret values strictly into OS keyring (never YAML!)
      for (const [k, val] of Object.entries(secretInputs)) {
        if (val.length > 0 && vars[k]?.secret) {
          await ipc.setSecret(col.rootPath, env.id, k, val);
        }
      }
      setSecretInputs({});
      setDraftVars(null);
      await refreshCollection(col.rootPath);
      toast(`Saved environment "${env.data.name}"`, "success");
    } catch (err) {
      toast("Failed to save environment", "error", String(err));
    }
  };

  const handleCreateEnv = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newEnvName.trim() || !isTauri()) return;
    try {
      const created = await ipc.saveEnvironment(
        col.rootPath,
        newEnvName.trim(),
        {
          formatVersion: "1",
          name: newEnvName.trim(),
          variables: {
            base_url: { value: "http://localhost:8080", secret: false, enabled: true },
          },
        },
        null,
      );
      await refreshCollection(col.rootPath);
      setActiveEnvironment(created.id);
      setNewEnvName("");
      toast(`Created environment "${created.data.name}"`, "success");
    } catch (err) {
      toast("Failed to create environment", "error", String(err));
    }
  };

  const handleReveal = async (key: string) => {
    if (!env || !isTauri()) return;
    if (revealed[key] !== undefined) {
      setRevealed((r) => {
        const copy = { ...r };
        delete copy[key];
        return copy;
      });
      return;
    }
    try {
      const val = await ipc.revealSecret(col.rootPath, env.id, key);
      setRevealed((r) => ({ ...r, [key]: val ?? "" }));
    } catch (err) {
      toast("Could not read OS keyring", "error", String(err));
    }
  };

  return (
    <div className="h-full flex bg-[var(--bg-0)]">
      {/* Env list */}
      <div className="w-60 border-r border-[var(--border)] bg-[var(--bg-1)] flex flex-col">
        <div className="px-3 py-2 border-b border-[var(--border)] text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Environments
        </div>
        <div className="flex-1 overflow-y-auto p-1.5">
          {col.environments.map((e) => (
            <button
              key={e.id}
              onClick={() => {
                setActiveEnvironment(e.id);
                setDraftVars(null);
                setRevealed({});
              }}
              className={`w-full text-left px-2.5 py-2 rounded-sm text-xs mb-0.5 ${
                e.id === env?.id
                  ? "bg-[var(--accent-soft)] text-[var(--accent)] font-medium"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-2)]"
              }`}
            >
              <div>{e.data.name}</div>
              <div className="text-[10.5px] font-mono-code text-[var(--text-muted)]">
                environments/{e.id}.yaml
              </div>
            </button>
          ))}
        </div>
        <form onSubmit={(e) => void handleCreateEnv(e)} className="p-2 border-t border-[var(--border)] flex gap-1.5">
          <input
            value={newEnvName}
            onChange={(e) => setNewEnvName(e.target.value)}
            placeholder="staging, prod..."
            className="flex-1 min-w-0 px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
          />
          <button
            type="submit"
            className="px-2 py-1 rounded bg-[var(--accent)] text-[var(--accent-text)]"
            title="Create Environment"
          >
            <Plus className="w-3.5 h-3.5" />
          </button>
        </form>
      </div>

      {/* Variables table */}
      <div className="flex-1 flex flex-col min-w-0">
        {env ? (
          <>
            <div className="flex items-center justify-between px-4 py-2.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
              <div>
                <h2 className="text-sm font-semibold">{env.data.name}</h2>
                <p className="text-[11px] text-[var(--text-muted)]">
                  Variables marked <strong>Secret</strong> are saved strictly in OS secure storage (Windows Credential Manager), never in YAML.
                </p>
              </div>
              <button
                onClick={() => void handleSaveEnv()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] hover:bg-[var(--accent-hover)]"
              >
                <Save className="w-3.5 h-3.5" />
                Save Environment
              </button>
            </div>
            <div className="flex-1 overflow-auto p-4">
              <table className="w-full border-collapse text-xs">
                <thead>
                  <tr className="border-b border-[var(--border)] text-[10.5px] uppercase text-[var(--text-muted)]">
                    <th className="py-1.5 text-left w-8">On</th>
                    <th className="py-1.5 px-2 text-left w-56">Variable Key</th>
                    <th className="py-1.5 px-2 text-left">Value</th>
                    <th className="py-1.5 px-2 text-center w-20">Secret</th>
                    <th className="py-1.5 w-16"></th>
                  </tr>
                </thead>
                <tbody>
                  {Object.entries(vars).map(([k, v]) => (
                    <tr key={k} className="border-b border-[var(--border)]">
                      <td className="py-1.5">
                        <input
                          type="checkbox"
                          checked={v.enabled}
                          onChange={(e) =>
                            setDraftVars({ ...vars, [k]: { ...v, enabled: e.target.checked } })
                          }
                          className="accent-[var(--accent)]"
                        />
                      </td>
                      <td className="py-1.5 px-2 font-mono-code text-[var(--info)]">{k}</td>
                      <td className="py-1.5 px-2">
                        {v.secret ? (
                          <div className="flex items-center gap-1.5">
                            <Lock className="w-3 h-3 text-[var(--accent)] shrink-0" />
                            <input
                              type={revealed[k] !== undefined ? "text" : "password"}
                              value={
                                secretInputs[k] !== undefined
                                  ? secretInputs[k]
                                  : revealed[k] !== undefined
                                    ? revealed[k]
                                    : ""
                              }
                              placeholder="Stored in OS Keyring (enter new value to update)"
                              onChange={(e) =>
                                setSecretInputs({ ...secretInputs, [k]: e.target.value })
                              }
                              className="flex-1 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                            />
                            <button
                              onClick={() => void handleReveal(k)}
                              title={revealed[k] !== undefined ? "Hide secret" : "Reveal secret"}
                              className="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                            >
                              {revealed[k] !== undefined ? (
                                <EyeOff className="w-3.5 h-3.5" />
                              ) : (
                                <Eye className="w-3.5 h-3.5" />
                              )}
                            </button>
                          </div>
                        ) : (
                          <input
                            value={v.value ?? ""}
                            onChange={(e) =>
                              setDraftVars({ ...vars, [k]: { ...v, value: e.target.value } })
                            }
                            className="w-full px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                          />
                        )}
                      </td>
                      <td className="py-1.5 text-center">
                        <input
                          type="checkbox"
                          checked={v.secret}
                          onChange={(e) =>
                            setDraftVars({
                              ...vars,
                              [k]: {
                                ...v,
                                secret: e.target.checked,
                                value: e.target.checked ? null : v.value ?? "",
                              },
                            })
                          }
                          className="accent-[var(--accent)]"
                        />
                      </td>
                      <td className="py-1.5 text-right">
                        <button
                          onClick={() => {
                            const copy = { ...vars };
                            delete copy[k];
                            setDraftVars(copy);
                          }}
                          className="p-1 text-[var(--text-muted)] hover:text-[var(--danger)]"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>

              <div className="flex items-center gap-2 mt-4">
                <input
                  value={newKey}
                  onChange={(e) => setNewKey(e.target.value)}
                  placeholder="new_variable_name"
                  className="px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
                />
                <button
                  onClick={() => {
                    const k = newKey.trim();
                    if (!k || vars[k]) return;
                    setDraftVars({ ...vars, [k]: { value: "", secret: false, enabled: true } });
                    setNewKey("");
                  }}
                  className="inline-flex items-center gap-1 px-3 py-1.5 text-xs rounded border border-[var(--border)] hover:bg-[var(--bg-2)]"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Add Variable
                </button>
              </div>
            </div>
          </>
        ) : (
          <div className="p-6 text-xs text-[var(--text-muted)]">Select or create an environment.</div>
        )}
      </div>
    </div>
  );
};

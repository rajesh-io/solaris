import React from "react";
import { Plus, Trash2 } from "lucide-react";

export interface KVRow {
  key: string;
  value: string;
  enabled: boolean;
  description?: string | null;
}

interface KeyValueEditorProps {
  rows: KVRow[];
  onChange: (next: KVRow[]) => void;
  keyPlaceholder?: string;
  valuePlaceholder?: string;
  keySuggestions?: string[];
  addLabel?: string;
}

export const KeyValueEditor: React.FC<KeyValueEditorProps> = ({
  rows,
  onChange,
  keyPlaceholder = "Key",
  valuePlaceholder = "Value",
  keySuggestions = [],
  addLabel = "Add row",
}) => {
  const listId = React.useId();

  const updateRow = (idx: number, patch: Partial<KVRow>) => {
    const next = rows.map((r, i) => (i === idx ? { ...r, ...patch } : r));
    onChange(next);
  };

  const removeRow = (idx: number) => onChange(rows.filter((_, i) => i !== idx));

  const addRow = () => onChange([...rows, { key: "", value: "", enabled: true, description: "" }]);

  return (
    <div className="flex flex-col h-full">
      {keySuggestions.length > 0 && (
        <datalist id={listId}>
          {keySuggestions.map((s) => (
            <option key={s} value={s} />
          ))}
        </datalist>
      )}
      <div className="flex-1 overflow-auto">
        <table className="w-full border-collapse text-xs">
          <thead className="sticky top-0 bg-[var(--bg-1)] z-10">
            <tr className="border-b border-[var(--border)] text-[10.5px] uppercase tracking-wider text-[var(--text-muted)]">
              <th className="w-8 py-1.5 text-center font-medium"></th>
              <th className="py-1.5 px-2 text-left font-medium w-[32%]">{keyPlaceholder}</th>
              <th className="py-1.5 px-2 text-left font-medium w-[40%]">{valuePlaceholder}</th>
              <th className="py-1.5 px-2 text-left font-medium">Description</th>
              <th className="w-8 py-1.5"></th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row, idx) => (
              <tr
                key={idx}
                className={`border-b border-[var(--border)] group ${
                  row.enabled ? "" : "opacity-50"
                }`}
              >
                <td className="text-center py-1">
                  <input
                    type="checkbox"
                    checked={row.enabled}
                    onChange={(e) => updateRow(idx, { enabled: e.target.checked })}
                    className="accent-[var(--accent)] cursor-pointer"
                  />
                </td>
                <td className="px-1 py-0.5 border-l border-[var(--border)]">
                  <input
                    list={keySuggestions.length > 0 ? listId : undefined}
                    value={row.key}
                    onChange={(e) => updateRow(idx, { key: e.target.value })}
                    placeholder={keyPlaceholder}
                    className="w-full px-1.5 py-1 bg-transparent font-mono-code text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
                  />
                </td>
                <td className="px-1 py-0.5 border-l border-[var(--border)]">
                  <input
                    value={row.value}
                    onChange={(e) => updateRow(idx, { value: e.target.value })}
                    placeholder={valuePlaceholder}
                    className="w-full px-1.5 py-1 bg-transparent font-mono-code text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
                  />
                </td>
                <td className="px-1 py-0.5 border-l border-[var(--border)]">
                  <input
                    value={row.description ?? ""}
                    onChange={(e) => updateRow(idx, { description: e.target.value })}
                    placeholder="Optional note"
                    className="w-full px-1.5 py-1 bg-transparent text-[11.5px] text-[var(--text-secondary)] placeholder:text-[var(--text-muted)] focus:outline-none"
                  />
                </td>
                <td className="text-center">
                  <button
                    onClick={() => removeRow(idx)}
                    title="Remove"
                    className="p-1 opacity-0 group-hover:opacity-100 text-[var(--text-muted)] hover:text-[var(--danger)] transition-opacity"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="px-2.5 py-1.5 border-t border-[var(--border)] bg-[var(--bg-1)]">
        <button
          onClick={addRow}
          className="inline-flex items-center gap-1 px-2 py-1 text-[11.5px] rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-2)]"
        >
          <Plus className="w-3.5 h-3.5" />
          {addLabel}
        </button>
      </div>
    </div>
  );
};

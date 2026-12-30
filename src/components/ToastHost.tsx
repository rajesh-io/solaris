import React from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";

export const ToastHost: React.FC = () => {
  const { toasts, dismissToast } = useAppStore();
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-8 right-4 z-50 flex flex-col gap-2 w-80 pointer-events-none">
      {toasts.map((t) => {
        const icon =
          t.tone === "success" ? (
            <CheckCircle2 className="w-4 h-4 text-[var(--success)] shrink-0 mt-0.5" />
          ) : t.tone === "warning" ? (
            <AlertTriangle className="w-4 h-4 text-[var(--warning)] shrink-0 mt-0.5" />
          ) : t.tone === "error" ? (
            <AlertCircle className="w-4 h-4 text-[var(--danger)] shrink-0 mt-0.5" />
          ) : (
            <Info className="w-4 h-4 text-[var(--info)] shrink-0 mt-0.5" />
          );
        return (
          <div
            key={t.id}
            className="pointer-events-auto animate-fade-in flex items-start gap-2.5 px-3 py-2.5 rounded-md border border-[var(--border-strong)] bg-[var(--bg-2)] shadow-lg"
          >
            {icon}
            <div className="flex-1 min-w-0">
              <div className="text-[12.5px] font-medium text-[var(--text-primary)]">{t.title}</div>
              {t.description && (
                <div className="text-[11.5px] text-[var(--text-secondary)] mt-0.5 break-words">
                  {t.description}
                </div>
              )}
            </div>
            <button
              onClick={() => dismissToast(t.id)}
              className="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-0.5"
              aria-label="Dismiss notification"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
};

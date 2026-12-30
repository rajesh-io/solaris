import React from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";

interface State {
  error: Error | null;
}

export class ErrorBoundary extends React.Component<{ children: React.ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error) {
    console.error("SOLARIS UI boundary caught:", error);
  }

  render() {
    if (this.state.error) {
      return (
        <div className="h-screen w-screen flex items-center justify-center bg-[var(--bg-0)] text-[var(--text-primary)] p-6">
          <div className="max-w-md w-full border border-[var(--border-strong)] bg-[var(--bg-1)] rounded-md p-6">
            <div className="flex items-center gap-2 text-[var(--danger)] mb-2">
              <AlertTriangle className="w-5 h-5" />
              <h1 className="text-sm font-semibold">Unexpected Interface Error</h1>
            </div>
            <p className="text-xs text-[var(--text-secondary)] mb-4">
              Your YAML collections on disk are safe. Reload the interface to continue working.
            </p>
            <pre className="text-[11px] font-mono-code bg-[var(--bg-0)] border border-[var(--border)] rounded p-2.5 overflow-auto max-h-36 mb-4 text-[var(--text-secondary)]">
              {this.state.error.message}
            </pre>
            <button
              onClick={() => this.setState({ error: null })}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] hover:bg-[var(--accent-hover)]"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              Recover Workspace
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

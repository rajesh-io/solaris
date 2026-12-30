import React, { useEffect, useState } from "react";
import { ArrowDownLeft, ArrowUpRight, Plug, Radio, Send, Trash2, Unplug } from "lucide-react";
import { ipc, isTauri } from "@/lib/ipc";
import { useAppStore } from "@/stores/useAppStore";
import type { WsEvent } from "@/types/solaris";

export const WebSocketView: React.FC = () => {
  const { toast } = useAppStore();
  const [sessionId] = useState("ws-main");
  const [url, setUrl] = useState("wss://echo.websocket.events");
  const [connected, setConnected] = useState(false);
  const [message, setMessage] = useState('{"type":"ping"}');
  const [events, setEvents] = useState<WsEvent[]>([]);

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;
    void ipc.onWsEvent((ev) => {
      if (ev.sessionId !== sessionId) return;
      setEvents((prev) => [...prev.slice(-499), ev]);
      if (ev.messageType === "open") setConnected(true);
      if (ev.messageType === "close" || ev.messageType === "error") setConnected(false);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [sessionId]);

  const handleToggle = async () => {
    if (!isTauri()) {
      toast("WebSocket engine requires the desktop app", "warning");
      return;
    }
    try {
      if (connected) {
        await ipc.wsDisconnect(sessionId);
        setConnected(false);
      } else {
        await ipc.wsConnect(sessionId, url, []);
      }
    } catch (err) {
      toast("WebSocket error", "error", String(err));
    }
  };

  const handleSend = async () => {
    if (!connected || !message) return;
    try {
      await ipc.wsSendText(sessionId, message);
    } catch (err) {
      toast("Failed to send message", "error", String(err));
    }
  };

  return (
    <div className="h-full flex flex-col bg-[var(--bg-0)]">
      <div className="flex items-center gap-2 px-4 py-2.5 border-b border-[var(--border)] bg-[var(--bg-1)]">
        <Radio className={`w-4 h-4 ${connected ? "text-[var(--success)]" : "text-[var(--text-muted)]"}`} />
        <input
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          disabled={connected}
          className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
        />
        <button
          onClick={() => void handleToggle()}
          className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded ${
            connected
              ? "bg-[var(--danger)] text-white"
              : "bg-[var(--accent)] text-[var(--accent-text)]"
          }`}
        >
          {connected ? <Unplug className="w-3.5 h-3.5" /> : <Plug className="w-3.5 h-3.5" />}
          {connected ? "Disconnect" : "Connect"}
        </button>
        <button
          onClick={() => setEvents([])}
          title="Clear messages"
          className="p-1.5 rounded border border-[var(--border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
        >
          <Trash2 className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="flex-1 overflow-auto p-3 flex flex-col gap-1.5 font-mono-code text-xs">
        {events.length === 0 ? (
          <div className="h-full flex items-center justify-center text-[var(--text-muted)] font-sans">
            Connect to a ws:// or wss:// endpoint to exchange messages via Rust tokio-tungstenite.
          </div>
        ) : (
          events.map((ev, i) => (
            <div
              key={i}
              className="flex items-start gap-2 px-2.5 py-1.5 rounded border border-[var(--border)] bg-[var(--bg-1)]"
            >
              {ev.direction === "sent" ? (
                <ArrowUpRight className="w-3.5 h-3.5 text-[var(--accent)] shrink-0 mt-0.5" />
              ) : ev.direction === "received" ? (
                <ArrowDownLeft className="w-3.5 h-3.5 text-[var(--success)] shrink-0 mt-0.5" />
              ) : (
                <Radio className="w-3.5 h-3.5 text-[var(--info)] shrink-0 mt-0.5" />
              )}
              <span className="flex-1 break-all select-text">{ev.data}</span>
              <span className="text-[10px] text-[var(--text-muted)] shrink-0">
                {new Date(ev.timestamp).toLocaleTimeString()}
              </span>
            </div>
          ))
        )}
      </div>

      <div className="flex items-center gap-2 p-3 border-t border-[var(--border)] bg-[var(--bg-1)]">
        <input
          value={message}
          onChange={(e) => setMessage(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) void handleSend();
          }}
          placeholder="Message payload (text / JSON)..."
          className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
        />
        <button
          disabled={!connected}
          onClick={() => void handleSend()}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)] disabled:opacity-40"
        >
          <Send className="w-3.5 h-3.5" />
          Send
        </button>
      </div>
    </div>
  );
};

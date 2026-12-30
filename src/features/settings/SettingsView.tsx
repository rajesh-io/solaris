import React from "react";
import { Keyboard, Lock, Network, Palette, Settings, ShieldCheck } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";

const ACCENTS = [
  { name: "Solar Amber", color: "#E09F3E" },
  { name: "Steel Blue", color: "#5B9BD5" },
  { name: "Sage Green", color: "#4DB380" },
  { name: "Copper", color: "#D47A4C" },
  { name: "Slate", color: "#8C98AD" },
];

export const SettingsView: React.FC = () => {
  const { settings, updateSettings, appPaths } = useAppStore();

  return (
    <div className="h-full overflow-auto p-6 bg-[var(--bg-0)]">
      <div className="max-w-2xl flex flex-col gap-6">
        <div className="flex items-center gap-2">
          <Settings className="w-4 h-4 text-[var(--accent)]" />
          <h2 className="text-base font-semibold">Settings</h2>
        </div>

        {/* Appearance */}
        <Section icon={<Palette className="w-3.5 h-3.5" />} title="Appearance">
          <Row label="Theme">
            <select
              value={settings.theme}
              onChange={(e) =>
                void updateSettings({ theme: e.target.value as "dark" | "light" | "system" })
              }
              className="px-2.5 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
            >
              <option value="dark">Dark (Default)</option>
              <option value="light">Light</option>
              <option value="system">Follow System</option>
            </select>
          </Row>
          <Row label="Accent Color">
            <div className="flex items-center gap-2">
              {ACCENTS.map((a) => (
                <button
                  key={a.color}
                  title={a.name}
                  onClick={() => void updateSettings({ accentColor: a.color })}
                  className={`w-5 h-5 rounded-full border-2 ${
                    settings.accentColor === a.color ? "border-[var(--text-primary)]" : "border-transparent"
                  }`}
                  style={{ background: a.color }}
                />
              ))}
            </div>
          </Row>
          <Row label="Editor Font Size">
            <input
              type="number"
              min={11}
              max={20}
              value={settings.editorFontSize}
              onChange={(e) => void updateSettings({ editorFontSize: Number(e.target.value) || 13 })}
              className="w-20 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
            />
          </Row>
          <Row label="Line Numbers">
            <input
              type="checkbox"
              checked={settings.editorLineNumbers}
              onChange={(e) => void updateSettings({ editorLineNumbers: e.target.checked })}
              className="accent-[var(--accent)]"
            />
          </Row>
          <Row label="Word Wrap">
            <input
              type="checkbox"
              checked={settings.editorWordWrap}
              onChange={(e) => void updateSettings({ editorWordWrap: e.target.checked })}
              className="accent-[var(--accent)]"
            />
          </Row>
        </Section>

        {/* Network & Proxy */}
        <Section icon={<Network className="w-3.5 h-3.5" />} title="Network, TLS & Global Proxy">
          <Row label="Default Timeout (ms)">
            <input
              type="number"
              value={settings.defaultTimeoutMs}
              onChange={(e) => void updateSettings({ defaultTimeoutMs: Number(e.target.value) || 30000 })}
              className="w-28 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
            />
          </Row>
          <Row label="Verify TLS Certificates (default on)">
            <input
              type="checkbox"
              checked={settings.validateCertificates}
              onChange={(e) => void updateSettings({ validateCertificates: e.target.checked })}
              className="accent-[var(--accent)]"
            />
          </Row>
          <Row label="Enable Global Proxy">
            <input
              type="checkbox"
              checked={settings.globalProxy.enabled}
              onChange={(e) =>
                void updateSettings({
                  globalProxy: { ...settings.globalProxy, enabled: e.target.checked },
                })
              }
              className="accent-[var(--accent)]"
            />
          </Row>
          {settings.globalProxy.enabled && (
            <div className="grid grid-cols-3 gap-2 pt-1">
              <select
                value={settings.globalProxy.protocol}
                onChange={(e) =>
                  void updateSettings({
                    globalProxy: { ...settings.globalProxy, protocol: e.target.value },
                  })
                }
                className="px-2 py-1 text-xs rounded bg-[var(--bg-0)] border border-[var(--border)]"
              >
                <option value="http">HTTP</option>
                <option value="https">HTTPS</option>
                <option value="socks5">SOCKS5</option>
              </select>
              <input
                value={settings.globalProxy.host}
                placeholder="127.0.0.1"
                onChange={(e) =>
                  void updateSettings({
                    globalProxy: { ...settings.globalProxy, host: e.target.value },
                  })
                }
                className="px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
              />
              <input
                type="number"
                value={settings.globalProxy.port}
                onChange={(e) =>
                  void updateSettings({
                    globalProxy: { ...settings.globalProxy, port: Number(e.target.value) || 8080 },
                  })
                }
                className="px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
              />
            </div>
          )}
        </Section>

        {/* Privacy & Storage */}
        <Section icon={<ShieldCheck className="w-3.5 h-3.5" />} title="Offline-First & Privacy">
          <div className="text-xs text-[var(--text-secondary)] flex items-center gap-2 py-1">
            <Lock className="w-3.5 h-3.5 text-[var(--success)]" />
            Telemetry is permanently <strong>disabled</strong>. No cloud account or internet required.
          </div>
          <Row label="Redact sensitive headers in history">
            <input
              type="checkbox"
              checked={settings.historyExcludeSensitive}
              onChange={(e) => void updateSettings({ historyExcludeSensitive: e.target.checked })}
              className="accent-[var(--accent)]"
            />
          </Row>
          <Row label="Save response bodies in history">
            <input
              type="checkbox"
              checked={settings.historySaveResponseBody}
              onChange={(e) => void updateSettings({ historySaveResponseBody: e.target.checked })}
              className="accent-[var(--accent)]"
            />
          </Row>
          <Row label="History retention (days)">
            <input
              type="number"
              value={settings.historyRetentionDays}
              onChange={(e) => void updateSettings({ historyRetentionDays: Number(e.target.value) || 30 })}
              className="w-20 px-2 py-1 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
            />
          </Row>
          {appPaths && (
            <div className="text-[11px] font-mono-code text-[var(--text-muted)] pt-1 break-all">
              Data directory: {appPaths.dataDir}
            </div>
          )}
        </Section>

        {/* Shortcuts */}
        <Section icon={<Keyboard className="w-3.5 h-3.5" />} title="Keyboard Shortcuts">
          <div className="grid grid-cols-2 gap-1.5 text-xs">
            {Object.entries(settings.shortcuts).map(([action, key]) => (
              <div key={action} className="flex items-center justify-between py-1 border-b border-[var(--border)]">
                <span className="text-[var(--text-secondary)]">{action}</span>
                <kbd className="font-mono-code text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--bg-0)] border border-[var(--border)]">
                  {key}
                </kbd>
              </div>
            ))}
          </div>
        </Section>
      </div>
    </div>
  );
};

const Section: React.FC<{ icon: React.ReactNode; title: string; children: React.ReactNode }> = ({
  icon,
  title,
  children,
}) => (
  <section className="border border-[var(--border)] rounded-md bg-[var(--bg-1)] p-4 flex flex-col gap-3">
    <div className="flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)] pb-2 border-b border-[var(--border)]">
      <span className="text-[var(--accent)]">{icon}</span>
      {title}
    </div>
    {children}
  </section>
);

const Row: React.FC<{ label: string; children: React.ReactNode }> = ({ label, children }) => (
  <div className="flex items-center justify-between text-xs">
    <span className="text-[var(--text-secondary)]">{label}</span>
    {children}
  </div>
);

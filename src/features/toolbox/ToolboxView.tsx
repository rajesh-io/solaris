import React, { useState } from "react";
import { AlertTriangle, CheckCircle2, Wrench } from "lucide-react";
import { ipc, isTauri } from "@/lib/ipc";
import type { HashResult, JwtDecodeResult, RegexMatchResult, TimestampInfo } from "@/types/solaris";

type ToolId = "json" | "jwt" | "encode" | "hash" | "time" | "regex";

export const ToolboxView: React.FC = () => {
  const [tool, setTool] = useState<ToolId>("json");
  const [input, setInput] = useState('{"solaris":true,"users":[{"id":1,"name":"Ada"}]}');
  const [extra, setExtra] = useState("$.users[*].name");
  const [output, setOutput] = useState("");
  const [jwtRes, setJwtRes] = useState<JwtDecodeResult | null>(null);
  const [hashes, setHashes] = useState<HashResult | null>(null);
  const [timeInfo, setTimeInfo] = useState<TimestampInfo | null>(null);
  const [matches, setMatches] = useState<RegexMatchResult[]>([]);
  const [err, setErr] = useState<string | null>(null);

  const run = async (fn: () => Promise<void>) => {
    setErr(null);
    try {
      await fn();
    } catch (e) {
      setErr(String(e));
    }
  };

  return (
    <div className="h-full flex bg-[var(--bg-0)]">
      <div className="w-52 border-r border-[var(--border)] bg-[var(--bg-1)] p-2 flex flex-col gap-0.5">
        <div className="flex items-center gap-1.5 px-2 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          <Wrench className="w-3.5 h-3.5 text-[var(--accent)]" />
          Local Toolbox
        </div>
        {(
          [
            ["json", "JSON & JSONPath"],
            ["jwt", "JWT Inspector"],
            ["encode", "Base64 / URL / UUID"],
            ["hash", "Hash Generator"],
            ["time", "Timestamp Converter"],
            ["regex", "Regex Tester"],
          ] as [ToolId, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            onClick={() => {
              setTool(id);
              setErr(null);
              setOutput("");
            }}
            className={`text-left px-2.5 py-2 rounded-sm text-xs ${
              tool === id
                ? "bg-[var(--accent-soft)] text-[var(--accent)] font-medium"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-2)]"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      <div className="flex-1 p-5 overflow-auto flex flex-col gap-3 max-w-3xl">
        <p className="text-[11px] text-[var(--text-muted)]">
          100% offline local utilities executed in Rust — no data ever leaves your machine.
        </p>

        {err && (
          <div className="px-3 py-2 rounded border border-[var(--danger)]/40 bg-[var(--danger-soft)] text-[var(--danger)] text-xs font-mono-code">
            {err}
          </div>
        )}

        {tool === "json" && (
          <>
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              rows={8}
              className="w-full p-2.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <div className="flex items-center gap-2 flex-wrap">
              <button
                onClick={() =>
                  void run(async () =>
                    setOutput(isTauri() ? await ipc.formatJson(input) : JSON.stringify(JSON.parse(input), null, 2)),
                  )
                }
                className="px-3 py-1.5 text-xs rounded bg-[var(--accent)] text-[var(--accent-text)] font-medium"
              >
                Format
              </button>
              <button
                onClick={() =>
                  void run(async () =>
                    setOutput(isTauri() ? await ipc.minifyJson(input) : JSON.stringify(JSON.parse(input))),
                  )
                }
                className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
              >
                Minify
              </button>
              <input
                value={extra}
                onChange={(e) => setExtra(e.target.value)}
                placeholder="JSONPath e.g. $.users[*].name"
                className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
              />
              <button
                onClick={() =>
                  void run(async () => {
                    if (!isTauri()) return;
                    const res = await ipc.evalJsonPath(input, extra);
                    setOutput(JSON.stringify(res, null, 2));
                  })
                }
                className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
              >
                Eval JSONPath
              </button>
            </div>
            {output && (
              <pre className="p-3 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)] overflow-auto select-text">
                {output}
              </pre>
            )}
          </>
        )}

        {tool === "jwt" && (
          <>
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              rows={4}
              placeholder="Paste JWT token (eyJ...)"
              className="w-full p-2.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <div className="flex gap-2">
              <input
                value={extra}
                onChange={(e) => setExtra(e.target.value)}
                type="password"
                placeholder="Optional HMAC secret to verify HS256/384/512 signature"
                className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
              />
              <button
                onClick={() =>
                  void run(async () => {
                    if (!isTauri()) return;
                    setJwtRes(await ipc.decodeJwt(input, extra || undefined));
                  })
                }
                className="px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
              >
                Decode / Verify
              </button>
            </div>
            {jwtRes && (
              <div className="flex flex-col gap-2">
                <div
                  className={`flex items-center gap-2 px-3 py-2 rounded border text-xs ${
                    jwtRes.signatureVerified === true
                      ? "border-[var(--success)]/40 bg-[var(--success-soft)] text-[var(--success)]"
                      : "border-[var(--warning)]/40 bg-[var(--warning-soft)] text-[var(--warning)]"
                  }`}
                >
                  {jwtRes.signatureVerified === true ? (
                    <CheckCircle2 className="w-4 h-4 shrink-0" />
                  ) : (
                    <AlertTriangle className="w-4 h-4 shrink-0" />
                  )}
                  <span>{jwtRes.note}</span>
                </div>
                <pre className="p-3 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)] select-text">
                  Header:{"\n"}{JSON.stringify(jwtRes.header, null, 2)}{"\n\n"}
                  Payload:{"\n"}{JSON.stringify(jwtRes.payload, null, 2)}
                </pre>
              </div>
            )}
          </>
        )}

        {tool === "encode" && (
          <>
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              rows={4}
              className="w-full p-2.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <div className="flex gap-2 flex-wrap">
              <button onClick={() => void run(async () => setOutput(isTauri() ? await ipc.base64Encode(input) : btoa(input)))} className="px-3 py-1.5 text-xs rounded border border-[var(--border)]">Base64 Encode</button>
              <button onClick={() => void run(async () => setOutput(isTauri() ? await ipc.base64Decode(input) : atob(input)))} className="px-3 py-1.5 text-xs rounded border border-[var(--border)]">Base64 Decode</button>
              <button onClick={() => void run(async () => setOutput(isTauri() ? await ipc.urlEncode(input) : encodeURIComponent(input)))} className="px-3 py-1.5 text-xs rounded border border-[var(--border)]">URL Encode</button>
              <button onClick={() => void run(async () => setOutput(isTauri() ? await ipc.urlDecode(input) : decodeURIComponent(input)))} className="px-3 py-1.5 text-xs rounded border border-[var(--border)]">URL Decode</button>
              <button onClick={() => void run(async () => setOutput(isTauri() ? await ipc.generateUuid("v4") : crypto.randomUUID()))} className="px-3 py-1.5 text-xs rounded bg-[var(--accent)] text-[var(--accent-text)] font-medium">UUID v4</button>
              <button onClick={() => void run(async () => { if (isTauri()) setOutput(await ipc.generateUuid("v7")); })} className="px-3 py-1.5 text-xs rounded border border-[var(--border)]">UUID v7</button>
            </div>
            {output && (
              <pre className="p-3 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)] break-all select-text">
                {output}
              </pre>
            )}
          </>
        )}

        {tool === "hash" && (
          <>
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              rows={4}
              className="w-full p-2.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <button
              onClick={() => void run(async () => { if (isTauri()) setHashes(await ipc.computeHashes(input)); })}
              className="w-fit px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
            >
              Compute Hashes
            </button>
            {hashes && (
              <div className="flex flex-col gap-2 font-mono-code text-xs select-text">
                {(["md5", "sha1", "sha256", "sha512"] as const).map((alg) => (
                  <div key={alg} className="p-2.5 rounded bg-[var(--bg-1)] border border-[var(--border)]">
                    <div className="text-[10px] uppercase text-[var(--text-muted)] mb-0.5">{alg}</div>
                    <div className="break-all">{hashes[alg]}</div>
                  </div>
                ))}
              </div>
            )}
          </>
        )}

        {tool === "time" && (
          <>
            <div className="flex gap-2">
              <input
                value={input}
                onChange={(e) => setInput(e.target.value)}
                placeholder="now, unix timestamp, or ISO-8601"
                className="flex-1 px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
              />
              <button
                onClick={() => void run(async () => { if (isTauri()) setTimeInfo(await ipc.convertTimestamp(input)); })}
                className="px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
              >
                Convert
              </button>
              <button
                onClick={() => void run(async () => { if (isTauri()) setTimeInfo(await ipc.convertTimestamp("now")); })}
                className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
              >
                Now
              </button>
            </div>
            {timeInfo && (
              <pre className="p-3 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)] select-text">
                {JSON.stringify(timeInfo, null, 2)}
              </pre>
            )}
          </>
        )}

        {tool === "regex" && (
          <>
            <input
              value={extra}
              onChange={(e) => setExtra(e.target.value)}
              placeholder="Regex pattern"
              className="px-2.5 py-1.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              rows={5}
              placeholder="Test text"
              className="w-full p-2.5 text-xs font-mono-code rounded bg-[var(--bg-1)] border border-[var(--border)]"
            />
            <button
              onClick={() => void run(async () => { if (isTauri()) setMatches(await ipc.testRegex(extra, input)); })}
              className="w-fit px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
            >
              Test Pattern
            </button>
            <div className="text-xs font-mono-code flex flex-col gap-1">
              {matches.map((m, i) => (
                <div key={i} className="p-2 rounded bg-[var(--bg-1)] border border-[var(--border)]">
                  [{m.start}:{m.end}] <strong>{m.text}</strong>
                  {m.groups.length > 0 && ` | groups: ${JSON.stringify(m.groups)}`}
                </div>
              ))}
            </div>
          </>
        )}
      </div>
    </div>
  );
};

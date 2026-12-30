import React, { useState } from "react";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, CheckCircle2, Download, Import, Terminal } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { ipc, isTauri } from "@/lib/ipc";
import type { ImportReport } from "@/types/solaris";

export const ImportExportView: React.FC = () => {
  const { appPaths, collections, activeCollectionRoot, tabs, activeTabId, openNewTab, openCollectionByPath, toast } =
    useAppStore();
  const [curlInput, setCurlInput] = useState("curl -X GET 'https://jsonplaceholder.typicode.com/users' -H 'Accept: application/json'");
  const [specInput, setSpecInput] = useState("");
  const [report, setReport] = useState<ImportReport | null>(null);
  const [exportedCurl, setExportedCurl] = useState("");

  const activeTab = tabs.find((t) => t.id === activeTabId);
  const activeCol = collections.find((c) => c.rootPath === activeCollectionRoot) ?? collections[0];

  const handleImportCurl = async () => {
    if (!isTauri() || !curlInput.trim()) return;
    try {
      const [req, warnings] = await ipc.parseCurl(curlInput);
      openNewTab({ title: req.info.name, request: req, dirty: true });
      toast(
        "Imported cURL into new tab",
        warnings.length ? "warning" : "success",
        warnings.join(" | ") || undefined,
      );
    } catch (err) {
      toast("cURL import failed", "error", String(err));
    }
  };

  const handleImportPostmanOrOpenApi = async (kind: "postman" | "openapi") => {
    if (!isTauri() || !specInput.trim() || !appPaths) return;
    try {
      const rep =
        kind === "postman"
          ? await ipc.importPostmanCollection(specInput, appPaths.collectionsDir)
          : await ipc.importOpenApi(specInput, appPaths.collectionsDir);
      setReport(rep);
      await openCollectionByPath(rep.outputPath);
    } catch (err) {
      toast(`Import failed`, "error", String(err));
    }
  };

  const handleImportBruno = async () => {
    if (!isTauri() || !appPaths) return;
    const dir = await openDialog({ directory: true, title: "Select Bruno (.bru) Collection Directory" });
    if (typeof dir !== "string") return;
    try {
      const rep = await ipc.importBruno(dir, appPaths.collectionsDir);
      setReport(rep);
      await openCollectionByPath(rep.outputPath);
    } catch (err) {
      toast("Bruno import failed", "error", String(err));
    }
  };

  const handleExport = async (kind: "postman" | "openapi") => {
    if (!isTauri() || !activeCol) return;
    try {
      const content =
        kind === "postman"
          ? await ipc.exportPostmanJson(activeCol.rootPath)
          : await ipc.exportOpenApiYaml(activeCol.rootPath);
      const ext = kind === "postman" ? "json" : "yaml";
      const target = await saveDialog({
        defaultPath: `${activeCol.config.info.name.toLowerCase().replace(/\s+/g, "-")}.${ext}`,
      });
      if (target) {
        await ipc.saveTextFile(target, content);
        toast(`Exported ${kind.toUpperCase()} file`, "success");
      }
    } catch (err) {
      toast("Export failed", "error", String(err));
    }
  };

  return (
    <div className="h-full overflow-auto p-6 bg-[var(--bg-0)]">
      <div className="max-w-3xl flex flex-col gap-6">
        <div>
          <h2 className="text-base font-semibold flex items-center gap-2">
            <Import className="w-4 h-4 text-[var(--accent)]" />
            Import & Export
          </h2>
          <p className="text-xs text-[var(--text-secondary)] mt-0.5">
            Convert Postman v2.1, OpenAPI 3.x / Swagger 2.0, Bruno (.bru), or cURL directly into Git-friendly SOLARIS YAML.
          </p>
        </div>

        {/* cURL import */}
        <section className="border border-[var(--border)] rounded-md bg-[var(--bg-1)] p-4 flex flex-col gap-2.5">
          <div className="text-xs font-semibold flex items-center gap-1.5">
            <Terminal className="w-3.5 h-3.5 text-[var(--accent)]" />
            Import cURL Command
          </div>
          <textarea
            value={curlInput}
            onChange={(e) => setCurlInput(e.target.value)}
            rows={3}
            className="w-full p-2 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
          />
          <div className="flex gap-2">
            <button
              onClick={() => void handleImportCurl()}
              className="px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
            >
              Import into New Tab
            </button>
            {activeTab && (
              <button
                onClick={async () => {
                  if (!isTauri()) return;
                  setExportedCurl(await ipc.exportCurl(activeTab.request));
                }}
                className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
              >
                Export Active Request as cURL
              </button>
            )}
          </div>
          {exportedCurl && (
            <pre className="p-2.5 text-[11px] font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)] overflow-auto select-text">
              {exportedCurl}
            </pre>
          )}
        </section>

        {/* Postman / OpenAPI / Bruno */}
        <section className="border border-[var(--border)] rounded-md bg-[var(--bg-1)] p-4 flex flex-col gap-2.5">
          <div className="text-xs font-semibold">Import Postman v2.1 / OpenAPI 3.x / Swagger 2.0</div>
          <textarea
            value={specInput}
            onChange={(e) => setSpecInput(e.target.value)}
            rows={6}
            placeholder="Paste Postman Collection v2.1 JSON or OpenAPI 3.x / Swagger 2.0 JSON/YAML..."
            className="w-full p-2 text-xs font-mono-code rounded bg-[var(--bg-0)] border border-[var(--border)]"
          />
          <div className="flex gap-2 flex-wrap">
            <button
              onClick={() => void handleImportPostmanOrOpenApi("postman")}
              className="px-3 py-1.5 text-xs font-medium rounded bg-[var(--accent)] text-[var(--accent-text)]"
            >
              Import Postman Collection
            </button>
            <button
              onClick={() => void handleImportPostmanOrOpenApi("openapi")}
              className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
            >
              Import OpenAPI / Swagger
            </button>
            <button
              onClick={() => void handleImportBruno()}
              className="px-3 py-1.5 text-xs rounded border border-[var(--border)]"
            >
              Import Bruno (.bru) Folder…
            </button>
          </div>
        </section>

        {/* Export Active Collection */}
        <section className="border border-[var(--border)] rounded-md bg-[var(--bg-1)] p-4 flex flex-col gap-2.5">
          <div className="text-xs font-semibold flex items-center gap-1.5">
            <Download className="w-3.5 h-3.5 text-[var(--accent)]" />
            Export Active Collection ({activeCol?.config.info.name ?? "None"})
          </div>
          <div className="flex gap-2">
            <button
              disabled={!activeCol}
              onClick={() => void handleExport("postman")}
              className="px-3 py-1.5 text-xs rounded border border-[var(--border)] disabled:opacity-40"
            >
              Export Postman v2.1 JSON
            </button>
            <button
              disabled={!activeCol}
              onClick={() => void handleExport("openapi")}
              className="px-3 py-1.5 text-xs rounded border border-[var(--border)] disabled:opacity-40"
            >
              Export OpenAPI 3.0 YAML
            </button>
          </div>
        </section>

        {/* Import Report */}
        {report && (
          <div className="border border-[var(--success)]/40 bg-[var(--success-soft)] rounded-md p-4 text-xs">
            <div className="flex items-center gap-2 font-semibold text-[var(--success)] mb-1">
              <CheckCircle2 className="w-4 h-4" />
              Imported {report.format}: {report.collectionName}
            </div>
            <div className="text-[var(--text-primary)]">
              {report.requestsImported} request(s), {report.foldersCreated} folder(s) →{" "}
              <code className="font-mono-code text-[11px]">{report.outputPath}</code>
            </div>
            {report.warnings.length > 0 && (
              <div className="mt-2 flex flex-col gap-1 text-[var(--warning)]">
                {report.warnings.map((w, i) => (
                  <div key={i} className="flex items-start gap-1.5">
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
};

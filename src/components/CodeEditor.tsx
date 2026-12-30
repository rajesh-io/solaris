import React, { useEffect, useRef } from "react";
import { EditorState, Compartment } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import { autocompletion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { lintGutter, setDiagnostics, type Diagnostic } from "@codemirror/lint";
import { bracketMatching, foldGutter, syntaxHighlighting, HighlightStyle } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";
import { json } from "@codemirror/lang-json";
import { yaml } from "@codemirror/lang-yaml";
import { xml } from "@codemirror/lang-xml";
import { html } from "@codemirror/lang-html";
import { javascript } from "@codemirror/lang-javascript";
import type { YamlDiagnostic } from "@/types/solaris";

export type EditorLanguage = "yaml" | "json" | "xml" | "html" | "javascript" | "text" | "graphql";

interface CodeEditorProps {
  value: string;
  onChange?: (val: string) => void;
  language?: EditorLanguage;
  readOnly?: boolean;
  lineNumbers?: boolean;
  wordWrap?: boolean;
  fontSize?: number;
  diagnostics?: YamlDiagnostic[];
  variables?: string[];
  className?: string;
  onFormat?: () => void;
}

const solarisHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier], color: "#E09F3E" },
  { tag: [t.propertyName, t.attributeName], color: "#7CB7E8" },
  { tag: [t.string, t.special(t.string)], color: "#7FC99B" },
  { tag: [t.number, t.integer, t.float], color: "#E2A66E" },
  { tag: [t.bool, t.null, t.atom], color: "#D493C3" },
  { tag: [t.comment, t.lineComment, t.blockComment], color: "#687285", fontStyle: "italic" },
  { tag: [t.tagName], color: "#E09F3E" },
  { tag: [t.punctuation, t.separator], color: "#8C95A6" },
  { tag: [t.variableName], color: "#DCE2EC" },
  { tag: [t.function(t.variableName)], color: "#E8C37D" },
]);

const YAML_SCHEMA_KEYS = [
  { label: "formatVersion", detail: '"1" — Required schema version', apply: 'formatVersion: "1"' },
  { label: "info", detail: "Metadata block (name, description, tags)", apply: "info:\n  name: " },
  { label: "request", detail: "HTTP request definition", apply: "request:\n  method: GET\n  url: " },
  { label: "method", detail: "HTTP method (GET, POST, PUT, PATCH, DELETE...)", apply: "method: GET" },
  { label: "url", detail: "Target URL (supports {{variable}})", apply: 'url: "{{base_url}}/"' },
  { label: "headers", detail: "Repeated-safe HTTP headers list", apply: "headers:\n  - key: Accept\n    value: application/json\n    enabled: true" },
  { label: "query", detail: "URL query parameters list", apply: "query:\n  - key: page\n    value: \"1\"\n    enabled: true" },
  { label: "auth", detail: "Authentication config (inherit, none, bearer, basic, api-key, oauth2...)", apply: "auth:\n  type: inherit" },
  { label: "body", detail: "Request body (none, json, xml, text, form-urlencoded, multipart, graphql)", apply: "body:\n  type: json\n  content: |-\n    {}" },
  { label: "settings", detail: "Timeout, redirect, TLS, and proxy settings", apply: "settings:\n  timeoutMs: 30000\n  followRedirects: true\n  validateCertificates: true" },
  { label: "variables", detail: "Scoped variables map (supports secret: true)", apply: "variables:\n  token:\n    secret: true\n    enabled: true" },
  { label: "scripts", detail: "Sandboxed QuickJS preRequest / postResponse scripts", apply: "scripts:\n  postResponse: |-\n    pm.test(\"Status is 200\", () => pm.response.to.have.status(200));" },
  { label: "tests", detail: "Declarative YAML assertions", apply: "tests:\n  - name: Status is 200\n    type: status\n    expected: 200\n    enabled: true" },
];

function makeCompletionSource(language: EditorLanguage, variables: string[]) {
  return (context: CompletionContext): CompletionResult | null => {
    // Variable autocomplete triggered by {{
    const varMatch = context.matchBefore(/\{\{[\w.-]*/);
    if (varMatch) {
      const builtIns = ["$uuid", "$uuidv7", "$timestamp", "$timestampMs", "$isoTimestamp", "$randomInt"];
      const options = [...variables, ...builtIns].map((name) => ({
        label: name,
        type: name.startsWith("$") ? "constant" : "variable",
        apply: `${name}}}`,
        detail: name.startsWith("$") ? "Dynamic variable" : "Environment/Collection variable",
      }));
      return { from: varMatch.from + 2, options, validFor: /^[\w.$-]*$/ };
    }

    if (language === "yaml") {
      const word = context.matchBefore(/^\s*[a-zA-Z_]*/);
      if (word && (context.explicit || word.text.trim().length > 0)) {
        const leading = word.text.match(/^\s*/)?.[0].length ?? 0;
        return {
          from: word.from + leading,
          options: YAML_SCHEMA_KEYS.map((k) => ({ ...k, type: "property" })),
          validFor: /^[a-zA-Z_]*$/,
        };
      }
    }
    return null;
  };
}

function getLangExtension(lang: EditorLanguage) {
  switch (lang) {
    case "yaml":
      return yaml();
    case "json":
      return json();
    case "xml":
      return xml();
    case "html":
      return html();
    case "javascript":
      return javascript();
    default:
      return [];
  }
}

export const CodeEditor: React.FC<CodeEditorProps> = ({
  value,
  onChange,
  language = "text",
  readOnly = false,
  lineNumbers: showLineNumbers = true,
  wordWrap = true,
  fontSize = 13,
  diagnostics,
  variables = [],
  className = "",
  onFormat,
}) => {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onChange);
  const onFormatRef = useRef(onFormat);
  const langComp = useRef(new Compartment());
  const readOnlyComp = useRef(new Compartment());
  const wrapComp = useRef(new Compartment());
  const gutterComp = useRef(new Compartment());

  onChangeRef.current = onChange;
  onFormatRef.current = onFormat;

  useEffect(() => {
    if (!hostRef.current) return;
    const state = EditorState.create({
      doc: value,
      extensions: [
        gutterComp.current.of(showLineNumbers ? [lineNumbers(), foldGutter()] : []),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        bracketMatching(),
        history(),
        highlightSelectionMatches(),
        lintGutter(),
        syntaxHighlighting(solarisHighlight),
        langComp.current.of(getLangExtension(language)),
        wrapComp.current.of(wordWrap ? EditorView.lineWrapping : []),
        readOnlyComp.current.of([
          EditorState.readOnly.of(readOnly),
          EditorView.editable.of(!readOnly),
        ]),
        autocompletion({ override: [makeCompletionSource(language, variables)] }),
        keymap.of([
          ...defaultKeymap,
          ...historyKeymap,
          ...searchKeymap,
          indentWithTab,
          {
            key: "Shift-Alt-f",
            run: () => {
              onFormatRef.current?.();
              return Boolean(onFormatRef.current);
            },
          },
        ]),
        EditorView.theme({
          "&": { height: "100%", fontSize: `${fontSize}px` },
          ".cm-scroller": { overflow: "auto", fontFamily: "var(--font-mono)" },
          ".cm-content": { padding: "8px 0" },
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !readOnly) {
            onChangeRef.current?.(update.state.doc.toString());
          }
        }),
      ],
    });
    const view = new EditorView({ state, parent: hostRef.current });
    viewRef.current = view;
    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, [language, readOnly, fontSize]);

  // Sync external value updates
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current !== value) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: value },
      });
    }
  }, [value]);

  // Sync word wrap & line numbers
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: [
        wrapComp.current.reconfigure(wordWrap ? EditorView.lineWrapping : []),
        gutterComp.current.reconfigure(showLineNumbers ? [lineNumbers(), foldGutter()] : []),
      ],
    });
  }, [wordWrap, showLineNumbers]);

  // Push Rust YAML validation diagnostics into CodeMirror lint gutter
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !diagnostics) return;
    const doc = view.state.doc;
    const cmDiags: Diagnostic[] = diagnostics.map((d) => {
      const lineNum = Math.max(1, Math.min(doc.lines, d.line ?? 1));
      const line = doc.line(lineNum);
      const from = Math.min(line.to, line.from + Math.max(0, (d.column ?? 1) - 1));
      const to = Math.max(from, line.to);
      return {
        from,
        to,
        severity: d.severity,
        message: `[${d.code}] ${d.message}`,
      };
    });
    view.dispatch(setDiagnostics(view.state, cmDiags));
  }, [diagnostics]);

  return <div ref={hostRef} className={`w-full h-full overflow-hidden select-text ${className}`} />;
};

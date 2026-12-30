export type DiagnosticSeverity = "error" | "warning" | "info";

export interface YamlDiagnostic {
  severity: DiagnosticSeverity;
  code: string;
  message: string;
  line: number | null;
  column: number | null;
  path: string | null;
}

export interface VariableEntry {
  value?: string | null;
  secret: boolean;
  enabled: boolean;
  description?: string | null;
}

export interface HeaderEntry {
  key: string;
  value: string;
  enabled: boolean;
  description?: string | null;
}

export interface QueryParam {
  key: string;
  value: string;
  enabled: boolean;
  description?: string | null;
}

export interface FormField {
  key: string;
  value: string;
  fieldType: "text" | "file";
  enabled: boolean;
  contentType?: string | null;
}

export type RequestBody =
  | { type: "none" }
  | { type: "json"; content: string }
  | { type: "xml"; content: string }
  | { type: "text"; content: string }
  | { type: "html"; content: string }
  | { type: "javascript"; content: string }
  | { type: "raw"; content: string; contentType?: string | null }
  | { type: "form-urlencoded"; fields: FormField[] }
  | { type: "multipart"; fields: FormField[] }
  | { type: "binary"; filePath: string; contentType?: string | null }
  | { type: "graphql"; query: string; variables?: string | null; operationName?: string | null };

export interface ProxyConfig {
  enabled: boolean;
  protocol: string;
  host: string;
  port: number;
  username?: string | null;
  password?: string | null;
  bypass: string[];
}

export interface RequestSettings {
  timeoutMs: number;
  followRedirects: boolean;
  validateCertificates: boolean;
  maxRedirects: number;
  caCertPath?: string | null;
  clientCertPath?: string | null;
  clientKeyPath?: string | null;
  proxy?: ProxyConfig | null;
}

export type AuthConfig =
  | { type: "inherit" }
  | { type: "none" }
  | { type: "basic"; username: string; password: string }
  | { type: "bearer"; token: string; prefix: string }
  | { type: "api-key"; key: string; value: string; addTo: "header" | "query" }
  | { type: "digest"; username: string; password: string; realm?: string | null; algorithm?: string | null }
  | {
      type: "oauth2";
      grantType: string;
      authUrl?: string | null;
      tokenUrl: string;
      clientId: string;
      clientSecret?: string | null;
      redirectUri?: string | null;
      scope?: string | null;
      usePkce: boolean;
      accessToken?: string | null;
      refreshToken?: string | null;
      expiresAt?: number | null;
    }
  | { type: "custom-header"; headers: HeaderEntry[] }
  | { type: "profile"; name: string };

export interface TestAssertion {
  name: string;
  type: "status" | "header" | "json-path" | "body-contains" | "body-equals" | "response-time-lt";
  target?: string | null;
  expected: unknown;
  enabled: boolean;
}

export interface ScriptsConfig {
  preRequest?: string | null;
  postResponse?: string | null;
}

export interface InfoBlock {
  name: string;
  description?: string | null;
  version?: string | null;
  tags?: string[];
}

export interface FolderRef {
  name: string;
  path: string;
}

export interface CollectionFile {
  formatVersion: string;
  info: InfoBlock;
  settings: RequestSettings;
  variables: Record<string, VariableEntry>;
  auth?: AuthConfig | null;
  headers: HeaderEntry[];
  scripts?: ScriptsConfig | null;
  tests: TestAssertion[];
  environments: string[];
  folders: FolderRef[];
}

export interface SavedExample {
  name: string;
  status: number;
  statusText: string;
  headers: HeaderEntry[];
  body: string;
  contentType?: string | null;
}

export interface RequestDefinition {
  method: string;
  url: string;
  headers: HeaderEntry[];
  query: QueryParam[];
  auth: AuthConfig;
  body: RequestBody;
}

export interface RequestFile {
  formatVersion: string;
  info: InfoBlock;
  request: RequestDefinition;
  settings?: RequestSettings | null;
  variables?: Record<string, VariableEntry>;
  scripts?: ScriptsConfig | null;
  tests?: TestAssertion[];
  examples?: SavedExample[];
}

export interface EnvironmentFile {
  formatVersion: string;
  name: string;
  description?: string | null;
  variables: Record<string, VariableEntry>;
}

export interface AuthProfileFile {
  formatVersion: string;
  name: string;
  description?: string | null;
  auth: AuthConfig;
}

export interface CollectionTreeNode {
  id: string;
  name: string;
  nodeType: "collection" | "folder" | "request";
  path: string;
  absolutePath: string;
  method?: string | null;
  url?: string | null;
  fileHash?: string | null;
  children: CollectionTreeNode[];
}

export interface LoadedEnvironment {
  id: string;
  filePath: string;
  fileHash: string;
  data: EnvironmentFile;
  rawYaml: string;
}

export interface LoadedAuthProfile {
  id: string;
  filePath: string;
  fileHash: string;
  data: AuthProfileFile;
  rawYaml: string;
}

export interface LoadedRequestSummary {
  path: string;
  absolutePath: string;
  name: string;
  method: string;
  url: string;
  tags: string[];
  fileHash: string;
}

export interface LoadedCollection {
  id: string;
  rootPath: string;
  config: CollectionFile;
  rawYaml: string;
  fileHash: string;
  tree: CollectionTreeNode[];
  environments: LoadedEnvironment[];
  authProfiles: LoadedAuthProfile[];
  requests: LoadedRequestSummary[];
  warnings: string[];
}

export interface LoadedRequest {
  collectionRoot: string;
  filePath: string;
  relativePath: string;
  fileHash: string;
  data: RequestFile;
  rawYaml: string;
}

export interface ResponseTiming {
  totalMs: number;
  ttfbMs: number;
  downloadMs: number;
  dnsMs?: number | null;
  connectMs?: number | null;
  tlsMs?: number | null;
}

export interface RedirectHop {
  status: number;
  url: string;
  location?: string | null;
}

export interface TestResult {
  name: string;
  passed: boolean;
  message?: string | null;
  durationMs: number;
}

export interface ConsoleEntry {
  level: string;
  message: string;
}

export interface ResolvedRequestPreview {
  method: string;
  url: string;
  headers: HeaderEntry[];
  bodyPreview?: string | null;
  missingVariables: string[];
}

export interface CookieRecord {
  id: string;
  name: string;
  value: string;
  domain: string;
  path: string;
  expires?: number | null;
  httpOnly: boolean;
  secure: boolean;
  sameSite?: string | null;
}

export interface HttpResponse {
  requestId: string;
  status: number;
  statusText: string;
  version: string;
  headers: HeaderEntry[];
  cookies: CookieRecord[];
  contentType?: string | null;
  sizeBytes: number;
  bodyText?: string | null;
  bodyBase64?: string | null;
  isBinary: boolean;
  truncated: boolean;
  effectiveUrl: string;
  redirects: RedirectHop[];
  timing: ResponseTiming;
  resolvedRequest: ResolvedRequestPreview;
  testResults: TestResult[];
  consoleLogs: ConsoleEntry[];
  envUpdates: Record<string, string | null>;
  tlsWarning?: string | null;
}

export interface HistoryEntry {
  id: string;
  workspaceId?: string | null;
  collectionRoot?: string | null;
  requestPath?: string | null;
  method: string;
  url: string;
  status?: number | null;
  statusText?: string | null;
  durationMs: number;
  sizeBytes: number;
  timestamp: number;
  requestHeadersJson: string;
  requestBody?: string | null;
  responseHeadersJson: string;
  responseBody?: string | null;
  error?: string | null;
}

export interface WorkspaceRecord {
  id: string;
  name: string;
  description?: string | null;
  collectionPaths: string[];
  activeCollectionRoot?: string | null;
  activeEnvironment?: string | null;
  updatedAt: number;
}

export interface AppSettings {
  theme: "dark" | "light" | "system";
  accentColor: string;
  editorFont: string;
  editorFontSize: number;
  editorLineNumbers: boolean;
  editorWordWrap: boolean;
  editorTabSize: number;
  editorAutocomplete: boolean;
  autosave: boolean;
  defaultTimeoutMs: number;
  followRedirects: boolean;
  validateCertificates: boolean;
  maxRedirects: number;
  maxResponseBytes: number;
  globalProxy: ProxyConfig;
  defaultHeaders: HeaderEntry[];
  historyRetentionDays: number;
  historyMaxEntries: number;
  historyExcludeSensitive: boolean;
  historySaveResponseBody: boolean;
  defaultCollectionDir?: string | null;
  updateChecksEnabled: boolean;
  telemetryEnabled: boolean;
  shortcuts: Record<string, string>;
}

export interface ImportReport {
  format: string;
  collectionName: string;
  requestsImported: number;
  foldersCreated: number;
  environmentsImported: number;
  warnings: string[];
  outputPath: string;
}

export interface RunnerItemResult {
  requestPath: string;
  requestName: string;
  method: string;
  url: string;
  status?: number | null;
  durationMs: number;
  sizeBytes: number;
  testResults: TestResult[];
  passed: boolean;
  error?: string | null;
}

export interface CollectionRunReport {
  collectionName: string;
  environment?: string | null;
  totalRequests: number;
  passedRequests: number;
  failedRequests: number;
  totalTests: number;
  passedTests: number;
  failedTests: number;
  totalDurationMs: number;
  items: RunnerItemResult[];
}

export interface WsEvent {
  sessionId: string;
  direction: "sent" | "received" | "system";
  messageType: string;
  data: string;
  timestamp: number;
}

export interface JwtDecodeResult {
  header: unknown;
  payload: unknown;
  signature: string;
  algorithm?: string | null;
  expiresAt?: string | null;
  isExpired?: boolean | null;
  signatureVerified?: boolean | null;
  note: string;
}

export interface HashResult {
  md5: string;
  sha1: string;
  sha256: string;
  sha512: string;
}

export interface TimestampInfo {
  unixSeconds: number;
  unixMillis: number;
  isoUtc: string;
  rfc2822: string;
}

export interface RegexMatchResult {
  start: number;
  end: number;
  text: string;
  groups: (string | null)[];
}

export interface JsonDiffEntry {
  path: string;
  kind: "added" | "removed" | "changed";
  left: unknown;
  right: unknown;
}

export interface PkcePair {
  codeVerifier: string;
  codeChallenge: string;
  method: string;
  state: string;
}

export interface OAuthTokenResponse {
  accessToken: string;
  tokenType?: string | null;
  expiresIn?: number | null;
  expiresAt?: number | null;
  refreshToken?: string | null;
  scope?: string | null;
}

export type ActiveView =
  | "collections"
  | "environments"
  | "auth"
  | "history"
  | "cookies"
  | "websocket"
  | "runner"
  | "toolbox"
  | "import-export"
  | "settings";

export interface OpenTab {
  id: string;
  title: string;
  collectionRoot?: string | null;
  relativePath?: string | null;
  fileHash?: string | null;
  request: RequestFile;
  rawYaml: string;
  dirty: boolean;
  sending: boolean;
  activeRequestId?: string | null;
  conflictDetected?: boolean;
  response?: HttpResponse | null;
  error?: string | null;
  activeSubTab: "params" | "headers" | "body" | "auth" | "scripts" | "tests" | "settings" | "yaml";
  activeRespTab: "pretty" | "raw" | "preview" | "headers" | "cookies" | "tests" | "timing" | "request" | "examples";
}

export function methodColor(method: string): string {
  switch (method.toUpperCase()) {
    case "GET":
      return "var(--method-get)";
    case "POST":
      return "var(--method-post)";
    case "PUT":
      return "var(--method-put)";
    case "PATCH":
      return "var(--method-patch)";
    case "DELETE":
      return "var(--method-delete)";
    case "HEAD":
      return "var(--method-head)";
    case "OPTIONS":
      return "var(--method-options)";
    default:
      return "var(--method-trace)";
  }
}

export function shortMethodLabel(method: string): string {
  switch (method.toUpperCase()) {
    case "DELETE":
      return "DEL";
    case "OPTIONS":
      return "OPT";
    case "PATCH":
      return "PTCH";
    default:
      return method.toUpperCase().slice(0, 5);
  }
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function createBlankRequest(name = "New Request", method = "GET", url = ""): RequestFile {
  return {
    formatVersion: "1",
    info: { name, description: "", tags: [] },
    request: {
      method,
      url,
      headers: [],
      query: [],
      auth: { type: "inherit" },
      body: { type: "none" },
    },
    tests: [],
    variables: {},
  };
}

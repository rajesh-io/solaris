import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  AuthProfileFile,
  CollectionFile,
  CollectionRunReport,
  CookieRecord,
  EnvironmentFile,
  HashResult,
  HeaderEntry,
  HistoryEntry,
  HttpResponse,
  ImportReport,
  JsonDiffEntry,
  JwtDecodeResult,
  LoadedAuthProfile,
  LoadedCollection,
  LoadedEnvironment,
  LoadedRequest,
  OAuthTokenResponse,
  PkcePair,
  RegexMatchResult,
  RequestFile,
  TimestampInfo,
  VariableEntry,
  WorkspaceRecord,
  WsEvent,
  YamlDiagnostic,
} from "@/types/solaris";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface AppPaths {
  dataDir: string;
  collectionsDir: string;
  dbPath: string;
}

export interface CollectionChangedEvent {
  collectionRoot: string;
  paths: string[];
  kind: string;
}

/**
 * Typed IPC gateway to the Rust `solaris-core` backend.
 * NOTE: HTTP requests NEVER use browser `fetch`; every API execution runs in Rust via `cmd_execute_request`.
 */
export const ipc = {
  getAppPaths: () => invoke<AppPaths>("get_app_paths"),
  ensureSampleCollection: () => invoke<LoadedCollection>("ensure_sample_collection"),

  // Collections & FS
  createCollection: (parentDir: string, name: string, description: string, includeGitignore: boolean) =>
    invoke<LoadedCollection>("cmd_create_collection", { parentDir, name, description, includeGitignore }),
  loadCollection: (rootPath: string) => invoke<LoadedCollection>("cmd_load_collection", { rootPath }),
  unwatchCollection: (rootPath: string) => invoke<void>("cmd_unwatch_collection", { rootPath }),
  saveCollectionConfig: (rootPath: string, config: CollectionFile, expectedHash?: string | null) =>
    invoke<string>("cmd_save_collection_config", { rootPath, config, expectedHash }),
  createFolder: (collectionRoot: string, parentRelPath: string | null, name: string) =>
    invoke<string>("cmd_create_folder", { collectionRoot, parentRelPath, name }),
  createRequest: (
    collectionRoot: string,
    folderRelPath: string | null,
    name: string,
    method: string,
    url: string,
  ) => invoke<LoadedRequest>("cmd_create_request", { collectionRoot, folderRelPath, name, method, url }),
  loadRequest: (collectionRoot: string, relativePath: string) =>
    invoke<LoadedRequest>("cmd_load_request", { collectionRoot, relativePath }),
  saveRequest: (
    collectionRoot: string,
    relativePath: string,
    request: RequestFile,
    expectedHash?: string | null,
  ) => invoke<LoadedRequest>("cmd_save_request", { collectionRoot, relativePath, request, expectedHash }),
  saveRawYaml: (
    collectionRoot: string,
    relativePath: string,
    rawYaml: string,
    expectedHash?: string | null,
  ) => invoke<string>("cmd_save_raw_yaml", { collectionRoot, relativePath, rawYaml, expectedHash }),
  duplicateRequest: (collectionRoot: string, relativePath: string) =>
    invoke<LoadedRequest>("cmd_duplicate_request", { collectionRoot, relativePath }),
  deleteEntry: (collectionRoot: string, relativePath: string) =>
    invoke<void>("cmd_delete_entry", { collectionRoot, relativePath }),
  moveEntry: (collectionRoot: string, fromRel: string, toRel: string) =>
    invoke<string>("cmd_move_entry", { collectionRoot, fromRel, toRel }),

  // YAML Engine
  validateYaml: (yaml: string, kind: string) =>
    invoke<YamlDiagnostic[]>("cmd_validate_yaml", { yaml, kind }),
  formatYaml: (yaml: string) => invoke<string>("cmd_format_yaml", { yaml }),
  migrateYaml: (yaml: string) => invoke<[string, string[]]>("cmd_migrate_yaml", { yaml }),
  parseRequestYaml: (yaml: string) => invoke<RequestFile>("cmd_parse_request_yaml", { yaml }),
  parseCollectionYaml: (yaml: string) => invoke<CollectionFile>("cmd_parse_collection_yaml", { yaml }),
  parseEnvironmentYaml: (yaml: string) => invoke<EnvironmentFile>("cmd_parse_environment_yaml", { yaml }),

  // Envs, Auth Profiles & Secrets
  saveEnvironment: (
    collectionRoot: string,
    envId: string,
    environment: EnvironmentFile,
    expectedHash?: string | null,
  ) => invoke<LoadedEnvironment>("cmd_save_environment", { collectionRoot, envId, environment, expectedHash }),
  saveAuthProfile: (
    collectionRoot: string,
    profileId: string,
    profile: AuthProfileFile,
    expectedHash?: string | null,
  ) => invoke<LoadedAuthProfile>("cmd_save_auth_profile", { collectionRoot, profileId, profile, expectedHash }),
  setSecret: (collectionRoot: string, envName: string | null, key: string, value: string) =>
    invoke<void>("cmd_set_secret", { collectionRoot, envName, key, value }),
  getSecretExists: (collectionRoot: string, envName: string | null, key: string) =>
    invoke<boolean>("cmd_get_secret_exists", { collectionRoot, envName, key }),
  revealSecret: (collectionRoot: string, envName: string | null, key: string) =>
    invoke<string | null>("cmd_reveal_secret", { collectionRoot, envName, key }),
  deleteSecret: (collectionRoot: string, envName: string | null, key: string) =>
    invoke<void>("cmd_delete_secret", { collectionRoot, envName, key }),

  // HTTP Execution & Collection Runner
  executeRequest: (input: {
    requestId: string;
    collectionRoot?: string | null;
    requestPath?: string | null;
    environmentName?: string | null;
    workspaceId?: string | null;
    request: RequestFile;
    globalVariables?: Record<string, VariableEntry>;
  }) => invoke<HttpResponse>("cmd_execute_request", { input }),
  cancelRequest: (requestId: string) => invoke<boolean>("cmd_cancel_request", { requestId }),
  runCollection: (collectionRoot: string, environmentName?: string | null) =>
    invoke<CollectionRunReport>("cmd_run_collection", { collectionRoot, environmentName }),

  // SQLite Storage
  listHistory: (search?: string, method?: string, limit?: number) =>
    invoke<HistoryEntry[]>("cmd_list_history", { search, method, limit }),
  clearHistory: () => invoke<void>("cmd_clear_history"),
  deleteHistoryEntry: (id: string) => invoke<void>("cmd_delete_history_entry", { id }),
  listCookies: (domain?: string) => invoke<CookieRecord[]>("cmd_list_cookies", { domain }),
  upsertCookie: (cookie: CookieRecord) => invoke<void>("cmd_upsert_cookie", { cookie }),
  deleteCookie: (id: string) => invoke<void>("cmd_delete_cookie", { id }),
  clearCookies: () => invoke<void>("cmd_clear_cookies"),
  getSettings: () => invoke<AppSettings>("cmd_get_settings"),
  saveSettings: (settings: AppSettings) => invoke<void>("cmd_save_settings", { settings }),
  getKv: (key: string) => invoke<string | null>("cmd_get_kv", { key }),
  setKv: (key: string, value: string) => invoke<void>("cmd_set_kv", { key, value }),
  listWorkspaces: () => invoke<WorkspaceRecord[]>("cmd_list_workspaces"),
  upsertWorkspace: (ws: WorkspaceRecord) => invoke<void>("cmd_upsert_workspace", { ws }),
  deleteWorkspace: (id: string) => invoke<void>("cmd_delete_workspace", { id }),

  // OAuth 2.0 + PKCE
  generatePkce: () => invoke<PkcePair>("cmd_generate_pkce"),
  buildOauthUrl: (
    authUrl: string,
    clientId: string,
    redirectUri: string,
    scope: string | null,
    pkce: PkcePair | null,
  ) => invoke<string>("cmd_build_oauth_url", { authUrl, clientId, redirectUri, scope, pkce }),
  exchangeOauthToken: (tokenUrl: string, params: [string, string][], validateCertificates: boolean) =>
    invoke<OAuthTokenResponse>("cmd_exchange_oauth_token", { tokenUrl, params, validateCertificates }),

  // Import / Export
  parseCurl: (curl: string) => invoke<[RequestFile, string[]]>("cmd_parse_curl", { curl }),
  exportCurl: (request: RequestFile) => invoke<string>("cmd_export_curl", { request }),
  importPostmanCollection: (jsonText: string, outputParent: string) =>
    invoke<ImportReport>("cmd_import_postman_collection", { jsonText, outputParent }),
  importPostmanEnvironment: (jsonText: string, collectionRoot: string) =>
    invoke<ImportReport>("cmd_import_postman_environment", { jsonText, collectionRoot }),
  importOpenApi: (specText: string, outputParent: string) =>
    invoke<ImportReport>("cmd_import_openapi", { specText, outputParent }),
  importBruno: (brunoDir: string, outputParent: string) =>
    invoke<ImportReport>("cmd_import_bruno", { brunoDir, outputParent }),
  exportPostmanJson: (collectionRoot: string) =>
    invoke<string>("cmd_export_postman_json", { collectionRoot }),
  exportOpenApiYaml: (collectionRoot: string) =>
    invoke<string>("cmd_export_openapi_yaml", { collectionRoot }),

  // GraphQL & WebSockets
  getGraphqlIntrospectionQuery: () => invoke<string>("cmd_get_graphql_introspection_query"),
  wsConnect: (sessionId: string, url: string, headers: HeaderEntry[]) =>
    invoke<void>("cmd_ws_connect", { sessionId, url, headers }),
  wsSendText: (sessionId: string, message: string) =>
    invoke<void>("cmd_ws_send_text", { sessionId, message }),
  wsDisconnect: (sessionId: string) => invoke<void>("cmd_ws_disconnect", { sessionId }),

  // Local Developer Toolbox
  formatJson: (input: string) => invoke<string>("cmd_util_format_json", { input }),
  minifyJson: (input: string) => invoke<string>("cmd_util_minify_json", { input }),
  diffJson: (left: string, right: string) => invoke<JsonDiffEntry[]>("cmd_util_diff_json", { left, right }),
  evalJsonPath: (json: string, expr: string) => invoke<unknown[]>("cmd_util_json_path", { json, expr }),
  decodeJwt: (token: string, hmacSecret?: string) =>
    invoke<JwtDecodeResult>("cmd_util_decode_jwt", { token, hmacSecret }),
  base64Encode: (input: string) => invoke<string>("cmd_util_base64_encode", { input }),
  base64Decode: (input: string) => invoke<string>("cmd_util_base64_decode", { input }),
  urlEncode: (input: string) => invoke<string>("cmd_util_url_encode", { input }),
  urlDecode: (input: string) => invoke<string>("cmd_util_url_decode", { input }),
  generateUuid: (version: "v4" | "v7" = "v4") => invoke<string>("cmd_util_uuid", { version }),
  computeHashes: (input: string) => invoke<HashResult>("cmd_util_hashes", { input }),
  convertTimestamp: (input: string) => invoke<TimestampInfo>("cmd_util_timestamp", { input }),
  testRegex: (pattern: string, text: string) =>
    invoke<RegexMatchResult[]>("cmd_util_regex", { pattern, text }),

  // Files
  saveTextFile: (path: string, content: string) => invoke<void>("cmd_save_text_file", { path, content }),
  readTextFile: (path: string) => invoke<string>("cmd_read_text_file", { path }),

  // Events
  onCollectionChanged: (cb: (ev: CollectionChangedEvent) => void): Promise<UnlistenFn> =>
    listen<CollectionChangedEvent>("solaris://collection-changed", (e) => cb(e.payload)),
  onWsEvent: (cb: (ev: WsEvent) => void): Promise<UnlistenFn> =>
    listen<WsEvent>("solaris://ws-event", (e) => cb(e.payload)),
};

use crate::state::AppState;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use solaris_core::YamlDiagnostic;
use solaris_core::auth::{
    OAuthTokenResponse, PkcePair, build_oauth_authorization_url, exchange_oauth2_token,
    generate_pkce_pair, resolve_effective_auth,
};
use solaris_core::collections::{
    create_collection, create_folder, create_request, delete_entry, duplicate_request,
    load_collection, load_request, merge_inherited_headers, move_entry, resolve_folder_chain,
    save_auth_profile, save_collection_config, save_environment, save_raw_yaml, save_request,
};
use solaris_core::exporters::{export_curl, export_openapi_json, export_postman_json};
use solaris_core::graphql::INTROSPECTION_QUERY;
use solaris_core::http::execute_request;
use solaris_core::importers::{
    import_bruno_collection, import_openapi, import_postman_collection, import_postman_environment,
    parse_curl,
};
use solaris_core::models::{
    AppSettings, AuthConfig, AuthProfileFile, CollectionFile, CollectionRunReport, CookieRecord,
    EnvironmentFile, HistoryEntry, HttpResponse, ImportReport, LoadedAuthProfile, LoadedCollection,
    LoadedEnvironment, LoadedRequest, RequestFile, RequestSettings, RunnerItemResult,
    VariableEntry, WorkspaceRecord,
};
use solaris_core::scripting::{execute_js_sandbox, run_declarative_tests};
use solaris_core::security::{redact_headers, secret_scope};
use solaris_core::utils::{
    HashResult, JsonDiffEntry, JwtDecodeResult, RegexMatchResult, TimestampInfo, base64_decode,
    base64_encode, compute_hashes, convert_timestamp, decode_jwt, diff_json, eval_json_path,
    format_json, generate_uuid, minify_json, test_regex, url_decode, url_encode,
};
use solaris_core::variables::VariableContext;
use solaris_core::yaml::{
    format_yaml_preserving_comments, json_to_yaml, migrate_yaml_to_current, parse_collection,
    parse_environment, parse_request, validate_yaml,
};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};

type CmdResult<T> = Result<T, String>;

fn err_str<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ============================================================
// App Info & Bootstrap
// ============================================================

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPaths {
    pub data_dir: String,
    pub collections_dir: String,
    pub db_path: String,
}

#[tauri::command]
pub fn get_app_paths(state: State<'_, AppState>) -> AppPaths {
    AppPaths {
        data_dir: state.data_dir.display().to_string(),
        collections_dir: state.data_dir.join("collections").display().to_string(),
        db_path: state.data_dir.join("solaris.db").display().to_string(),
    }
}

#[tauri::command]
pub fn ensure_sample_collection(state: State<'_, AppState>) -> CmdResult<LoadedCollection> {
    let sample_dir = state.data_dir.join("collections").join("solaris-demo-api");
    if sample_dir.join("collection.yaml").exists() {
        return load_collection(&sample_dir).map_err(err_str);
    }
    let parent = state.data_dir.join("collections");
    create_collection(
        &parent,
        "SOLARIS Demo API",
        "Starter YAML-native API collection — edit any file in VS Code or SOLARIS.",
        true,
    )
    .map_err(err_str)
}

// ============================================================
// Collections & Filesystem
// ============================================================

#[tauri::command]
pub fn cmd_create_collection(
    parent_dir: String,
    name: String,
    description: String,
    include_gitignore: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<LoadedCollection> {
    let col = create_collection(
        Path::new(&parent_dir),
        &name,
        &description,
        include_gitignore,
    )
    .map_err(err_str)?;
    state.watcher.watch(app, col.root_path.clone());
    Ok(col)
}

#[tauri::command]
pub fn cmd_load_collection(
    root_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<LoadedCollection> {
    let col = load_collection(Path::new(&root_path)).map_err(err_str)?;
    state.watcher.watch(app, col.root_path.clone());
    Ok(col)
}

#[tauri::command]
pub fn cmd_unwatch_collection(root_path: String, state: State<'_, AppState>) {
    state.watcher.unwatch(&root_path);
}

#[tauri::command]
pub fn cmd_save_collection_config(
    root_path: String,
    config: CollectionFile,
    expected_hash: Option<String>,
) -> CmdResult<String> {
    save_collection_config(Path::new(&root_path), &config, expected_hash.as_deref())
        .map_err(err_str)
}

#[tauri::command]
pub fn cmd_create_folder(
    collection_root: String,
    parent_rel_path: Option<String>,
    name: String,
) -> CmdResult<String> {
    create_folder(
        Path::new(&collection_root),
        parent_rel_path.as_deref(),
        &name,
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_create_request(
    collection_root: String,
    folder_rel_path: Option<String>,
    name: String,
    method: String,
    url: String,
) -> CmdResult<LoadedRequest> {
    create_request(
        Path::new(&collection_root),
        folder_rel_path.as_deref(),
        &name,
        &method,
        &url,
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_load_request(
    collection_root: String,
    relative_path: String,
) -> CmdResult<LoadedRequest> {
    load_request(Path::new(&collection_root), &relative_path).map_err(err_str)
}

#[tauri::command]
pub fn cmd_save_request(
    collection_root: String,
    relative_path: String,
    request: RequestFile,
    expected_hash: Option<String>,
) -> CmdResult<LoadedRequest> {
    save_request(
        Path::new(&collection_root),
        &relative_path,
        &request,
        expected_hash.as_deref(),
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_save_raw_yaml(
    collection_root: String,
    relative_path: String,
    raw_yaml: String,
    expected_hash: Option<String>,
) -> CmdResult<String> {
    save_raw_yaml(
        Path::new(&collection_root),
        &relative_path,
        &raw_yaml,
        expected_hash.as_deref(),
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_duplicate_request(
    collection_root: String,
    relative_path: String,
) -> CmdResult<LoadedRequest> {
    duplicate_request(Path::new(&collection_root), &relative_path).map_err(err_str)
}

#[tauri::command]
pub fn cmd_delete_entry(collection_root: String, relative_path: String) -> CmdResult<()> {
    delete_entry(Path::new(&collection_root), &relative_path).map_err(err_str)
}

#[tauri::command]
pub fn cmd_move_entry(
    collection_root: String,
    from_rel: String,
    to_rel: String,
) -> CmdResult<String> {
    move_entry(Path::new(&collection_root), &from_rel, &to_rel).map_err(err_str)
}

// ============================================================
// YAML Engine (Validation, Formatting, Migration, Parsing)
// ============================================================

#[tauri::command]
pub fn cmd_validate_yaml(yaml: String, kind: String) -> Vec<YamlDiagnostic> {
    validate_yaml(&yaml, &kind)
}

#[tauri::command]
pub fn cmd_format_yaml(yaml: String) -> CmdResult<String> {
    format_yaml_preserving_comments(&yaml).map_err(err_str)
}

#[tauri::command]
pub fn cmd_migrate_yaml(yaml: String) -> CmdResult<(String, Vec<String>)> {
    migrate_yaml_to_current(&yaml).map_err(err_str)
}

#[tauri::command]
pub fn cmd_parse_request_yaml(yaml: String) -> CmdResult<RequestFile> {
    parse_request(&yaml).map_err(err_str)
}

#[tauri::command]
pub fn cmd_parse_collection_yaml(yaml: String) -> CmdResult<CollectionFile> {
    parse_collection(&yaml).map_err(err_str)
}

#[tauri::command]
pub fn cmd_parse_environment_yaml(yaml: String) -> CmdResult<EnvironmentFile> {
    parse_environment(&yaml).map_err(err_str)
}

// ============================================================
// Environments, Auth Profiles & Secrets (OS Keyring / DPAPI)
// ============================================================

#[tauri::command]
pub fn cmd_save_environment(
    collection_root: String,
    env_id: String,
    environment: EnvironmentFile,
    expected_hash: Option<String>,
) -> CmdResult<LoadedEnvironment> {
    save_environment(
        Path::new(&collection_root),
        &env_id,
        &environment,
        expected_hash.as_deref(),
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_save_auth_profile(
    collection_root: String,
    profile_id: String,
    profile: AuthProfileFile,
    expected_hash: Option<String>,
) -> CmdResult<LoadedAuthProfile> {
    save_auth_profile(
        Path::new(&collection_root),
        &profile_id,
        &profile,
        expected_hash.as_deref(),
    )
    .map_err(err_str)
}

#[tauri::command]
pub fn cmd_set_secret(
    collection_root: String,
    env_name: Option<String>,
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    let scope = secret_scope(&collection_root, env_name.as_deref());
    state
        .secrets
        .set_secret(&scope, &key, &value)
        .map_err(err_str)
}

#[tauri::command]
pub fn cmd_get_secret_exists(
    collection_root: String,
    env_name: Option<String>,
    key: String,
    state: State<'_, AppState>,
) -> CmdResult<bool> {
    let scope = secret_scope(&collection_root, env_name.as_deref());
    Ok(state
        .secrets
        .get_secret(&scope, &key)
        .map_err(err_str)?
        .map(|s| !s.is_empty())
        .unwrap_or(false))
}

#[tauri::command]
pub fn cmd_reveal_secret(
    collection_root: String,
    env_name: Option<String>,
    key: String,
    state: State<'_, AppState>,
) -> CmdResult<Option<String>> {
    let scope = secret_scope(&collection_root, env_name.as_deref());
    state.secrets.get_secret(&scope, &key).map_err(err_str)
}

#[tauri::command]
pub fn cmd_delete_secret(
    collection_root: String,
    env_name: Option<String>,
    key: String,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    let scope = secret_scope(&collection_root, env_name.as_deref());
    state.secrets.delete_secret(&scope, &key).map_err(err_str)
}

// ============================================================
// HTTP Request Execution & Cancellation
// ============================================================

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteRequestInput {
    pub request_id: String,
    pub collection_root: Option<String>,
    pub request_path: Option<String>,
    pub environment_name: Option<String>,
    pub workspace_id: Option<String>,
    pub request: RequestFile,
    #[serde(default)]
    pub global_variables: BTreeMap<String, VariableEntry>,
}

fn load_secrets_for_entries(
    state: &AppState,
    collection_root: Option<&str>,
    env_name: Option<&str>,
    entries: &[&BTreeMap<String, VariableEntry>],
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(root) = collection_root else {
        return map;
    };
    let env_scope = secret_scope(root, env_name);
    let col_scope = secret_scope(root, None);
    for table in entries {
        for (k, v) in *table {
            if v.secret {
                if let Ok(Some(val)) = state.secrets.get_secret(&env_scope, k) {
                    map.insert(k.clone(), val);
                } else if let Ok(Some(val)) = state.secrets.get_secret(&col_scope, k) {
                    map.insert(k.clone(), val);
                }
            }
        }
    }
    map
}

#[tauri::command]
pub async fn cmd_execute_request(
    input: ExecuteRequestInput,
    state: State<'_, AppState>,
) -> CmdResult<HttpResponse> {
    let app_settings = state.storage.get_settings().unwrap_or_default();

    // Load collection context if present
    let loaded_col = input
        .collection_root
        .as_deref()
        .and_then(|r| load_collection(Path::new(r)).ok());

    // Resolve ancestor folder.yaml inheritance chain (outermost → innermost)
    let folder_chain = match (
        input.collection_root.as_deref(),
        input.request_path.as_deref(),
    ) {
        (Some(root), Some(rel)) => resolve_folder_chain(Path::new(root), rel),
        _ => Default::default(),
    };

    let col_vars = loaded_col
        .as_ref()
        .map(|c| c.config.variables.clone())
        .unwrap_or_default();
    let folder_vars = folder_chain.variables;
    let env_vars = loaded_col
        .as_ref()
        .and_then(|c| {
            let target = input.environment_name.as_deref()?;
            c.environments
                .iter()
                .find(|e| e.id == target || e.data.name == target)
                .map(|e| e.data.variables.clone())
        })
        .unwrap_or_default();

    let resolved_secrets = load_secrets_for_entries(
        &state,
        input.collection_root.as_deref(),
        input.environment_name.as_deref(),
        &[&col_vars, &folder_vars, &env_vars, &input.request.variables],
    );

    let mut var_ctx = VariableContext::from_entries(
        &input.global_variables,
        &col_vars,
        &folder_vars,
        &env_vars,
        &input.request.variables,
        &resolved_secrets,
    );

    // Pre-request scripts (collection → folders → request, sandboxed QuickJS-NG)
    let mut pre_logs = Vec::new();
    let mut pre_env_updates = BTreeMap::new();
    let mut pre_scripts: Vec<String> = Vec::new();
    if let Some(col_pre) = loaded_col
        .as_ref()
        .and_then(|c| c.config.scripts.as_ref())
        .and_then(|s| s.pre_request.as_deref())
        .filter(|s| !s.trim().is_empty())
    {
        pre_scripts.push(col_pre.to_string());
    }
    pre_scripts.extend(folder_chain.pre_scripts);
    if let Some(req_pre) = input
        .request
        .scripts
        .as_ref()
        .and_then(|s| s.pre_request.as_deref())
        .filter(|s| !s.trim().is_empty())
    {
        pre_scripts.push(req_pre.to_string());
    }
    for pre in &pre_scripts {
        let flat = var_ctx.flattened();
        match execute_js_sandbox(
            pre,
            &flat,
            &input.request.request.method,
            &input.request.request.url,
            None,
            Some(2000),
        ) {
            Ok(out) => {
                pre_logs.extend(out.console_logs);
                for (k, v) in out.env_updates {
                    if let Some(ref val) = v {
                        var_ctx.script.insert(k.clone(), val.clone());
                    }
                    pre_env_updates.insert(k, v);
                }
                for (k, v) in out.var_updates {
                    if let Some(val) = v {
                        var_ctx.script.insert(k, val);
                    }
                }
                if let Some(err) = out.error {
                    pre_logs.push(solaris_core::ConsoleEntry {
                        level: "error".into(),
                        message: format!("Pre-request script error: {err}"),
                    });
                }
            }
            Err(e) => {
                pre_logs.push(solaris_core::ConsoleEntry {
                    level: "error".into(),
                    message: format!("Pre-request script aborted: {e}"),
                });
            }
        }
    }

    // Merge effective settings: request > collection > global app defaults
    let mut effective_settings = input
        .request
        .settings
        .clone()
        .or_else(|| loaded_col.as_ref().map(|c| c.config.settings.clone()))
        .unwrap_or_else(|| RequestSettings {
            timeout_ms: app_settings.default_timeout_ms,
            follow_redirects: app_settings.follow_redirects,
            validate_certificates: app_settings.validate_certificates,
            max_redirects: app_settings.max_redirects,
            proxy: if app_settings.global_proxy.enabled {
                Some(app_settings.global_proxy.clone())
            } else {
                None
            },
            ..Default::default()
        });
    if effective_settings.proxy.is_none() && app_settings.global_proxy.enabled {
        effective_settings.proxy = Some(app_settings.global_proxy.clone());
    }

    // Merge headers: collection → folders → request (duplicates preserved within same scope)
    let mut effective_request = input.request.clone();
    let col_headers = loaded_col
        .as_ref()
        .map(|c| c.config.headers.as_slice())
        .unwrap_or(&[]);
    effective_request.request.headers = merge_inherited_headers(
        col_headers,
        &folder_chain.headers,
        &input.request.request.headers,
    );

    // Build profile map for auth inheritance (request → folder → collection → profile)
    let mut profiles: HashMap<String, AuthProfileFile> = HashMap::new();
    if let Some(ref col) = loaded_col {
        for p in &col.auth_profiles {
            profiles.insert(p.id.clone(), p.data.clone());
            profiles.insert(p.data.name.clone(), p.data.clone());
        }
    }
    let col_auth = loaded_col.as_ref().and_then(|c| c.config.auth.as_ref());
    let effective_auth = resolve_effective_auth(
        &input.request.request.auth,
        folder_chain.auth.as_ref(),
        col_auth,
        &profiles,
    );

    let cancel_token = state.register_cancel(&input.request_id);
    let exec_result = execute_request(
        input.request_id.clone(),
        &effective_request,
        effective_auth,
        &effective_settings,
        &var_ctx,
        app_settings.max_response_bytes,
        cancel_token,
    )
    .await;
    state.clear_cancel(&input.request_id);

    match exec_result {
        Ok(mut resp) => {
            // Declarative YAML tests (collection → folders → request)
            let mut all_tests = loaded_col
                .as_ref()
                .map(|c| c.config.tests.clone())
                .unwrap_or_default();
            all_tests.extend(folder_chain.tests);
            all_tests.extend(input.request.tests.clone());
            let mut tests = run_declarative_tests(&all_tests, &resp);
            resp.console_logs.extend(pre_logs);
            resp.env_updates.extend(pre_env_updates);

            // Post-response scripts (collection → folders → request, sandboxed QuickJS-NG)
            let mut post_scripts: Vec<String> = Vec::new();
            if let Some(col_post) = loaded_col
                .as_ref()
                .and_then(|c| c.config.scripts.as_ref())
                .and_then(|s| s.post_response.as_deref())
                .filter(|s| !s.trim().is_empty())
            {
                post_scripts.push(col_post.to_string());
            }
            post_scripts.extend(folder_chain.post_scripts);
            if let Some(req_post) = input
                .request
                .scripts
                .as_ref()
                .and_then(|s| s.post_response.as_deref())
                .filter(|s| !s.trim().is_empty())
            {
                post_scripts.push(req_post.to_string());
            }
            for post in &post_scripts {
                let flat = var_ctx.flattened();
                match execute_js_sandbox(
                    post,
                    &flat,
                    &resp.resolved_request.method,
                    &resp.resolved_request.url,
                    Some(&resp),
                    Some(2000),
                ) {
                    Ok(out) => {
                        tests.extend(out.test_results);
                        resp.console_logs.extend(out.console_logs);
                        for (k, v) in &out.env_updates {
                            if let Some(val) = v {
                                var_ctx.script.insert(k.clone(), val.clone());
                            }
                        }
                        resp.env_updates.extend(out.env_updates);
                        if let Some(err) = out.error {
                            resp.console_logs.push(solaris_core::ConsoleEntry {
                                level: "error".into(),
                                message: format!("Post-response script error: {err}"),
                            });
                        }
                    }
                    Err(e) => {
                        resp.console_logs.push(solaris_core::ConsoleEntry {
                            level: "error".into(),
                            message: format!("Post-response script aborted: {e}"),
                        });
                    }
                }
            }
            resp.test_results = tests;

            // Persist cookies
            for c in &resp.cookies {
                let _ = state.storage.upsert_cookie(c);
            }

            // Persist history (respecting privacy settings!)
            let req_hdrs = if app_settings.history_exclude_sensitive {
                redact_headers(&input.request.request.headers)
            } else {
                input.request.request.headers.clone()
            };
            let resp_hdrs = if app_settings.history_exclude_sensitive {
                redact_headers(&resp.headers)
            } else {
                resp.headers.clone()
            };
            let hist_body = if app_settings.history_save_response_body {
                resp.body_text
                    .as_deref()
                    .map(|s| s.chars().take(16_384).collect::<String>())
            } else {
                None
            };
            let _ = state.storage.record_history(
                &HistoryEntry {
                    id: uuid::Uuid::new_v4().to_string(),
                    workspace_id: input.workspace_id,
                    collection_root: input.collection_root,
                    request_path: input.request_path,
                    method: resp.resolved_request.method.clone(),
                    url: resp.resolved_request.url.clone(),
                    status: Some(resp.status),
                    status_text: Some(resp.status_text.clone()),
                    duration_ms: resp.timing.total_ms,
                    size_bytes: resp.size_bytes,
                    timestamp: Utc::now().timestamp(),
                    request_headers_json: serde_json::to_string(&req_hdrs)
                        .unwrap_or_else(|_| "[]".into()),
                    request_body: resp.resolved_request.body_preview.clone(),
                    response_headers_json: serde_json::to_string(&resp_hdrs)
                        .unwrap_or_else(|_| "[]".into()),
                    response_body: hist_body,
                    error: None,
                },
                app_settings.history_retention_days,
                app_settings.history_max_entries,
            );

            Ok(resp)
        }
        Err(e) => {
            let msg = e.to_string();
            let _ = state.storage.record_history(
                &HistoryEntry {
                    id: uuid::Uuid::new_v4().to_string(),
                    workspace_id: input.workspace_id,
                    collection_root: input.collection_root,
                    request_path: input.request_path,
                    method: input.request.request.method.clone(),
                    url: input.request.request.url.clone(),
                    status: None,
                    status_text: None,
                    duration_ms: 0,
                    size_bytes: 0,
                    timestamp: Utc::now().timestamp(),
                    request_headers_json: "[]".into(),
                    request_body: None,
                    response_headers_json: "[]".into(),
                    response_body: None,
                    error: Some(msg.clone()),
                },
                app_settings.history_retention_days,
                app_settings.history_max_entries,
            );
            Err(msg)
        }
    }
}

#[tauri::command]
pub fn cmd_cancel_request(request_id: String, state: State<'_, AppState>) -> bool {
    state.cancel_request(&request_id)
}

#[tauri::command]
pub async fn cmd_run_collection(
    collection_root: String,
    environment_name: Option<String>,
    state: State<'_, AppState>,
) -> CmdResult<CollectionRunReport> {
    let col = load_collection(Path::new(&collection_root)).map_err(err_str)?;
    let app_settings = state.storage.get_settings().unwrap_or_default();
    let started = Instant::now();
    let env_vars = environment_name
        .as_deref()
        .and_then(|target| {
            col.environments
                .iter()
                .find(|e| e.id == target || e.data.name == target)
                .map(|e| e.data.variables.clone())
        })
        .unwrap_or_default();
    let resolved_secrets = load_secrets_for_entries(
        &state,
        Some(&collection_root),
        environment_name.as_deref(),
        &[&col.config.variables, &env_vars],
    );
    let mut var_ctx = VariableContext::from_entries(
        &BTreeMap::new(),
        &col.config.variables,
        &BTreeMap::new(),
        &env_vars,
        &BTreeMap::new(),
        &resolved_secrets,
    );
    let mut profiles: HashMap<String, AuthProfileFile> = HashMap::new();
    for p in &col.auth_profiles {
        profiles.insert(p.id.clone(), p.data.clone());
        profiles.insert(p.data.name.clone(), p.data.clone());
    }

    let mut items = Vec::new();
    let mut passed_requests = 0usize;
    let mut total_tests = 0usize;
    let mut passed_tests = 0usize;

    for summary in &col.requests {
        let req = match load_request(Path::new(&collection_root), &summary.path) {
            Ok(r) => r.data,
            Err(e) => {
                items.push(RunnerItemResult {
                    request_path: summary.path.clone(),
                    request_name: summary.name.clone(),
                    method: summary.method.clone(),
                    url: summary.url.clone(),
                    status: None,
                    duration_ms: 0,
                    size_bytes: 0,
                    test_results: Vec::new(),
                    passed: false,
                    error: Some(e.to_string()),
                });
                continue;
            }
        };
        let folder_chain = resolve_folder_chain(Path::new(&collection_root), &summary.path);
        let mut req_var_ctx = VariableContext::from_entries(
            &BTreeMap::new(),
            &col.config.variables,
            &folder_chain.variables,
            &env_vars,
            &req.variables,
            &resolved_secrets,
        );
        for (k, v) in &var_ctx.script {
            req_var_ctx.script.insert(k.clone(), v.clone());
        }
        let mut effective_req = req.clone();
        effective_req.request.headers = merge_inherited_headers(
            &col.config.headers,
            &folder_chain.headers,
            &req.request.headers,
        );
        let eff_auth = resolve_effective_auth(
            &req.request.auth,
            folder_chain.auth.as_ref(),
            col.config.auth.as_ref(),
            &profiles,
        );
        let eff_settings = req
            .settings
            .clone()
            .unwrap_or_else(|| col.config.settings.clone());
        let tok = tokio_util::sync::CancellationToken::new();
        match execute_request(
            uuid::Uuid::new_v4().to_string(),
            &effective_req,
            eff_auth,
            &eff_settings,
            &req_var_ctx,
            app_settings.max_response_bytes,
            tok,
        )
        .await
        {
            Ok(resp) => {
                let mut all_tests = col.config.tests.clone();
                all_tests.extend(folder_chain.tests);
                all_tests.extend(req.tests.clone());
                let mut tests = run_declarative_tests(&all_tests, &resp);
                let mut post_scripts: Vec<String> = Vec::new();
                if let Some(col_post) = col
                    .config
                    .scripts
                    .as_ref()
                    .and_then(|s| s.post_response.as_deref())
                    .filter(|s| !s.trim().is_empty())
                {
                    post_scripts.push(col_post.to_string());
                }
                post_scripts.extend(folder_chain.post_scripts);
                if let Some(req_post) = req
                    .scripts
                    .as_ref()
                    .and_then(|s| s.post_response.as_deref())
                    .filter(|s| !s.trim().is_empty())
                {
                    post_scripts.push(req_post.to_string());
                }
                for post in &post_scripts {
                    if let Ok(out) = execute_js_sandbox(
                        post,
                        &req_var_ctx.flattened(),
                        &resp.resolved_request.method,
                        &resp.resolved_request.url,
                        Some(&resp),
                        Some(2000),
                    ) {
                        tests.extend(out.test_results);
                        for (k, v) in out.env_updates {
                            if let Some(val) = v {
                                req_var_ctx.script.insert(k.clone(), val.clone());
                                var_ctx.script.insert(k, val);
                            }
                        }
                    }
                }
                let req_ok = resp.status < 400 && tests.iter().all(|t| t.passed);
                if req_ok {
                    passed_requests += 1;
                }
                total_tests += tests.len();
                passed_tests += tests.iter().filter(|t| t.passed).count();
                items.push(RunnerItemResult {
                    request_path: summary.path.clone(),
                    request_name: summary.name.clone(),
                    method: resp.resolved_request.method,
                    url: resp.resolved_request.url,
                    status: Some(resp.status),
                    duration_ms: resp.timing.total_ms,
                    size_bytes: resp.size_bytes,
                    test_results: tests,
                    passed: req_ok,
                    error: None,
                });
            }
            Err(e) => {
                items.push(RunnerItemResult {
                    request_path: summary.path.clone(),
                    request_name: summary.name.clone(),
                    method: req.request.method,
                    url: req.request.url,
                    status: None,
                    duration_ms: 0,
                    size_bytes: 0,
                    test_results: Vec::new(),
                    passed: false,
                    error: Some(e.to_string()),
                });
            }
        }
    }

    let total_requests = items.len();
    Ok(CollectionRunReport {
        collection_name: col.config.info.name,
        environment: environment_name,
        total_requests,
        passed_requests,
        failed_requests: total_requests.saturating_sub(passed_requests),
        total_tests,
        passed_tests,
        failed_tests: total_tests.saturating_sub(passed_tests),
        total_duration_ms: started.elapsed().as_millis() as u64,
        items,
    })
}

// ============================================================
// History, Workspaces, Cookies, Settings
// ============================================================

#[tauri::command]
pub fn cmd_list_history(
    search: Option<String>,
    method: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> CmdResult<Vec<HistoryEntry>> {
    state
        .storage
        .list_history(search.as_deref(), method.as_deref(), limit.unwrap_or(200))
        .map_err(err_str)
}

#[tauri::command]
pub fn cmd_clear_history(state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.clear_history().map_err(err_str)
}

#[tauri::command]
pub fn cmd_delete_history_entry(id: String, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.delete_history_entry(&id).map_err(err_str)
}

#[tauri::command]
pub fn cmd_list_cookies(
    domain: Option<String>,
    state: State<'_, AppState>,
) -> CmdResult<Vec<CookieRecord>> {
    state
        .storage
        .list_cookies(domain.as_deref())
        .map_err(err_str)
}

#[tauri::command]
pub fn cmd_upsert_cookie(cookie: CookieRecord, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.upsert_cookie(&cookie).map_err(err_str)
}

#[tauri::command]
pub fn cmd_delete_cookie(id: String, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.delete_cookie(&id).map_err(err_str)
}

#[tauri::command]
pub fn cmd_clear_cookies(state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.clear_cookies().map_err(err_str)
}

#[tauri::command]
pub fn cmd_get_settings(state: State<'_, AppState>) -> CmdResult<AppSettings> {
    state.storage.get_settings().map_err(err_str)
}

#[tauri::command]
pub fn cmd_save_settings(settings: AppSettings, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.save_settings(&settings).map_err(err_str)
}

#[tauri::command]
pub fn cmd_get_kv(key: String, state: State<'_, AppState>) -> CmdResult<Option<String>> {
    state.storage.get_kv(&key).map_err(err_str)
}

#[tauri::command]
pub fn cmd_set_kv(key: String, value: String, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.set_kv(&key, &value).map_err(err_str)
}

#[tauri::command]
pub fn cmd_list_workspaces(state: State<'_, AppState>) -> CmdResult<Vec<WorkspaceRecord>> {
    state.storage.list_workspaces().map_err(err_str)
}

#[tauri::command]
pub fn cmd_upsert_workspace(ws: WorkspaceRecord, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.upsert_workspace(&ws).map_err(err_str)
}

#[tauri::command]
pub fn cmd_delete_workspace(id: String, state: State<'_, AppState>) -> CmdResult<()> {
    state.storage.delete_workspace(&id).map_err(err_str)
}

// ============================================================
// OAuth 2.0 + PKCE
// ============================================================

#[tauri::command]
pub fn cmd_generate_pkce() -> PkcePair {
    generate_pkce_pair()
}

#[tauri::command]
pub fn cmd_build_oauth_url(
    auth_url: String,
    client_id: String,
    redirect_uri: String,
    scope: Option<String>,
    pkce: Option<PkcePair>,
) -> CmdResult<String> {
    build_oauth_authorization_url(
        &auth_url,
        &client_id,
        &redirect_uri,
        scope.as_deref(),
        pkce.as_ref(),
    )
    .map_err(err_str)
}

#[tauri::command]
pub async fn cmd_exchange_oauth_token(
    token_url: String,
    params: Vec<(String, String)>,
    validate_certificates: bool,
) -> CmdResult<OAuthTokenResponse> {
    let borrowed: Vec<(&str, &str)> = params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    exchange_oauth2_token(&token_url, &borrowed, validate_certificates)
        .await
        .map_err(err_str)
}

// ============================================================
// Import / Export
// ============================================================

#[tauri::command]
pub fn cmd_parse_curl(curl: String) -> CmdResult<(RequestFile, Vec<String>)> {
    parse_curl(&curl).map_err(err_str)
}

#[tauri::command]
pub fn cmd_export_curl(request: RequestFile) -> String {
    export_curl(&request, None)
}

#[tauri::command]
pub fn cmd_import_postman_collection(
    json_text: String,
    output_parent: String,
) -> CmdResult<ImportReport> {
    import_postman_collection(&json_text, Path::new(&output_parent)).map_err(err_str)
}

#[tauri::command]
pub fn cmd_import_postman_environment(
    json_text: String,
    collection_root: String,
) -> CmdResult<ImportReport> {
    import_postman_environment(&json_text, Path::new(&collection_root)).map_err(err_str)
}

#[tauri::command]
pub fn cmd_import_openapi(spec_text: String, output_parent: String) -> CmdResult<ImportReport> {
    import_openapi(&spec_text, Path::new(&output_parent)).map_err(err_str)
}

#[tauri::command]
pub fn cmd_import_bruno(bruno_dir: String, output_parent: String) -> CmdResult<ImportReport> {
    import_bruno_collection(Path::new(&bruno_dir), Path::new(&output_parent)).map_err(err_str)
}

#[tauri::command]
pub fn cmd_export_postman_json(collection_root: String) -> CmdResult<String> {
    let col = load_collection(Path::new(&collection_root)).map_err(err_str)?;
    let reqs: Vec<(String, RequestFile)> = col
        .requests
        .iter()
        .filter_map(|s| {
            load_request(Path::new(&collection_root), &s.path)
                .ok()
                .map(|r| (s.path.clone(), r.data))
        })
        .collect();
    export_postman_json(&col.config, &reqs).map_err(err_str)
}

#[tauri::command]
pub fn cmd_export_openapi_yaml(collection_root: String) -> CmdResult<String> {
    let col = load_collection(Path::new(&collection_root)).map_err(err_str)?;
    let reqs: Vec<(String, RequestFile)> = col
        .requests
        .iter()
        .filter_map(|s| {
            load_request(Path::new(&collection_root), &s.path)
                .ok()
                .map(|r| (s.path.clone(), r.data))
        })
        .collect();
    let json = export_openapi_json(&col.config, &reqs).map_err(err_str)?;
    let val: serde_json::Value = serde_json::from_str(&json).map_err(err_str)?;
    json_to_yaml(&val).map_err(err_str)
}

// ============================================================
// GraphQL & WebSockets
// ============================================================

#[tauri::command]
pub fn cmd_get_graphql_introspection_query() -> String {
    INTROSPECTION_QUERY.to_string()
}

#[tauri::command]
pub async fn cmd_ws_connect(
    session_id: String,
    url: String,
    headers: Vec<solaris_core::HeaderEntry>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    state
        .ws_manager
        .connect(session_id, url, headers, move |ev| {
            let _ = app.emit("solaris://ws-event", ev);
        })
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn cmd_ws_send_text(
    session_id: String,
    message: String,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    state
        .ws_manager
        .send_text(&session_id, message)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn cmd_ws_disconnect(session_id: String, state: State<'_, AppState>) -> CmdResult<()> {
    state
        .ws_manager
        .disconnect(&session_id)
        .await
        .map_err(err_str)
}

// ============================================================
// Local Developer Toolbox
// ============================================================

#[tauri::command]
pub fn cmd_util_format_json(input: String) -> CmdResult<String> {
    format_json(&input).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_minify_json(input: String) -> CmdResult<String> {
    minify_json(&input).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_diff_json(left: String, right: String) -> CmdResult<Vec<JsonDiffEntry>> {
    diff_json(&left, &right).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_json_path(json: String, expr: String) -> CmdResult<Vec<serde_json::Value>> {
    eval_json_path(&json, &expr).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_decode_jwt(
    token: String,
    hmac_secret: Option<String>,
) -> CmdResult<JwtDecodeResult> {
    decode_jwt(&token, hmac_secret.as_deref()).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_base64_encode(input: String) -> String {
    base64_encode(&input)
}

#[tauri::command]
pub fn cmd_util_base64_decode(input: String) -> CmdResult<String> {
    base64_decode(&input).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_url_encode(input: String) -> String {
    url_encode(&input)
}

#[tauri::command]
pub fn cmd_util_url_decode(input: String) -> CmdResult<String> {
    url_decode(&input).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_uuid(version: String) -> String {
    generate_uuid(&version)
}

#[tauri::command]
pub fn cmd_util_hashes(input: String) -> HashResult {
    compute_hashes(&input)
}

#[tauri::command]
pub fn cmd_util_timestamp(input: String) -> CmdResult<TimestampInfo> {
    convert_timestamp(&input).map_err(err_str)
}

#[tauri::command]
pub fn cmd_util_regex(pattern: String, text: String) -> CmdResult<Vec<RegexMatchResult>> {
    test_regex(&pattern, &text).map_err(err_str)
}

#[tauri::command]
pub fn cmd_save_text_file(path: String, content: String) -> CmdResult<()> {
    std::fs::write(&path, content).map_err(err_str)
}

#[tauri::command]
pub fn cmd_read_text_file(path: String) -> CmdResult<String> {
    std::fs::read_to_string(&path).map_err(err_str)
}

// Keep AuthConfig referenced for schema generation clarity
pub fn _check_auth(_a: &AuthConfig) {}

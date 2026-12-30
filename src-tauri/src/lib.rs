mod commands;
mod secrets;
mod state;
mod watcher;

use state::AppState;
use tracing_subscriber::EnvFilter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("solaris=info")),
        )
        .with_target(false)
        .init();

    let app_state = AppState::init().expect("Failed to initialize SOLARIS backend state");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            // App
            commands::get_app_paths,
            commands::ensure_sample_collection,
            // Collections & FS
            commands::cmd_create_collection,
            commands::cmd_load_collection,
            commands::cmd_unwatch_collection,
            commands::cmd_save_collection_config,
            commands::cmd_create_folder,
            commands::cmd_create_request,
            commands::cmd_load_request,
            commands::cmd_save_request,
            commands::cmd_save_raw_yaml,
            commands::cmd_duplicate_request,
            commands::cmd_delete_entry,
            commands::cmd_move_entry,
            // YAML
            commands::cmd_validate_yaml,
            commands::cmd_format_yaml,
            commands::cmd_migrate_yaml,
            commands::cmd_parse_request_yaml,
            commands::cmd_parse_collection_yaml,
            commands::cmd_parse_environment_yaml,
            // Envs, Auth Profiles & Secrets
            commands::cmd_save_environment,
            commands::cmd_save_auth_profile,
            commands::cmd_set_secret,
            commands::cmd_get_secret_exists,
            commands::cmd_reveal_secret,
            commands::cmd_delete_secret,
            // HTTP & Runner
            commands::cmd_execute_request,
            commands::cmd_cancel_request,
            commands::cmd_run_collection,
            // Storage
            commands::cmd_list_history,
            commands::cmd_clear_history,
            commands::cmd_delete_history_entry,
            commands::cmd_list_cookies,
            commands::cmd_upsert_cookie,
            commands::cmd_delete_cookie,
            commands::cmd_clear_cookies,
            commands::cmd_get_settings,
            commands::cmd_save_settings,
            commands::cmd_get_kv,
            commands::cmd_set_kv,
            commands::cmd_list_workspaces,
            commands::cmd_upsert_workspace,
            commands::cmd_delete_workspace,
            // OAuth
            commands::cmd_generate_pkce,
            commands::cmd_build_oauth_url,
            commands::cmd_exchange_oauth_token,
            // Import / Export
            commands::cmd_parse_curl,
            commands::cmd_export_curl,
            commands::cmd_import_postman_collection,
            commands::cmd_import_postman_environment,
            commands::cmd_import_openapi,
            commands::cmd_import_bruno,
            commands::cmd_export_postman_json,
            commands::cmd_export_openapi_yaml,
            // GraphQL & WebSockets
            commands::cmd_get_graphql_introspection_query,
            commands::cmd_ws_connect,
            commands::cmd_ws_send_text,
            commands::cmd_ws_disconnect,
            // Toolbox & File IO
            commands::cmd_util_format_json,
            commands::cmd_util_minify_json,
            commands::cmd_util_diff_json,
            commands::cmd_util_json_path,
            commands::cmd_util_decode_jwt,
            commands::cmd_util_base64_encode,
            commands::cmd_util_base64_decode,
            commands::cmd_util_url_encode,
            commands::cmd_util_url_decode,
            commands::cmd_util_uuid,
            commands::cmd_util_hashes,
            commands::cmd_util_timestamp,
            commands::cmd_util_regex,
            commands::cmd_save_text_file,
            commands::cmd_read_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SOLARIS desktop application");
}

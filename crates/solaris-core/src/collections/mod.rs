use crate::error::{SolarisError, SolarisResult};
use crate::models::{
    AuthConfig, AuthProfileFile, CollectionFile, CollectionTreeNode, EnvironmentFile, HeaderEntry,
    LoadedAuthProfile, LoadedCollection, LoadedEnvironment, LoadedRequest, LoadedRequestSummary,
    RequestFile, TestAssertion, VariableEntry,
};
use crate::security::{safe_join, sha256_hex, slugify_filename};
use crate::yaml::{
    parse_auth_profile, parse_collection, parse_environment, parse_folder_config, parse_request,
    patch_collection_yaml, patch_environment_yaml, patch_request_yaml, starter_collection_yaml,
    starter_environment_yaml, starter_request_yaml, to_yaml_string,
};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

/// Recommended `.gitignore` content for Git-friendly SOLARIS collections.
pub const COLLECTION_GITIGNORE: &str = r#"# SOLARIS local files — do not commit secrets or local state
*.bak
*.tmp
.solaris-local/
*.local.yaml
*.secrets.yaml
"#;

/// Write a file atomically via temp file in the same directory + fsync + rename.
/// Prevents corrupt/truncated YAML files on crashes or interrupted writes.
pub fn atomic_write(path: &Path, content: &str) -> SolarisResult<String> {
    let parent = path.parent().ok_or_else(|| SolarisError::Io {
        path: path.display().to_string(),
        message: "File path has no parent directory".into(),
    })?;
    fs::create_dir_all(parent).map_err(|e| SolarisError::Io {
        path: parent.display().to_string(),
        message: e.to_string(),
    })?;

    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| SolarisError::Io {
        path: parent.display().to_string(),
        message: e.to_string(),
    })?;
    tmp.write_all(content.as_bytes())
        .map_err(|e| SolarisError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    tmp.as_file().sync_all().map_err(|e| SolarisError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    tmp.persist(path).map_err(|e| SolarisError::Io {
        path: path.display().to_string(),
        message: e.error.to_string(),
    })?;

    Ok(sha256_hex(content.as_bytes()))
}

/// Create a `.bak` backup copy before destructive migrations or forced overwrites.
pub fn create_backup(path: &Path) -> SolarisResult<PathBuf> {
    let mut bak_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    bak_name.push_str(".bak");
    let bak_path = path.with_file_name(bak_name);
    fs::copy(path, &bak_path).map_err(|e| SolarisError::Io {
        path: path.display().to_string(),
        message: format!("Backup failed: {e}"),
    })?;
    Ok(bak_path)
}

/// Read UTF-8 file text and compute its SHA-256 hash.
pub fn read_file_with_hash(path: &Path) -> SolarisResult<(String, String)> {
    let content = fs::read_to_string(path).map_err(|e| SolarisError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    let hash = sha256_hex(content.as_bytes());
    Ok((content, hash))
}

/// Verify that an existing file's SHA-256 matches `expected_hash` before overwriting.
pub fn verify_no_conflict(path: &Path, expected_hash: Option<&str>) -> SolarisResult<()> {
    let Some(expected) = expected_hash.filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    if !path.exists() {
        return Ok(());
    }
    let (_, actual) = read_file_with_hash(path)?;
    if actual != expected {
        return Err(SolarisError::FileConflict(path.display().to_string()));
    }
    Ok(())
}

/// Create a new Git-friendly YAML-native SOLARIS collection directory.
pub fn create_collection(
    parent_dir: &Path,
    name: &str,
    description: &str,
    include_gitignore: bool,
) -> SolarisResult<LoadedCollection> {
    let slug = slugify_filename(name);
    let root = parent_dir.join(&slug);
    if root.exists() && root.join("collection.yaml").exists() {
        return Err(SolarisError::InvalidInput(format!(
            "Collection directory already exists at '{}'",
            root.display()
        )));
    }

    fs::create_dir_all(root.join("environments"))?;
    fs::create_dir_all(root.join("folders"))?;
    fs::create_dir_all(root.join("auth"))?;
    fs::create_dir_all(root.join("scripts"))?;
    fs::create_dir_all(root.join("docs"))?;

    atomic_write(
        &root.join("collection.yaml"),
        &starter_collection_yaml(name, description),
    )?;
    atomic_write(
        &root.join("environments/development.yaml"),
        &starter_environment_yaml("Development"),
    )?;
    atomic_write(
        &root.join("folders/welcome-get.yaml"),
        &starter_request_yaml("Get Sample Post", "GET", "{{base_url}}/posts/1"),
    )?;
    if include_gitignore {
        atomic_write(&root.join(".gitignore"), COLLECTION_GITIGNORE)?;
    }
    let readme = format!(
        "# {name}\n\n{description}\n\nThis collection uses SOLARIS native YAML format (`formatVersion: \"1\"`).\n"
    );
    let _ =
        File::create(root.join("docs/README.md")).and_then(|mut f| f.write_all(readme.as_bytes()));

    load_collection(&root)
}

/// Load a complete collection directory into memory, collecting non-fatal warnings for malformed files.
pub fn load_collection(root: &Path) -> SolarisResult<LoadedCollection> {
    if !root.exists() {
        return Err(SolarisError::CollectionNotFound(root.display().to_string()));
    }
    let collection_yaml_path = root.join("collection.yaml");
    let (raw_yaml, file_hash, config) = if collection_yaml_path.exists() {
        let (raw, hash) = read_file_with_hash(&collection_yaml_path)?;
        let cfg = parse_collection(&raw)?;
        (raw, hash, cfg)
    } else {
        return Err(SolarisError::CollectionNotFound(format!(
            "No collection.yaml found in '{}'",
            root.display()
        )));
    };

    let mut warnings = Vec::new();
    let mut environments = Vec::new();
    let env_dir = root.join("environments");
    if env_dir.is_dir() {
        let mut entries = sorted_entries(&env_dir);
        for path in entries.drain(..) {
            if is_yaml_file(&path) {
                match read_file_with_hash(&path)
                    .and_then(|(raw, h)| parse_environment(&raw).map(|data| (raw, h, data)))
                {
                    Ok((raw, h, data)) => {
                        let id = path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        environments.push(LoadedEnvironment {
                            id,
                            file_path: path.display().to_string(),
                            file_hash: h,
                            data,
                            raw_yaml: raw,
                        });
                    }
                    Err(e) => warnings.push(format!("Environment '{}': {e}", path.display())),
                }
            }
        }
    }

    let mut auth_profiles = Vec::new();
    let auth_dir = root.join("auth");
    if auth_dir.is_dir() {
        for path in sorted_entries(&auth_dir) {
            if is_yaml_file(&path) {
                match read_file_with_hash(&path)
                    .and_then(|(raw, h)| parse_auth_profile(&raw).map(|data| (raw, h, data)))
                {
                    Ok((raw, h, data)) => {
                        let id = path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        auth_profiles.push(LoadedAuthProfile {
                            id,
                            file_path: path.display().to_string(),
                            file_hash: h,
                            data,
                            raw_yaml: raw,
                        });
                    }
                    Err(e) => warnings.push(format!("Auth profile '{}': {e}", path.display())),
                }
            }
        }
    }

    let mut requests = Vec::new();
    let mut tree = Vec::new();
    let folders_dir = root.join("folders");
    if folders_dir.is_dir() {
        tree = scan_directory(root, &folders_dir, &mut requests, &mut warnings);
    } else {
        // Also support flat collections where request YAML files sit beside collection.yaml
        for path in sorted_entries(root) {
            let fname = path.file_name().unwrap_or_default().to_string_lossy();
            if is_yaml_file(&path)
                && fname != "collection.yaml"
                && fname != "folder.yaml"
                && let Some(node) = load_request_node(root, &path, &mut requests, &mut warnings)
            {
                tree.push(node);
            }
        }
    }

    let id = sha256_hex(root.display().to_string().as_bytes())[..12].to_string();

    Ok(LoadedCollection {
        id,
        root_path: root.display().to_string(),
        config,
        raw_yaml,
        file_hash,
        tree,
        environments,
        auth_profiles,
        requests,
        warnings,
    })
}

fn scan_directory(
    root: &Path,
    dir: &Path,
    requests: &mut Vec<LoadedRequestSummary>,
    warnings: &mut Vec<String>,
) -> Vec<CollectionTreeNode> {
    let mut nodes = Vec::new();
    for path in sorted_entries(dir) {
        if path.is_dir() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let children = scan_directory(root, &path, requests, warnings);
            nodes.push(CollectionTreeNode {
                id: rel.clone(),
                name,
                node_type: "folder".into(),
                path: rel,
                absolute_path: path.display().to_string(),
                method: None,
                url: None,
                file_hash: None,
                children,
            });
        } else if is_yaml_file(&path) {
            let fname = path.file_name().unwrap_or_default().to_string_lossy();
            if fname == "folder.yaml" {
                continue;
            }
            if let Some(node) = load_request_node(root, &path, requests, warnings) {
                nodes.push(node);
            }
        }
    }
    nodes
}

fn load_request_node(
    root: &Path,
    path: &Path,
    requests: &mut Vec<LoadedRequestSummary>,
    warnings: &mut Vec<String>,
) -> Option<CollectionTreeNode> {
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    match read_file_with_hash(path).and_then(|(raw, hash)| parse_request(&raw).map(|d| (d, hash))) {
        Ok((data, hash)) => {
            requests.push(LoadedRequestSummary {
                path: rel.clone(),
                absolute_path: path.display().to_string(),
                name: data.info.name.clone(),
                method: data.request.method.clone(),
                url: data.request.url.clone(),
                tags: data.info.tags.clone(),
                file_hash: hash.clone(),
            });
            Some(CollectionTreeNode {
                id: rel.clone(),
                name: data.info.name,
                node_type: "request".into(),
                path: rel,
                absolute_path: path.display().to_string(),
                method: Some(data.request.method),
                url: Some(data.request.url),
                file_hash: Some(hash),
                children: Vec::new(),
            })
        }
        Err(e) => {
            warnings.push(format!("Request '{}': {e}", path.display()));
            None
        }
    }
}

/// Load a single request YAML file with conflict hash.
pub fn load_request(collection_root: &Path, relative_path: &str) -> SolarisResult<LoadedRequest> {
    let path = safe_join(collection_root, relative_path)?;
    if !path.exists() {
        return Err(SolarisError::RequestNotFound(relative_path.to_string()));
    }
    let (raw_yaml, file_hash) = read_file_with_hash(&path)?;
    let data = parse_request(&raw_yaml)?;
    Ok(LoadedRequest {
        collection_root: collection_root.display().to_string(),
        file_path: path.display().to_string(),
        relative_path: relative_path.replace('\\', "/"),
        file_hash,
        data,
        raw_yaml,
    })
}

/// Save a structured `RequestFile` back to disk using comment-preserving patching
/// and conflict detection against `expected_hash`.
pub fn save_request(
    collection_root: &Path,
    relative_path: &str,
    request: &RequestFile,
    expected_hash: Option<&str>,
) -> SolarisResult<LoadedRequest> {
    let path = safe_join(collection_root, relative_path)?;
    verify_no_conflict(&path, expected_hash)?;

    let new_yaml = if path.exists() {
        let existing = fs::read_to_string(&path)?;
        patch_request_yaml(&existing, request)?
    } else {
        to_yaml_string(request)?
    };
    let new_hash = atomic_write(&path, &new_yaml)?;
    Ok(LoadedRequest {
        collection_root: collection_root.display().to_string(),
        file_path: path.display().to_string(),
        relative_path: relative_path.replace('\\', "/"),
        file_hash: new_hash,
        data: request.clone(),
        raw_yaml: new_yaml,
    })
}

/// Save raw YAML directly (from the YAML code editor) with conflict detection.
pub fn save_raw_yaml(
    collection_root: &Path,
    relative_path: &str,
    raw_yaml: &str,
    expected_hash: Option<&str>,
) -> SolarisResult<String> {
    let path = safe_join(collection_root, relative_path)?;
    verify_no_conflict(&path, expected_hash)?;
    atomic_write(&path, raw_yaml)
}

/// Create a new request YAML file inside `folder_rel_path` (defaults to `folders`).
pub fn create_request(
    collection_root: &Path,
    folder_rel_path: Option<&str>,
    name: &str,
    method: &str,
    url: &str,
) -> SolarisResult<LoadedRequest> {
    let folder = folder_rel_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("folders");
    let slug = slugify_filename(name);
    let mut rel = format!("{folder}/{slug}.yaml");
    let mut counter = 2usize;
    while safe_join(collection_root, &rel)?.exists() {
        rel = format!("{folder}/{slug}-{counter}.yaml");
        counter += 1;
    }
    let abs = safe_join(collection_root, &rel)?;
    let yaml = starter_request_yaml(name, method, url);
    let hash = atomic_write(&abs, &yaml)?;
    let data = parse_request(&yaml)?;
    Ok(LoadedRequest {
        collection_root: collection_root.display().to_string(),
        file_path: abs.display().to_string(),
        relative_path: rel,
        file_hash: hash,
        data,
        raw_yaml: yaml,
    })
}

/// Create a folder inside the collection (`folders/<parent>/<name>`).
pub fn create_folder(
    collection_root: &Path,
    parent_rel_path: Option<&str>,
    name: &str,
) -> SolarisResult<String> {
    let parent = parent_rel_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("folders");
    let slug = slugify_filename(name);
    let rel = format!("{parent}/{slug}");
    let abs = safe_join(collection_root, &rel)?;
    fs::create_dir_all(&abs)?;
    Ok(rel)
}

/// Delete a request or folder inside a collection (path traversal guarded).
pub fn delete_entry(collection_root: &Path, relative_path: &str) -> SolarisResult<()> {
    let abs = safe_join(collection_root, relative_path)?;
    if !abs.exists() {
        return Ok(());
    }
    if abs.is_dir() {
        fs::remove_dir_all(&abs)?;
    } else {
        fs::remove_file(&abs)?;
    }
    Ok(())
}

/// Move or rename a request/folder inside a collection.
pub fn move_entry(collection_root: &Path, from_rel: &str, to_rel: &str) -> SolarisResult<String> {
    let src = safe_join(collection_root, from_rel)?;
    let dst = safe_join(collection_root, to_rel)?;
    if !src.exists() {
        return Err(SolarisError::RequestNotFound(from_rel.to_string()));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(&src, &dst)?;
    Ok(to_rel.replace('\\', "/"))
}

/// Duplicate a request YAML file inside the same folder.
pub fn duplicate_request(
    collection_root: &Path,
    relative_path: &str,
) -> SolarisResult<LoadedRequest> {
    let loaded = load_request(collection_root, relative_path)?;
    let mut copy = loaded.data.clone();
    copy.info.name = format!("{} (Copy)", copy.info.name);
    let parent = Path::new(relative_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| "folders".into());
    let slug = slugify_filename(&copy.info.name);
    let mut new_rel = format!("{parent}/{slug}.yaml");
    let mut n = 2usize;
    while safe_join(collection_root, &new_rel)?.exists() {
        new_rel = format!("{parent}/{slug}-{n}.yaml");
        n += 1;
    }
    let abs = safe_join(collection_root, &new_rel)?;
    let yaml = to_yaml_string(&copy)?;
    let hash = atomic_write(&abs, &yaml)?;
    Ok(LoadedRequest {
        collection_root: collection_root.display().to_string(),
        file_path: abs.display().to_string(),
        relative_path: new_rel,
        file_hash: hash,
        data: copy,
        raw_yaml: yaml,
    })
}

/// Save an environment YAML file using comment-preserving patching.
pub fn save_environment(
    collection_root: &Path,
    env_id: &str,
    env: &EnvironmentFile,
    expected_hash: Option<&str>,
) -> SolarisResult<LoadedEnvironment> {
    let slug = slugify_filename(env_id);
    let rel = format!("environments/{slug}.yaml");
    let path = safe_join(collection_root, &rel)?;
    verify_no_conflict(&path, expected_hash)?;
    let yaml = if path.exists() {
        let existing = fs::read_to_string(&path)?;
        patch_environment_yaml(&existing, env)?
    } else {
        to_yaml_string(env)?
    };
    let hash = atomic_write(&path, &yaml)?;
    Ok(LoadedEnvironment {
        id: slug,
        file_path: path.display().to_string(),
        file_hash: hash,
        data: env.clone(),
        raw_yaml: yaml,
    })
}

/// Save collection.yaml using comment-preserving patching.
pub fn save_collection_config(
    collection_root: &Path,
    config: &CollectionFile,
    expected_hash: Option<&str>,
) -> SolarisResult<String> {
    let path = collection_root.join("collection.yaml");
    verify_no_conflict(&path, expected_hash)?;
    let yaml = if path.exists() {
        let existing = fs::read_to_string(&path)?;
        patch_collection_yaml(&existing, config)?
    } else {
        to_yaml_string(config)?
    };
    atomic_write(&path, &yaml)
}

/// Save a reusable authentication profile YAML file under `auth/`.
pub fn save_auth_profile(
    collection_root: &Path,
    profile_id: &str,
    profile: &AuthProfileFile,
    expected_hash: Option<&str>,
) -> SolarisResult<LoadedAuthProfile> {
    let slug = slugify_filename(profile_id);
    let rel = format!("auth/{slug}.yaml");
    let path = safe_join(collection_root, &rel)?;
    verify_no_conflict(&path, expected_hash)?;
    let yaml = to_yaml_string(profile)?;
    let hash = atomic_write(&path, &yaml)?;
    Ok(LoadedAuthProfile {
        id: slug,
        file_path: path.display().to_string(),
        file_hash: hash,
        data: profile.clone(),
        raw_yaml: yaml,
    })
}

/// Aggregated configuration inherited from ancestor `folder.yaml` files (outermost → innermost).
#[derive(Debug, Default, Clone)]
pub struct FolderInheritance {
    pub variables: BTreeMap<String, VariableEntry>,
    pub auth: Option<AuthConfig>,
    pub headers: Vec<HeaderEntry>,
    pub pre_scripts: Vec<String>,
    pub post_scripts: Vec<String>,
    pub tests: Vec<TestAssertion>,
}

/// Walk ancestor directories of `request_rel_path` inside `collection_root` and merge any `folder.yaml`
/// configs from outermost to innermost folder (path-traversal safe).
pub fn resolve_folder_chain(collection_root: &Path, request_rel_path: &str) -> FolderInheritance {
    let mut out = FolderInheritance::default();
    let req_path = match safe_join(collection_root, request_rel_path) {
        Ok(p) => p,
        Err(_) => return out,
    };

    let mut dirs = Vec::new();
    let mut cur = req_path.parent();
    while let Some(dir) = cur {
        if dir == collection_root || !dir.starts_with(collection_root) {
            break;
        }
        dirs.push(dir.to_path_buf());
        cur = dir.parent();
    }
    dirs.reverse();

    for dir in dirs {
        let cfg_path = dir.join("folder.yaml");
        if !cfg_path.is_file() {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&cfg_path)
            && let Ok(cfg) = parse_folder_config(&raw)
        {
            for (k, v) in cfg.variables {
                out.variables.insert(k, v);
            }
            if let Some(a) = cfg.auth
                && !matches!(a, AuthConfig::Inherit)
            {
                out.auth = Some(a);
            }
            if !cfg.headers.is_empty() {
                out.headers = merge_inherited_headers(&out.headers, &cfg.headers, &[]);
            }
            if let Some(scripts) = cfg.scripts {
                if let Some(pre) = scripts.pre_request.filter(|s| !s.trim().is_empty()) {
                    out.pre_scripts.push(pre);
                }
                if let Some(post) = scripts.post_response.filter(|s| !s.trim().is_empty()) {
                    out.post_scripts.push(post);
                }
            }
            out.tests.extend(cfg.tests);
        }
    }

    out
}

/// Merge inherited headers (collection → folder) beneath request headers.
/// If the request defines a header with the same name (case-insensitive), the request's header(s) win;
/// duplicate headers defined within the same scope are preserved.
pub fn merge_inherited_headers(
    collection_headers: &[HeaderEntry],
    folder_headers: &[HeaderEntry],
    request_headers: &[HeaderEntry],
) -> Vec<HeaderEntry> {
    let mut merged: Vec<HeaderEntry> = Vec::new();

    for layer in [collection_headers, folder_headers, request_headers] {
        let layer_keys: std::collections::BTreeSet<String> = layer
            .iter()
            .filter(|h| !h.key.trim().is_empty())
            .map(|h| h.key.trim().to_ascii_lowercase())
            .collect();
        merged.retain(|existing| !layer_keys.contains(&existing.key.trim().to_ascii_lowercase()));
        merged.extend(layer.iter().cloned());
    }

    merged
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    entries.sort_by(|a, b| {
        let a_dir = a.is_dir();
        let b_dir = b.is_dir();
        match (a_dir, b_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.file_name().cmp(&b.file_name()),
        }
    });
    entries
}

fn is_yaml_file(path: &Path) -> bool {
    path.is_file()
        && matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .as_deref(),
            Some("yaml") | Some("yml")
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_loads_and_preserves_comments_across_save() {
        let tmp = tempdir().unwrap();
        let loaded = create_collection(tmp.path(), "My Test API", "Sample", true).unwrap();
        assert_eq!(loaded.config.info.name, "My Test API");
        assert!(Path::new(&loaded.root_path).join(".gitignore").exists());
        assert!(!loaded.requests.is_empty());

        let root = Path::new(&loaded.root_path);
        let req_path = "folders/commented.yaml";
        let initial = r#"formatVersion: "1"
info:
  name: Commented Request
request:
  method: GET
  # Keep this comment when URL changes
  url: "{{base_url}}/items"
  auth:
    type: inherit
  body:
    type: none
"#;
        let hash = save_raw_yaml(root, req_path, initial, None).unwrap();
        let mut req = load_request(root, req_path).unwrap().data;
        req.request.url = "{{base_url}}/v2/items".into();

        // Wrong hash triggers conflict detection
        assert!(matches!(
            save_request(root, req_path, &req, Some("stale-hash")),
            Err(SolarisError::FileConflict(_))
        ));

        // Matching hash succeeds and preserves comments
        let saved = save_request(root, req_path, &req, Some(&hash)).unwrap();
        assert!(
            saved
                .raw_yaml
                .contains("# Keep this comment when URL changes")
        );
        assert!(saved.raw_yaml.contains("{{base_url}}/v2/items"));
    }

    #[test]
    fn resolves_nested_folder_inheritance_and_merges_headers() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("folders/v1/users")).unwrap();

        let outer_folder = r#"formatVersion: "1"
info:
  name: API v1
variables:
  api_ver:
    value: "v1"
    secret: false
    enabled: true
  shared:
    value: "from-outer"
    secret: false
    enabled: true
auth:
  type: bearer
  token: "outer-token"
  prefix: Bearer
headers:
  - key: X-API-Version
    value: "1"
    enabled: true
  - key: X-Scope
    value: "outer"
    enabled: true
tests:
  - name: Outer test
    type: status
    expected: 200
    enabled: true
"#;
        let inner_folder = r#"formatVersion: "1"
info:
  name: Users
variables:
  shared:
    value: "from-inner"
    secret: false
    enabled: true
headers:
  - key: X-Scope
    value: "inner"
    enabled: true
tests:
  - name: Inner test
    type: response-time-lt
    expected: 5000
    enabled: true
"#;
        atomic_write(&root.join("folders/v1/folder.yaml"), outer_folder).unwrap();
        atomic_write(&root.join("folders/v1/users/folder.yaml"), inner_folder).unwrap();

        let chain = resolve_folder_chain(root, "folders/v1/users/get-users.yaml");
        assert_eq!(chain.variables["api_ver"].value.as_deref(), Some("v1"));
        assert_eq!(
            chain.variables["shared"].value.as_deref(),
            Some("from-inner")
        );
        assert!(matches!(chain.auth, Some(AuthConfig::Bearer { .. })));
        assert_eq!(chain.tests.len(), 2);

        let merged = merge_inherited_headers(
            &[HeaderEntry {
                key: "Accept".into(),
                value: "application/json".into(),
                enabled: true,
                description: None,
            }],
            &chain.headers,
            &[
                HeaderEntry {
                    key: "X-Custom".into(),
                    value: "a".into(),
                    enabled: true,
                    description: None,
                },
                HeaderEntry {
                    key: "X-Custom".into(),
                    value: "b".into(),
                    enabled: true,
                    description: None,
                },
            ],
        );
        // X-Scope overridden by inner folder, X-Custom duplicates preserved, Accept inherited
        assert_eq!(
            merged
                .iter()
                .find(|h| h.key == "X-Scope")
                .map(|h| h.value.as_str()),
            Some("inner")
        );
        assert_eq!(merged.iter().filter(|h| h.key == "X-Custom").count(), 2);
        assert!(merged.iter().any(|h| h.key == "Accept"));
    }
}

use crate::models::VariableEntry;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Variable resolution scopes in ascending precedence order:
/// global < collection < folder < environment < request < local < script
#[derive(Debug, Clone, Default)]
pub struct VariableContext {
    pub global: BTreeMap<String, String>,
    pub collection: BTreeMap<String, String>,
    pub folder: BTreeMap<String, String>,
    pub environment: BTreeMap<String, String>,
    pub request: BTreeMap<String, String>,
    pub local: BTreeMap<String, String>,
    pub script: BTreeMap<String, String>,
    pub secret_keys: BTreeSet<String>,
}

impl VariableContext {
    pub fn from_entries(
        global: &BTreeMap<String, VariableEntry>,
        collection: &BTreeMap<String, VariableEntry>,
        folder: &BTreeMap<String, VariableEntry>,
        environment: &BTreeMap<String, VariableEntry>,
        request: &BTreeMap<String, VariableEntry>,
        resolved_secrets: &BTreeMap<String, String>,
    ) -> Self {
        let mut ctx = Self::default();
        let insert_layer = |target: &mut BTreeMap<String, String>,
                            secrets: &mut BTreeSet<String>,
                            src: &BTreeMap<String, VariableEntry>| {
            for (k, v) in src {
                if !v.enabled {
                    continue;
                }
                if v.secret {
                    secrets.insert(k.clone());
                    if let Some(sv) = resolved_secrets.get(k) {
                        target.insert(k.clone(), sv.clone());
                    } else if let Some(val) = &v.value
                        && !val.is_empty()
                    {
                        target.insert(k.clone(), val.clone());
                    }
                } else if let Some(val) = &v.value {
                    target.insert(k.clone(), val.clone());
                }
            }
        };

        insert_layer(&mut ctx.global, &mut ctx.secret_keys, global);
        insert_layer(&mut ctx.collection, &mut ctx.secret_keys, collection);
        insert_layer(&mut ctx.folder, &mut ctx.secret_keys, folder);
        insert_layer(&mut ctx.environment, &mut ctx.secret_keys, environment);
        insert_layer(&mut ctx.request, &mut ctx.secret_keys, request);

        // Also include any secret provided directly by secret store
        for (k, v) in resolved_secrets {
            ctx.secret_keys.insert(k.clone());
            ctx.environment
                .entry(k.clone())
                .or_insert_with(|| v.clone());
        }

        ctx
    }

    /// Flatten all layers into a single resolved map honoring documented precedence.
    pub fn flattened(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for layer in [
            &self.global,
            &self.collection,
            &self.folder,
            &self.environment,
            &self.request,
            &self.local,
            &self.script,
        ] {
            for (k, v) in layer {
                map.insert(k.clone(), v.clone());
            }
        }
        map
    }

    /// Return all secret values currently loaded (for log/preview redaction).
    pub fn secret_values(&self) -> Vec<String> {
        let flat = self.flattened();
        self.secret_keys
            .iter()
            .filter_map(|k| flat.get(k).cloned())
            .filter(|v| !v.is_empty())
            .collect()
    }

    /// Substitute `{{variable}}` placeholders, supporting nested expansion up to depth 5.
    /// Returns `(resolved_string, missing_variable_names)`.
    pub fn resolve(&self, input: &str) -> (String, Vec<String>) {
        let flat = self.flattened();
        resolve_with_map(input, &flat)
    }

    /// Resolve while replacing secret variables with `••••••••` for safe UI preview.
    pub fn resolve_redacted(&self, input: &str) -> (String, Vec<String>) {
        let mut flat = self.flattened();
        for key in &self.secret_keys {
            if let Some(val) = flat.get_mut(key)
                && !val.is_empty()
            {
                *val = "••••••••".to_string();
            }
        }
        resolve_with_map(input, &flat)
    }

    /// Extract all `{{var}}` references in a string.
    pub fn find_references(input: &str) -> Vec<String> {
        let mut refs = Vec::new();
        let mut seen = BTreeSet::new();
        for caps in var_regex().captures_iter(input) {
            let name = caps[1].trim().to_string();
            if seen.insert(name.clone()) {
                refs.push(name);
            }
        }
        refs
    }

    /// Return which variable references are missing from the current context.
    pub fn find_missing(&self, input: &str) -> Vec<String> {
        let flat = self.flattened();
        Self::find_references(input)
            .into_iter()
            .filter(|name| !name.starts_with('$') && !flat.contains_key(name))
            .collect()
    }
}

fn var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{\s*([a-zA-Z0-9_.\-$]+)\s*\}\}").expect("valid var regex"))
}

fn resolve_dynamic_var(name: &str) -> Option<String> {
    match name {
        "$uuid" | "$guid" => Some(uuid::Uuid::new_v4().to_string()),
        "$uuidv7" => Some(uuid::Uuid::now_v7().to_string()),
        "$timestamp" => Some(chrono::Utc::now().timestamp().to_string()),
        "$timestampMs" => Some(chrono::Utc::now().timestamp_millis().to_string()),
        "$isoTimestamp" => Some(chrono::Utc::now().to_rfc3339()),
        "$randomInt" => Some((rand::random::<u32>() % 1000).to_string()),
        _ => None,
    }
}

pub fn resolve_with_map(input: &str, vars: &BTreeMap<String, String>) -> (String, Vec<String>) {
    let mut current = input.to_string();
    let mut missing = BTreeSet::new();

    for _ in 0..5 {
        let mut changed = false;
        let next = var_regex()
            .replace_all(&current, |caps: &regex::Captures| {
                let key = caps[1].trim();
                if let Some(dyn_val) = resolve_dynamic_var(key) {
                    changed = true;
                    dyn_val
                } else if let Some(val) = vars.get(key) {
                    changed = true;
                    val.clone()
                } else {
                    missing.insert(key.to_string());
                    caps[0].to_string()
                }
            })
            .to_string();
        current = next;
        if !changed {
            break;
        }
    }

    (current, missing.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_layered_precedence_and_nested() {
        let mut ctx = VariableContext::default();
        ctx.global.insert("host".into(), "global.local".into());
        ctx.collection
            .insert("host".into(), "collection.local".into());
        ctx.environment
            .insert("host".into(), "api.dev.local".into());
        ctx.environment
            .insert("base_url".into(), "https://{{host}}/v1".into());
        ctx.request.insert("id".into(), "42".into());

        let (resolved, missing) = ctx.resolve("{{base_url}}/users/{{id}}/{{unknown}}");
        assert_eq!(resolved, "https://api.dev.local/v1/users/42/{{unknown}}");
        assert_eq!(missing, vec!["unknown".to_string()]);
    }

    #[test]
    fn redacts_secrets_in_preview() {
        let mut ctx = VariableContext::default();
        ctx.environment
            .insert("api_token".into(), "sk_live_999".into());
        ctx.secret_keys.insert("api_token".into());

        let (redacted, _) = ctx.resolve_redacted("Bearer {{api_token}}");
        assert_eq!(redacted, "Bearer ••••••••");
        let (real, _) = ctx.resolve("Bearer {{api_token}}");
        assert_eq!(real, "Bearer sk_live_999");
    }

    #[test]
    fn resolves_dynamic_variables() {
        let ctx = VariableContext::default();
        let (val, missing) = ctx.resolve("id={{$uuid}}&ts={{$timestamp}}");
        assert!(missing.is_empty());
        assert!(!val.contains("{{$uuid}}"));
        assert!(!val.contains("{{$timestamp}}"));
    }
}

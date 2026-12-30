use crate::error::{SolarisError, SolarisResult};
use crate::models::{ConsoleEntry, HttpResponse, TestAssertion, TestResult};
use crate::utils::eval_json_path;
use rquickjs::{Context, Runtime};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const SCRIPT_MEMORY_LIMIT_BYTES: usize = 32 * 1024 * 1024; // 32 MiB
const SCRIPT_MAX_STACK_BYTES: usize = 1024 * 1024; // 1 MiB
const SCRIPT_TIMEOUT_MS: u64 = 2_000;

/// Output from executing a sandboxed pre-request or post-response script.
#[derive(Debug, Default, Clone)]
pub struct ScriptExecutionResult {
    pub test_results: Vec<TestResult>,
    pub console_logs: Vec<ConsoleEntry>,
    pub env_updates: BTreeMap<String, Option<String>>,
    pub var_updates: BTreeMap<String, Option<String>>,
    pub error: Option<String>,
}

/// Evaluate declarative YAML `tests:` assertions against an HTTP response.
pub fn run_declarative_tests(tests: &[TestAssertion], response: &HttpResponse) -> Vec<TestResult> {
    let mut results = Vec::new();
    for t in tests {
        if !t.enabled {
            continue;
        }
        let start = Instant::now();
        let (passed, message) = match t.kind.as_str() {
            "status" => {
                let expected = t.expected.as_u64().map(|v| v as u16);
                match expected {
                    Some(code) if response.status == code => (true, None),
                    Some(code) => (
                        false,
                        Some(format!("Expected status {code}, got {}", response.status)),
                    ),
                    None => (false, Some("Expected status must be an integer".into())),
                }
            }
            "response-time-lt" => {
                let limit = t.expected.as_u64();
                match limit {
                    Some(ms) if response.timing.total_ms < ms => (true, None),
                    Some(ms) => (
                        false,
                        Some(format!(
                            "Expected response time < {ms}ms, got {}ms",
                            response.timing.total_ms
                        )),
                    ),
                    None => (
                        false,
                        Some("Expected time limit must be an integer (ms)".into()),
                    ),
                }
            }
            "header" => {
                let header_name = t.target.as_deref().unwrap_or("");
                let actual = response
                    .headers
                    .iter()
                    .find(|h| h.key.eq_ignore_ascii_case(header_name))
                    .map(|h| h.value.as_str());
                let exp_str = t.expected.as_str().unwrap_or("");
                match actual {
                    Some(v) if v.contains(exp_str) => (true, None),
                    Some(v) => (
                        false,
                        Some(format!(
                            "Header '{header_name}' value '{v}' does not contain '{exp_str}'"
                        )),
                    ),
                    None => (false, Some(format!("Header '{header_name}' not present"))),
                }
            }
            "body-contains" => {
                let needle = t.expected.as_str().unwrap_or("");
                let body = response.body_text.as_deref().unwrap_or("");
                if body.contains(needle) {
                    (true, None)
                } else {
                    (
                        false,
                        Some(format!("Response body does not contain '{needle}'")),
                    )
                }
            }
            "body-equals" => {
                let expected = t.expected.as_str().unwrap_or("");
                let body = response.body_text.as_deref().unwrap_or("");
                if body.trim() == expected.trim() {
                    (true, None)
                } else {
                    (
                        false,
                        Some("Response body does not match expected value".into()),
                    )
                }
            }
            "json-path" => {
                let expr = t.target.as_deref().unwrap_or("$");
                let body = response.body_text.as_deref().unwrap_or("");
                match eval_json_path(body, expr) {
                    Ok(vals) => {
                        if let Some(first) = vals.first() {
                            if *first == t.expected {
                                (true, None)
                            } else {
                                (
                                    false,
                                    Some(format!(
                                        "JSONPath '{expr}' expected {}, got {}",
                                        t.expected, first
                                    )),
                                )
                            }
                        } else {
                            (
                                false,
                                Some(format!("JSONPath '{expr}' matched no elements")),
                            )
                        }
                    }
                    Err(e) => (false, Some(format!("JSONPath error: {e}"))),
                }
            }
            other => (false, Some(format!("Unknown assertion type '{other}'"))),
        };
        results.push(TestResult {
            name: t.name.clone(),
            passed,
            message,
            duration_ms: start.elapsed().as_millis() as u64,
        });
    }
    results
}

/// Execute JavaScript inside an isolated QuickJS-NG sandbox with strict memory & timeout limits.
/// Zero filesystem, network, or process APIs are exposed to the script.
pub fn execute_js_sandbox(
    script: &str,
    env_vars: &BTreeMap<String, String>,
    request_method: &str,
    request_url: &str,
    response: Option<&HttpResponse>,
    timeout_ms: Option<u64>,
) -> SolarisResult<ScriptExecutionResult> {
    if script.trim().is_empty() {
        return Ok(ScriptExecutionResult::default());
    }

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.unwrap_or(SCRIPT_TIMEOUT_MS));
    let runtime = Runtime::new().map_err(|e| SolarisError::Script(e.to_string()))?;
    runtime.set_memory_limit(SCRIPT_MEMORY_LIMIT_BYTES);
    runtime.set_max_stack_size(SCRIPT_MAX_STACK_BYTES);
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));

    let context = Context::full(&runtime).map_err(|e| SolarisError::Script(e.to_string()))?;

    let env_json = serde_json::to_string(env_vars)?;
    let resp_json = match response {
        Some(r) => {
            let hdrs: BTreeMap<String, String> = r
                .headers
                .iter()
                .map(|h| (h.key.clone(), h.value.clone()))
                .collect();
            serde_json::to_string(&serde_json::json!({
                "code": r.status,
                "status": r.status_text,
                "responseTime": r.timing.total_ms,
                "responseSize": r.size_bytes,
                "headers": hdrs,
                "body": r.body_text.clone().unwrap_or_default()
            }))?
        }
        None => "null".to_string(),
    };
    let req_json = serde_json::to_string(&serde_json::json!({
        "method": request_method,
        "url": request_url
    }))?;

    let bootstrap = build_pm_bootstrap(&env_json, &req_json, &resp_json);

    let result_json: Result<String, String> = context.with(|ctx| {
        if let Err(e) = ctx.eval::<(), _>(bootstrap) {
            return Err(format!("Sandbox bootstrap error: {e}"));
        }
        let wrapped = format!(
            "(function() {{\n'use strict';\n{script}\n}})();\nJSON.stringify(__solaris_result__);"
        );
        match ctx.eval::<String, _>(wrapped) {
            Ok(s) => Ok(s),
            Err(e) => {
                let exc = ctx.catch();
                let msg = if let Some(obj) = exc.as_object() {
                    obj.get::<_, String>("message")
                        .ok()
                        .unwrap_or_else(|| e.to_string())
                } else {
                    e.to_string()
                };
                if msg.to_ascii_lowercase().contains("interrupted") {
                    Err(format!(
                        "TIMEOUT:{}",
                        timeout_ms.unwrap_or(SCRIPT_TIMEOUT_MS)
                    ))
                } else {
                    Err(msg)
                }
            }
        }
    });

    match result_json {
        Ok(raw) => {
            let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
            let mut out = ScriptExecutionResult::default();
            if let Some(tests) = parsed.get("tests").and_then(|v| v.as_array()) {
                for t in tests {
                    out.test_results.push(TestResult {
                        name: t
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("test")
                            .into(),
                        passed: t.get("passed").and_then(|v| v.as_bool()).unwrap_or(false),
                        message: t.get("message").and_then(|v| v.as_str()).map(String::from),
                        duration_ms: t.get("durationMs").and_then(|v| v.as_u64()).unwrap_or(0),
                    });
                }
            }
            if let Some(logs) = parsed.get("logs").and_then(|v| v.as_array()) {
                for l in logs {
                    out.console_logs.push(ConsoleEntry {
                        level: l
                            .get("level")
                            .and_then(|v| v.as_str())
                            .unwrap_or("log")
                            .into(),
                        message: l
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .into(),
                    });
                }
            }
            if let Some(upd) = parsed.get("envUpdates").and_then(|v| v.as_object()) {
                for (k, v) in upd {
                    out.env_updates
                        .insert(k.clone(), v.as_str().map(String::from));
                }
            }
            if let Some(upd) = parsed.get("varUpdates").and_then(|v| v.as_object()) {
                for (k, v) in upd {
                    out.var_updates
                        .insert(k.clone(), v.as_str().map(String::from));
                }
            }
            Ok(out)
        }
        Err(msg) if msg.starts_with("TIMEOUT:") => Err(SolarisError::ScriptTimeout(
            timeout_ms.unwrap_or(SCRIPT_TIMEOUT_MS),
        )),
        Err(msg) => Ok(ScriptExecutionResult {
            error: Some(msg),
            ..Default::default()
        }),
    }
}

fn build_pm_bootstrap(env_json: &str, req_json: &str, resp_json: &str) -> String {
    format!(
        r#"
var __solaris_env__ = {env_json};
var __solaris_vars__ = Object.assign({{}}, __solaris_env__);
var __solaris_req__ = {req_json};
var __solaris_resp__ = {resp_json};
var __solaris_result__ = {{ tests: [], logs: [], envUpdates: {{}}, varUpdates: {{}} }};

function __fmt__(args) {{
  var out = [];
  for (var i = 0; i < args.length; i++) {{
    var a = args[i];
    if (typeof a === 'object' && a !== null) {{
      try {{ out.push(JSON.stringify(a)); }} catch (_) {{ out.push(String(a)); }}
    }} else {{
      out.push(String(a));
    }}
  }}
  return out.join(' ');
}}

var console = {{
  log: function() {{ __solaris_result__.logs.push({{ level: 'log', message: __fmt__(arguments) }}); }},
  info: function() {{ __solaris_result__.logs.push({{ level: 'info', message: __fmt__(arguments) }}); }},
  warn: function() {{ __solaris_result__.logs.push({{ level: 'warn', message: __fmt__(arguments) }}); }},
  error: function() {{ __solaris_result__.logs.push({{ level: 'error', message: __fmt__(arguments) }}); }}
}};

function __assert__(cond, msg) {{
  if (!cond) throw new Error(msg || 'Assertion failed');
}}

function __makeExpect__(actual, negated) {{
  function check(cond, msg) {{
    __assert__(negated ? !cond : cond, (negated ? 'Expected NOT: ' : '') + msg);
  }}
  var obj = {{
    equal: function(exp) {{ check(actual === exp, 'Expected ' + JSON.stringify(actual) + ' to equal ' + JSON.stringify(exp)); return obj; }},
    eql: function(exp) {{ check(JSON.stringify(actual) === JSON.stringify(exp), 'Expected ' + JSON.stringify(actual) + ' to deeply equal ' + JSON.stringify(exp)); return obj; }},
    include: function(sub) {{
      if (typeof actual === 'string' || Array.isArray(actual)) {{
        check(actual.indexOf(sub) !== -1, 'Expected ' + JSON.stringify(actual) + ' to include ' + JSON.stringify(sub));
      }} else if (typeof actual === 'object' && actual !== null) {{
        check(Object.prototype.hasOwnProperty.call(actual, sub), 'Expected object to include key ' + sub);
      }} else {{
        check(false, 'Value does not support include');
      }}
      return obj;
    }},
    property: function(prop, val) {{
      var has = actual !== null && actual !== undefined && Object.prototype.hasOwnProperty.call(actual, prop);
      check(has, 'Expected object to have property ' + JSON.stringify(prop));
      if (arguments.length > 1) {{
        check(actual[prop] === val, 'Expected property ' + prop + ' to equal ' + JSON.stringify(val) + ', got ' + JSON.stringify(actual[prop]));
      }}
      return obj;
    }},
    above: function(n) {{ check(actual > n, 'Expected ' + actual + ' to be above ' + n); return obj; }},
    below: function(n) {{ check(actual < n, 'Expected ' + actual + ' to be below ' + n); return obj; }},
    lengthOf: function(n) {{ check(actual && actual.length === n, 'Expected length ' + n + ', got ' + (actual ? actual.length : 'undefined')); return obj; }},
    match: function(re) {{ check(re.test(String(actual)), 'Expected ' + JSON.stringify(actual) + ' to match ' + re); return obj; }},
    a: function(type) {{
      var t = Array.isArray(actual) ? 'array' : (actual === null ? 'null' : typeof actual);
      check(t === String(type).toLowerCase(), 'Expected type ' + type + ', got ' + t);
      return obj;
    }},
    an: function(type) {{ return obj.a(type); }}
  }};
  Object.defineProperty(obj, 'to', {{ get: function() {{ return obj; }} }});
  Object.defineProperty(obj, 'be', {{ get: function() {{ return obj; }} }});
  Object.defineProperty(obj, 'have', {{ get: function() {{ return obj; }} }});
  Object.defineProperty(obj, 'not', {{ get: function() {{ return __makeExpect__(actual, !negated); }} }});
  Object.defineProperty(obj, 'ok', {{ get: function() {{ check(Boolean(actual), 'Expected truthy value'); return obj; }} }});
  Object.defineProperty(obj, 'true', {{ get: function() {{ check(actual === true, 'Expected true'); return obj; }} }});
  Object.defineProperty(obj, 'false', {{ get: function() {{ check(actual === false, 'Expected false'); return obj; }} }});
  Object.defineProperty(obj, 'null', {{ get: function() {{ check(actual === null, 'Expected null'); return obj; }} }});
  Object.defineProperty(obj, 'undefined', {{ get: function() {{ check(actual === undefined, 'Expected undefined'); return obj; }} }});
  Object.defineProperty(obj, 'exist', {{ get: function() {{ check(actual !== null && actual !== undefined, 'Expected value to exist'); return obj; }} }});
  return obj;
}}

var pm = {{
  request: __solaris_req__,
  environment: {{
    get: function(k) {{ return __solaris_env__[k]; }},
    set: function(k, v) {{ __solaris_env__[k] = String(v); __solaris_result__.envUpdates[k] = String(v); }},
    unset: function(k) {{ delete __solaris_env__[k]; __solaris_result__.envUpdates[k] = null; }},
    has: function(k) {{ return Object.prototype.hasOwnProperty.call(__solaris_env__, k); }}
  }},
  variables: {{
    get: function(k) {{ return __solaris_vars__[k]; }},
    set: function(k, v) {{ __solaris_vars__[k] = String(v); __solaris_result__.varUpdates[k] = String(v); }},
    unset: function(k) {{ delete __solaris_vars__[k]; __solaris_result__.varUpdates[k] = null; }}
  }},
  collectionVariables: {{
    get: function(k) {{ return __solaris_vars__[k]; }},
    set: function(k, v) {{ __solaris_vars__[k] = String(v); __solaris_result__.varUpdates[k] = String(v); }}
  }},
  response: __solaris_resp__ ? {{
    code: __solaris_resp__.code,
    status: __solaris_resp__.status,
    responseTime: __solaris_resp__.responseTime,
    responseSize: __solaris_resp__.responseSize,
    text: function() {{ return __solaris_resp__.body; }},
    json: function() {{ return JSON.parse(__solaris_resp__.body); }},
    headers: {{
      get: function(k) {{
        var lk = String(k).toLowerCase();
        var keys = Object.keys(__solaris_resp__.headers || {{}});
        for (var i = 0; i < keys.length; i++) {{
          if (keys[i].toLowerCase() === lk) return __solaris_resp__.headers[keys[i]];
        }}
        return undefined;
      }}
    }},
    to: {{
      have: {{
        status: function(expected) {{
          if (typeof expected === 'number') {{
            __assert__(__solaris_resp__.code === expected, 'Expected status ' + expected + ', got ' + __solaris_resp__.code);
          }} else {{
            __assert__(__solaris_resp__.status === expected, 'Expected status text ' + expected + ', got ' + __solaris_resp__.status);
          }}
        }},
        header: function(k, val) {{
          var actual = pm.response.headers.get(k);
          __assert__(actual !== undefined, 'Expected header ' + k + ' to exist');
          if (arguments.length > 1) {{
            __assert__(actual.indexOf(val) !== -1, 'Expected header ' + k + ' to contain ' + val);
          }}
        }},
        body: function(val) {{
          if (arguments.length === 0) {{
            __assert__(__solaris_resp__.body && __solaris_resp__.body.length > 0, 'Expected non-empty body');
          }} else {{
            __assert__(__solaris_resp__.body.indexOf(String(val)) !== -1, 'Expected body to contain ' + val);
          }}
        }}
      }}
    }}
  }} : null,
  expect: function(val) {{ return __makeExpect__(val, false); }},
  test: function(name, fn) {{
    var t0 = Date.now();
    try {{
      fn();
      __solaris_result__.tests.push({{ name: String(name), passed: true, message: null, durationMs: Date.now() - t0 }});
    }} catch (e) {{
      __solaris_result__.tests.push({{ name: String(name), passed: false, message: e && e.message ? e.message : String(e), durationMs: Date.now() - t0 }});
    }}
  }}
}};
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{HeaderEntry, ResolvedRequestPreview, ResponseTiming};

    fn sample_response() -> HttpResponse {
        HttpResponse {
            request_id: "r1".into(),
            status: 200,
            status_text: "OK".into(),
            version: "HTTP/1.1".into(),
            headers: vec![HeaderEntry {
                key: "Content-Type".into(),
                value: "application/json".into(),
                enabled: true,
                description: None,
            }],
            cookies: vec![],
            content_type: Some("application/json".into()),
            size_bytes: 28,
            body_text: Some(r#"{"id":42,"name":"Ada Lovelace"}"#.into()),
            body_base64: None,
            is_binary: false,
            truncated: false,
            effective_url: "http://localhost/users/42".into(),
            redirects: vec![],
            timing: ResponseTiming {
                total_ms: 15,
                ttfb_ms: 12,
                download_ms: 3,
                ..Default::default()
            },
            resolved_request: ResolvedRequestPreview::default(),
            test_results: vec![],
            console_logs: vec![],
            env_updates: BTreeMap::new(),
            tls_warning: None,
        }
    }

    #[test]
    fn runs_pm_tests_and_env_updates_in_sandbox() {
        let resp = sample_response();
        let script = r#"
            pm.test("Status is 200", function () {
                pm.response.to.have.status(200);
            });
            pm.test("User ID exists", function () {
                const data = pm.response.json();
                pm.expect(data).to.have.property("id", 42);
                pm.environment.set("last_user_id", data.id);
            });
            console.log("Verified user", pm.environment.get("last_user_id"));
        "#;
        let out = execute_js_sandbox(
            script,
            &BTreeMap::new(),
            "GET",
            "http://x",
            Some(&resp),
            None,
        )
        .unwrap();
        assert_eq!(out.test_results.len(), 2);
        assert!(out.test_results.iter().all(|t| t.passed));
        assert_eq!(
            out.env_updates.get("last_user_id").unwrap(),
            &Some("42".into())
        );
        assert_eq!(out.console_logs.len(), 1);
    }

    #[test]
    fn enforces_infinite_loop_timeout() {
        let res = execute_js_sandbox(
            "while(true){}",
            &BTreeMap::new(),
            "GET",
            "http://x",
            None,
            Some(150),
        );
        assert!(matches!(res, Err(SolarisError::ScriptTimeout(_))));
    }

    #[test]
    fn runs_declarative_yaml_tests() {
        let resp = sample_response();
        let tests = vec![
            TestAssertion {
                name: "200 OK".into(),
                kind: "status".into(),
                target: None,
                expected: serde_json::json!(200),
                enabled: true,
            },
            TestAssertion {
                name: "JSON id".into(),
                kind: "json-path".into(),
                target: Some("$.id".into()),
                expected: serde_json::json!(42),
                enabled: true,
            },
        ];
        let results = run_declarative_tests(&tests, &resp);
        assert!(results.iter().all(|r| r.passed));
    }
}

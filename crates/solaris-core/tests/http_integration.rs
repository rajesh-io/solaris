use solaris_core::http::execute_request;
use solaris_core::models::{
    AuthConfig, HeaderEntry, InfoBlock, QueryParam, RequestBody, RequestDefinition, RequestFile,
    RequestSettings,
};
use solaris_core::scripting::{execute_js_sandbox, run_declarative_tests};
use solaris_core::variables::VariableContext;
use std::collections::BTreeMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_test_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let mut total = socket.read(&mut buf).await.unwrap_or(0);
                // Ensure POST body arrives even if split across TCP segments
                let mut req = String::from_utf8_lossy(&buf[..total]).to_string();
                if let Some(cl_line) = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
                    && let Ok(cl) = cl_line
                        .split(':')
                        .nth(1)
                        .unwrap_or("0")
                        .trim()
                        .parse::<usize>()
                    && let Some(hdr_end) = req.find("\r\n\r\n")
                {
                    let need = hdr_end + 4 + cl;
                    while total < need && total < buf.len() {
                        let n = socket.read(&mut buf[total..]).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        total += n;
                    }
                    req = String::from_utf8_lossy(&buf[..total]).to_string();
                }
                let first_line = req.lines().next().unwrap_or("");

                if first_line.starts_with("GET /redirect") {
                    let resp = "HTTP/1.1 302 Found\r\nLocation: /users\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("GET /users") {
                    let body = r#"{"users":[{"id":1,"name":"Ada"}],"ok":true}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: a=1; Path=/; HttpOnly\r\nSet-Cookie: b=2; Path=/; Secure\r\nX-Dup: first\r\nX-Dup: second\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("POST /echo") {
                    let body_part = req.split("\r\n\r\n").nth(1).unwrap_or("");
                    let resp = format!(
                        "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body_part}",
                        body_part.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("GET /slow") {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    let _ = socket
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                        .await;
                } else {
                    let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found";
                    let _ = socket.write_all(resp.as_bytes()).await;
                }
            });
        }
    });

    format!("http://{addr}")
}

#[tokio::test]
async fn executes_http_preserves_repeated_headers_and_follows_redirects() {
    let base = spawn_test_server().await;
    let mut vars = VariableContext::default();
    vars.environment.insert("base_url".into(), base.clone());

    let req = RequestFile {
        format_version: "1".into(),
        info: InfoBlock {
            name: "Get Users".into(),
            ..Default::default()
        },
        request: RequestDefinition {
            method: "GET".into(),
            url: "{{base_url}}/redirect".into(),
            headers: vec![HeaderEntry {
                key: "X-Client".into(),
                value: "SOLARIS".into(),
                enabled: true,
                description: None,
            }],
            query: vec![QueryParam {
                key: "limit".into(),
                value: "10".into(),
                enabled: true,
                description: None,
            }],
            auth: AuthConfig::Bearer {
                token: "super-secret".into(),
                prefix: "Bearer".into(),
            },
            body: RequestBody::None,
        },
        settings: None,
        variables: BTreeMap::new(),
        scripts: None,
        tests: vec![solaris_core::models::TestAssertion {
            name: "Status is 200".into(),
            kind: "status".into(),
            target: None,
            expected: serde_json::json!(200),
            enabled: true,
        }],
        examples: vec![],
    };

    let resp = execute_request(
        "test-1".into(),
        &req,
        &req.request.auth,
        &RequestSettings::default(),
        &vars,
        1024 * 1024,
        CancellationToken::new(),
    )
    .await
    .unwrap();

    assert_eq!(resp.status, 200);
    assert_eq!(resp.redirects.len(), 1);
    assert_eq!(resp.cookies.len(), 2);

    // Verify repeated headers are preserved!
    let dups: Vec<&str> = resp
        .headers
        .iter()
        .filter(|h| h.key.eq_ignore_ascii_case("x-dup"))
        .map(|h| h.value.as_str())
        .collect();
    assert_eq!(dups, vec!["first", "second"]);

    // Verify secret header was redacted in preview
    let auth_preview = resp
        .resolved_request
        .headers
        .iter()
        .find(|h| h.key.eq_ignore_ascii_case("authorization"))
        .unwrap();
    assert_eq!(auth_preview.value, "••••••••");

    // Verify declarative + JS tests
    assert!(run_declarative_tests(&req.tests, &resp)[0].passed);
    let js = execute_js_sandbox(
        r#"pm.test("has Ada", () => pm.expect(pm.response.json().users[0].name).to.equal("Ada"));"#,
        &BTreeMap::new(),
        "GET",
        &resp.effective_url,
        Some(&resp),
        Some(1000),
    )
    .unwrap();
    assert!(js.test_results[0].passed);
}

#[tokio::test]
async fn echoes_post_json_and_supports_cancellation() {
    let base = spawn_test_server().await;
    let vars = VariableContext::default();

    let post_req = RequestFile {
        format_version: "1".into(),
        info: InfoBlock {
            name: "Create Item".into(),
            ..Default::default()
        },
        request: RequestDefinition {
            method: "POST".into(),
            url: format!("{base}/echo"),
            headers: vec![],
            query: vec![],
            auth: AuthConfig::None,
            body: RequestBody::Json {
                content: r#"{"hello":"solaris"}"#.into(),
            },
        },
        settings: None,
        variables: BTreeMap::new(),
        scripts: None,
        tests: vec![],
        examples: vec![],
    };

    let resp = execute_request(
        "post-1".into(),
        &post_req,
        &AuthConfig::None,
        &RequestSettings::default(),
        &vars,
        1024 * 1024,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(resp.status, 201);
    assert_eq!(resp.body_text.as_deref(), Some(r#"{"hello":"solaris"}"#));

    // Cancellation test
    let slow_req = RequestFile {
        request: RequestDefinition {
            method: "GET".into(),
            url: format!("{base}/slow"),
            ..post_req.request.clone()
        },
        ..post_req
    };
    let tok = CancellationToken::new();
    let tok_cancel = tok.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        tok_cancel.cancel();
    });
    let res = execute_request(
        "slow-1".into(),
        &slow_req,
        &AuthConfig::None,
        &RequestSettings::default(),
        &vars,
        1024 * 1024,
        tok,
    )
    .await;
    assert!(matches!(res, Err(solaris_core::SolarisError::Cancelled)));
}

//! Owner-only public endpoint checks for the Connect AI web wizard.
use crate::App;
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Client,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE},
};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use url::{Host, Url};

fn public_mcp_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw.trim()).context("Enter the public HTTPS MCP URL")?;
    ensure!(
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && crate::mcp::valid_path(url.path()),
        "Use https://your-host/mcp without credentials, query or fragment"
    );
    let Some(Host::Domain(host)) = url.host() else {
        bail!("Use a public DNS hostname such as mcp.example.org");
    };
    ensure!(
        crate::access::parse_host_name(host)? == host,
        "Use a public DNS hostname such as mcp.example.org"
    );
    Ok(url)
}

fn check(name: &str, ok: bool, status: Option<u16>, message: String) -> Value {
    json!({"name": name, "ok": ok, "status": status, "message": message})
}

fn check_url(url: &Url, path: &str) -> Url {
    let mut target = url.clone();
    target.set_path(path);
    target.set_query(None);
    target
}

const DOH_URL: &str = "https://cloudflare-dns.com/dns-query";

fn error_detail(error: &(dyn std::error::Error + 'static)) -> String {
    let mut detail = error.to_string();
    let mut source = error.source();
    while let Some(item) = source {
        let text = item.to_string();
        if !detail.contains(&text) {
            detail.push_str(": ");
            detail.push_str(&text);
        }
        source = item.source();
    }
    detail
}

fn doh_addresses(body: &Value, record_type: u64) -> Vec<SocketAddr> {
    let mut addrs: Vec<SocketAddr> = body["Answer"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|answer| answer["type"].as_u64() == Some(record_type))
        .filter_map(|answer| answer["data"].as_str())
        .filter_map(|data| data.parse::<IpAddr>().ok())
        .map(|ip| SocketAddr::new(ip, 443))
        .collect();
    addrs.sort();
    addrs.dedup();
    addrs
}

async fn resolve_quick_host(host: &str) -> Result<Vec<SocketAddr>> {
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?;
    let mut addrs = Vec::new();
    for (record, record_type) in [("A", 1_u64), ("AAAA", 28_u64)] {
        let url = format!("{DOH_URL}?name={host}&type={record}");
        let response = client
            .get(&url)
            .header(ACCEPT, "application/dns-json")
            .send()
            .await
            .with_context(|| format!("Resolve {host} through Cloudflare DNS"))?;
        ensure!(
            response.status().is_success(),
            "Cloudflare DNS lookup for {host} returned HTTP {}",
            response.status().as_u16()
        );
        let body: Value = response
            .json()
            .await
            .with_context(|| format!("Read Cloudflare DNS answer for {host}"))?;
        addrs.extend(doh_addresses(&body, record_type));
    }
    ensure!(
        !addrs.is_empty(),
        "Cloudflare DNS returned no address for {host}"
    );
    Ok(addrs)
}

fn quick_client(host: &str, addrs: &[SocketAddr]) -> Result<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .resolve_to_addrs(host, addrs)
        .build()?)
}

async fn run_checks(client: &Client, url: &Url, token: &str, oauth: bool) -> Vec<Value> {
    let mut checks = Vec::new();
    let tools_body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;

    match client
        .post(url.clone())
        .header(ACCEPT, "application/json, text/event-stream")
        .header(CONTENT_TYPE, "application/json")
        .body(tools_body)
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status();
            if status == reqwest::StatusCode::UNAUTHORIZED {
                checks.push(check(
                    "reachable",
                    true,
                    Some(status.as_u16()),
                    "The public endpoint requires a connection token.".into(),
                ));
            } else {
                checks.push(check(
                    "reachable",
                    false,
                    Some(status.as_u16()),
                    format!(
                        "Expected HTTP 401 without a token, got HTTP {}.",
                        status.as_u16()
                    ),
                ));
            }
        }
        Err(error) => checks.push(check(
            "reachable",
            false,
            None,
            format!("Cannot reach the public endpoint: {}", error_detail(&error)),
        )),
    }

    if !oauth {
        match client
            .post(url.clone())
            .header(ACCEPT, "application/json, text/event-stream")
            .header(CONTENT_TYPE, "application/json")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(tools_body)
            .send()
            .await
        {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    let body: Value = response.json().await.unwrap_or(Value::Null);
                    if body.get("result").is_some() {
                        checks.push(check(
                            "token",
                            true,
                            Some(status.as_u16()),
                            "The connection token can call tools/list through the public endpoint."
                                .into(),
                        ));
                    } else {
                        checks.push(check(
                            "token",
                            false,
                            Some(status.as_u16()),
                            "The public response did not contain a JSON-RPC result.".into(),
                        ));
                    }
                } else if status == reqwest::StatusCode::UNAUTHORIZED {
                    checks.push(check(
                        "token",
                        false,
                        Some(status.as_u16()),
                        "The public endpoint rejected the connection token.".into(),
                    ));
                } else {
                    checks.push(check(
                        "token",
                        false,
                        Some(status.as_u16()),
                        format!("The token check returned HTTP {}.", status.as_u16()),
                    ));
                }
            }
            Err(error) => checks.push(check(
                "token",
                false,
                None,
                format!(
                    "Cannot check the token through the public endpoint: {}",
                    error_detail(&error)
                ),
            )),
        }
    }

    let owner_url = check_url(url, "/api/state");
    match client
        .post(owner_url)
        .header(CONTENT_TYPE, "application/json")
        .body("{}")
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status();
            if status == reqwest::StatusCode::NOT_FOUND {
                checks.push(check(
                    "owner_api",
                    true,
                    Some(status.as_u16()),
                    "The public route does not expose /api/state.".into(),
                ));
            } else {
                checks.push(check(
                    "owner_api",
                    false,
                    Some(status.as_u16()),
                    format!(
                        "Expected HTTP 404 for /api/state, got HTTP {}. Check that the public route points only to the MCP port and never the owner port.",
                        status.as_u16()
                    ),
                ));
            }
        }
        Err(error) => checks.push(check(
            "owner_api",
            false,
            None,
            format!(
                "Cannot check the owner API boundary: {}",
                error_detail(&error)
            ),
        )),
    }

    if oauth {
        let metadata_paths = if url.path() == "/mcp" {
            vec![
                "/.well-known/oauth-protected-resource/mcp".to_owned(),
                "/.well-known/oauth-protected-resource".to_owned(),
            ]
        } else {
            vec![
                format!("/.well-known/oauth-protected-resource{}", url.path()),
                "/.well-known/oauth-protected-resource".to_owned(),
            ]
        };
        for path in metadata_paths {
            let metadata_url = check_url(url, &path);
            match client.get(metadata_url).send().await {
                Ok(response) => {
                    let status = response.status();
                    checks.push(check(
                        "oauth_metadata",
                        status.is_success(),
                        Some(status.as_u16()),
                        if status.is_success() {
                            format!("OAuth metadata {path} is reachable.")
                        } else {
                            format!(
                                "OAuth metadata {path} returned HTTP {}. Forward that path to the MCP listener.",
                                status.as_u16()
                            )
                        },
                    ));
                }
                Err(error) => checks.push(check(
                    "oauth_metadata",
                    false,
                    None,
                    format!(
                        "Cannot reach OAuth metadata {path}: {}",
                        error_detail(&error)
                    ),
                )),
            }
        }
    }
    checks
}

pub async fn endpoint_check(app: &App, args: Value) -> Result<Value> {
    let object = args
        .as_object()
        .context("Expected endpoint check settings")?;
    ensure!(
        object
            .keys()
            .all(|key| matches!(key.as_str(), "url" | "token" | "oauth")),
        "Unknown endpoint check setting"
    );
    let url = public_mcp_url(
        object
            .get("url")
            .and_then(Value::as_str)
            .context("Provide the public MCP URL")?,
    )?;
    let token = object
        .get("token")
        .and_then(Value::as_str)
        .context("Provide a connection token")?
        .trim();
    ensure!(
        (16..=512).contains(&token.len()),
        "Provide a connection token"
    );
    let oauth = match object.get("oauth") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => bail!("Expected oauth to be true or false"),
    };
    let host = url
        .host_str()
        .context("Use a public DNS hostname such as mcp.example.org")?;
    let hosts = app.db.lock().await.hosts(&app.config)?;
    ensure!(
        hosts.iter().any(|saved| saved.as_str() == host),
        "Register the public hostname in Connections before testing it"
    );
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()?;
    let quick_host = host.ends_with(".trycloudflare.com");
    let client = if quick_host
        && let Ok(addrs) = resolve_quick_host(host).await
        && let Ok(quick) = quick_client(host, &addrs)
    {
        quick
    } else {
        client
    };
    let mut checks = run_checks(&client, &url, token, oauth).await;
    if quick_host {
        for _ in 0..15 {
            let transient = checks.first().is_none_or(|item| item["ok"] != true)
                || checks
                    .iter()
                    .any(|item| item["status"].as_u64().is_some_and(|status| status >= 500));
            if !transient {
                break;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            checks = run_checks(&client, &url, token, oauth).await;
        }
    }
    let ok = checks.iter().all(|item| item["ok"] == true);
    app.db
        .lock()
        .await
        .audit("Owner", "endpoint_check", if ok { "ok" } else { "failed" })?;
    Ok(json!({"ok": ok, "host": host, "checks": checks}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        extract::State,
        http::{HeaderMap, StatusCode},
        routing::{get, post},
    };

    #[test]
    fn doh_answers_select_requested_record_type() {
        let body = json!({"Answer": [
            {"name": "a.trycloudflare.com", "type": 5, "data": "cf.example"},
            {"name": "a.trycloudflare.com", "type": 1, "data": "104.16.231.132"},
            {"name": "a.trycloudflare.com", "type": 1, "data": "104.16.230.132"},
            {"name": "a.trycloudflare.com", "type": 28, "data": "2606:4700::6810:e784"},
            {"name": "a.trycloudflare.com", "type": 1, "data": "not-an-ip"}
        ]});
        let ipv4 = doh_addresses(&body, 1);
        assert_eq!(ipv4.len(), 2);
        assert!(ipv4.iter().all(|addr| addr.port() == 443));
        assert_eq!(doh_addresses(&body, 28).len(), 1);
        assert!(doh_addresses(&json!({}), 1).is_empty());
    }

    #[test]
    fn public_url_requires_https_mcp_shape_and_public_hostname() {
        assert!(public_mcp_url("https://MCP.Example.org/mcp").is_ok());
        assert!(public_mcp_url("https://mcp.example.org:9443/mcp").is_ok());
        assert!(public_mcp_url("https://mcp.example.org/mcp/12").is_ok());
        for bad in [
            "http://mcp.example.org/mcp",
            "https://mcp.example.org/other",
            "https://mcp.example.org/mcp/abc",
            "https://mcp.example.org/mcp/0",
            "https://mcp.example.org/mcp/12/extra",
            "https://localhost/mcp",
            "https://127.0.0.1/mcp",
            "https://user:pass@mcp.example.org/mcp",
            "https://mcp.example.org/mcp?token=bad",
            "https://mcp.example.org/mcp#fragment",
        ] {
            assert!(public_mcp_url(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn public_endpoint_checks_cover_auth_and_owner_boundary() {
        async fn mcp(
            State(token): State<String>,
            headers: HeaderMap,
            Json(_body): Json<Value>,
        ) -> (StatusCode, Json<Value>) {
            let expected = format!("Bearer {token}");
            if headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                == Some(expected.as_str())
            {
                (
                    StatusCode::OK,
                    Json(json!({"jsonrpc":"2.0","id":1,"result":{"tools":[]}})),
                )
            } else {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({"error":"unauthorized"})),
                )
            }
        }
        let token = "a".repeat(64);
        let app = Router::new()
            .route("/mcp", post(mcp))
            .route("/mcp/12", post(mcp))
            .route(
                "/.well-known/oauth-protected-resource/mcp",
                get(|| async { Json(json!({"resource":"https://mcp.example.org/mcp"})) }),
            )
            .route(
                "/.well-known/oauth-protected-resource/mcp/12",
                get(|| async { Json(json!({"resource":"https://mcp.example.org/mcp/12"})) }),
            )
            .route(
                "/.well-known/oauth-protected-resource",
                get(|| async { Json(json!({"resource":"https://mcp.example.org/mcp"})) }),
            )
            .with_state(token.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        let url = Url::parse(&format!("http://{address}/mcp")).unwrap();
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let oauth = run_checks(&client, &url, &token, true).await;
        assert_eq!(oauth.len(), 4, "{oauth:?}");
        assert!(oauth.iter().all(|item| item["ok"] == true), "{oauth:?}");
        let unique = Url::parse(&format!("http://{address}/mcp/12")).unwrap();
        let unique_oauth = run_checks(&client, &unique, &token, true).await;
        assert_eq!(unique_oauth.len(), 4, "{unique_oauth:?}");
        assert!(
            unique_oauth.iter().all(|item| item["ok"] == true),
            "{unique_oauth:?}"
        );
        let checks = run_checks(&client, &url, &token, false).await;
        assert_eq!(checks.len(), 3, "{checks:?}");
        assert!(checks.iter().all(|item| item["ok"] == true), "{checks:?}");
        let wrong = run_checks(&client, &url, &"b".repeat(64), false).await;
        assert!(!wrong[1]["ok"].as_bool().unwrap(), "{wrong:?}");
    }
}

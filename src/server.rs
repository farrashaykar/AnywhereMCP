use crate::{App, Config, Dir, Gateway, Mutex, harness, mcp, store::Store};
use anyhow::{Result, ensure};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, OriginalUri, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path as FsPath, sync::Arc};
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;

#[derive(Clone)]
struct VerifiedToken(String);

#[derive(Clone)]
struct VerifiedAgent(crate::store::Agent);

pub(crate) fn single_header(
    headers: &HeaderMap,
    name: impl header::AsHeaderName,
) -> Result<Option<&str>, ()> {
    let mut values = headers.get_all(name).iter();
    let Some(first) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(());
    }
    first.to_str().map(Some).map_err(|_| ())
}

fn bearer(headers: &HeaderMap) -> &str {
    single_header(headers, header::AUTHORIZATION)
        .ok()
        .flatten()
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("")
}

fn local(headers: &HeaderMap, port: u16) -> bool {
    let Ok(Some(host)) = single_header(headers, header::HOST) else {
        return false;
    };
    let Ok(origin) = single_header(headers, header::ORIGIN) else {
        return false;
    };
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
        .iter()
        .any(|h| h == host)
        && origin.is_none_or(|v| v == format!("http://{host}").as_str())
}

fn tunnel_allowed(headers: &HeaderMap, hosts: &[String]) -> bool {
    let Ok(Some(host)) = single_header(headers, header::HOST) else {
        return false;
    };
    let Ok(origin) = single_header(headers, header::ORIGIN) else {
        return false;
    };
    hosts
        .iter()
        .any(|h| host == h.as_str() && origin.is_none_or(|o| o == format!("https://{h}").as_str()))
}

fn host(headers: &HeaderMap) -> &str {
    single_header(headers, header::HOST)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn closing(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CONNECTION, "close".parse().unwrap());
    response
}

async fn metadata(
    State(app): State<App>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    if !crate::mcp::valid_oauth_metadata_path(uri.path()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let resource_path = crate::mcp::oauth_metadata_agent(uri.path())
        .map(|agent| format!("/mcp/{agent}"))
        .unwrap_or_else(|| "/mcp".to_owned());
    let resource = app
        .oauth
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .cloned();
    if let Some(resource) = resource
        && resource.matches(host(&headers))
        && app
            .db
            .lock()
            .await
            .hosts(&app.config)
            .is_ok_and(|hosts| hosts.iter().any(|h| h == host(&headers)))
    {
        return Json(resource.metadata(&resource_path)).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

async fn guard_mcp(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    if !crate::mcp::valid_path(&path) {
        return closing(StatusCode::NOT_FOUND.into_response());
    }
    let Ok(hosts) = app.db.lock().await.hosts(&app.config) else {
        return closing(StatusCode::SERVICE_UNAVAILABLE.into_response());
    };
    let headers = req.headers();
    let tunnel = tunnel_allowed(headers, &hosts);
    if !tunnel && !local(headers, app.config.mcp_port) {
        let _ = app
            .db
            .lock()
            .await
            .audit("Unknown", "mcp/request", "forbidden");
        return closing(StatusCode::FORBIDDEN.into_response());
    }
    let oauth = app
        .oauth
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|r| tunnel && r.matches(host(headers)))
        .cloned();
    let token = if let Some(resource) = &oauth {
        resource
            .authenticate(bearer(headers))
            .await
            .unwrap_or_default()
            .to_owned()
    } else {
        bearer(headers).to_owned()
    };
    let authenticated = {
        let db = app.db.lock().await;
        db.authenticate(&token)
    };
    let agent = match authenticated {
        Ok(agent) => agent,
        Err(_) => {
            let _ = app
                .db
                .lock()
                .await
                .audit("Unknown", "mcp/auth", "unauthorized");
            let challenge = oauth
                .as_ref()
                .map(|r| r.challenge(&path))
                .unwrap_or_else(|| "Bearer".into());
            return closing(
                (
                    StatusCode::UNAUTHORIZED,
                    [(header::WWW_AUTHENTICATE, challenge)],
                )
                    .into_response(),
            );
        }
    };
    if let Some(expected) = crate::mcp::path_agent(&path)
        && expected != agent.id
    {
        let _ = app
            .db
            .lock()
            .await
            .audit("Unknown", "mcp/path", "forbidden");
        return closing(StatusCode::NOT_FOUND.into_response());
    }
    let Ok(_slot) = app.slots.try_acquire() else {
        let _ = app
            .db
            .lock()
            .await
            .audit("Unknown", "mcp/request", "rate_limited");
        return closing(StatusCode::TOO_MANY_REQUESTS.into_response());
    };
    req.extensions_mut().insert(VerifiedToken(token));
    req.extensions_mut().insert(VerifiedAgent(agent));
    next.run(req).await
}

async fn endpoint(
    State(app): State<App>,
    Extension(VerifiedToken(token)): Extension<VerifiedToken>,
    Extension(VerifiedAgent(agent)): Extension<VerifiedAgent>,
    Json(request): Json<Value>,
) -> Response {
    match mcp::rpc(&app, &token, &agent, request).await {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn guard_admin(State(app): State<App>, req: Request, next: Next) -> Response {
    let op = req
        .uri()
        .path()
        .strip_prefix("/api/")
        .unwrap_or_default()
        .to_owned();
    if !local(req.headers(), app.config.admin_port) {
        let _ = app
            .db
            .lock()
            .await
            .audit("Unknown", &format!("admin/{op}"), "forbidden");
        return closing(StatusCode::FORBIDDEN.into_response());
    }
    if !bool::from(app.admin.as_bytes().ct_eq(bearer(req.headers()).as_bytes())) {
        let _ = app
            .db
            .lock()
            .await
            .audit("Unknown", &format!("admin/{op}"), "unauthorized");
        return closing(StatusCode::UNAUTHORIZED.into_response());
    }
    next.run(req).await
}

fn valid_challenge(challenge: &str) -> bool {
    (32..=128).contains(&challenge.len()) && challenge.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn identity_proof(admin: &str, challenge: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, admin.as_bytes());
    hex::encode(ring::hmac::sign(&key, challenge.as_bytes()).as_ref())
}

async fn identity(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !local(&headers, app.config.admin_port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if query.len() != 1 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(challenge) = query.get("challenge") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !valid_challenge(challenge) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    Json(json!({"proof": identity_proof(&app.admin, challenge)})).into_response()
}

async fn admin(
    State(app): State<App>,
    Path(op): Path<String>,
    Json(args): Json<Value>,
) -> Response {
    let mut stop = app.stop.subscribe();
    let result = match op.as_str() {
        "kill_switch" => crate::emergency::activate(&app).await,
        "unlock" => app.db.lock().await.unlock(),
        _ => tokio::select! {
            biased;
            _=stop.changed()=>Err(anyhow::anyhow!("Emergency stop")),
            result=operation(&app,&op,args)=>result,
        },
    };
    match result {
        Ok(v) => Json(v).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":e.to_string()})),
        )
            .into_response(),
    }
}

async fn operation(app: &App, op: &str, args: Value) -> Result<Value> {
    if !matches!(op, "state" | "logs" | "approvals") {
        ensure!(
            !app.db.lock().await.locked()?,
            "Emergency lock active. Review and unlock before making changes."
        );
    }
    match op {
        "desktop" => app.desktop.handle(&args, true).await,
        "connector" => app.vault.update(&*app.db.lock().await, &app.jobs, &args),
        "channels" => {
            let db = app.db.lock().await;
            if args == json!({}) {
                app.channels.status(&db)
            } else {
                app.channels.configure(&db, &args)
            }
        }
        "channel_config" => app.channels.configure_console(app, &args).await,
        "channel_test" => app.channels.test(app, &args).await,
        "checkpoints" | "preview" | "rollback" => crate::history::admin(app, op, &args).await,
        "workflows" | "workflow_save" | "workflow_run" | "workflow_delete" | "workflow_stop" => {
            crate::workflows::admin(app, op, args).await
        }
        "job_save" => {
            let saved = crate::harness::save(&app.home, &app.config.workspace, &args)?;
            let id = saved["id"].as_str().unwrap_or("").to_owned();
            app.db
                .lock()
                .await
                .audit("Owner", &format!("job_save {id}"), "saved")?;
            Ok(saved)
        }
        "issue" => crate::access::issue(&mut *app.db.lock().await, &args, &app.jobs),
        "connection_update" => crate::access::update(&mut *app.db.lock().await, &args, &app.jobs),
        "connection_test" => {
            let db = app.db.lock().await;
            crate::access::test(&db, &args)
        }
        "oauth_config" => crate::oauth::configure(app, &args).await,
        "tunnel" => app.db.lock().await.tunnel(&app.config, args),
        "tunnel_connect" => crate::tunnel::connect(app, args).await,
        "tunnel_disconnect" => crate::tunnel::disconnect(app, args).await,
        "endpoint_check" => crate::tunnel::endpoint_check(app, args).await,
        "quick_tunnel" => crate::quick::control(app, args).await,
        "update_check" => {
            ensure!(
                args.as_object().is_some_and(|object| object.is_empty()),
                "This operation takes no settings"
            );
            crate::update::check().await
        }
        "limits" => {
            let db = app.db.lock().await;
            if args
                .as_object()
                .is_some_and(|o| o.values().all(Value::is_null))
            {
                app.sessions.status(&db)
            } else {
                app.sessions.update(&db, &app.config, args)
            }
        }
        "release_slot" => app.sessions.release(&*app.db.lock().await, &args),
        "state" => {
            let db = app.db.lock().await;
            db.dashboard().and_then(|mut v| {
                v["channels"] = app.channels.status(&db)?;
                v["workspace"] = json!(
                    app.config
                        .workspace
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                );
                v["local_endpoint"] =
                    json!(format!("http://127.0.0.1:{}/mcp", app.config.mcp_port));
                let hosts = db.hosts(&app.config)?;
                let urls = hosts
                    .iter()
                    .map(|h| format!("https://{h}/mcp"))
                    .collect::<Vec<_>>();
                v["endpoint"] = urls
                    .first()
                    .map(|s| json!(s))
                    .unwrap_or_else(|| v["local_endpoint"].clone());
                v["tunnels"] = json!(urls);
                v["concurrency"] = app.sessions.status(&db)?;
                v["history"] = db.history()?;
                v["workflows"] = json!(db.workflows()?);
                v["vault"] = app.vault.status(&db, &app.jobs)?;
                v["desktop"] = json!(app.desktop.program());
                v["jobs"] = json!(app.jobs);
                v["ai"] = app.ai.status(&db)?;
                v["reverse_tunnel"] = app.reverse.status();
                v["quick_tunnel"] = app.quick.status();
                v["release"] = crate::release::info();
                v["oauth"] = app
                    .oauth
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .map(crate::oauth::Resource::status)
                    .unwrap_or_else(|| json!({"configured": false}));
                v["hardware"] = app.hardware.clone();
                v["locked"] = json!(db.locked()?);
                v["version"] = json!(env!("CARGO_PKG_VERSION"));
                Ok(v)
            })
        }
        "chat" | "models" | "test_model" | "ai" | "rebuild" | "clear_index" | "search"
        | "export_memory" | "run_proposal" => crate::ai::admin(app, op, args).await,
        "logs" => app.db.lock().await.logs(),
        "approvals" => app.db.lock().await.approvals(),
        _ => app.db.lock().await.admin(op, &args),
    }
}

pub async fn serve(cfg: Config, home: &FsPath, admin_key: String) -> Result<()> {
    if let Some(host) = &cfg.public_host {
        let parsed = url::Url::parse(&format!("https://{host}/"))?;
        ensure!(
            parsed.host_str() == Some(host) && !host.is_empty(),
            "Enter a DNS hostname only in public_host"
        );
    }
    let jobs = harness::load(home)?;
    let tools = mcp::tools(&jobs);
    let mcp_port = cfg.mcp_port;
    let admin_port = cfg.admin_port;
    let api = TcpListener::bind(("127.0.0.1", admin_port)).await?;
    let transport = TcpListener::bind(("127.0.0.1", mcp_port)).await?;
    let app = Arc::new(Gateway {
        db: Mutex::new(Store::open(&home.join("gateway.db"), &cfg.workspace)?),
        files: Arc::new(Mutex::new(Dir::open_ambient_dir(
            &cfg.workspace,
            cap_std::ambient_authority(),
        )?)),
        config: cfg,
        home: home.to_path_buf(),
        channels: crate::channels::Channels::load()?,
        admin: admin_key,
        oauth: std::sync::RwLock::new(crate::oauth::Resource::load()?),
        desktop: crate::desktop::Desktop::load(home)?,
        vault: crate::connectors::Vault::load()?,
        jobs,
        tools,
        sessions: Default::default(),
        stop: tokio::sync::watch::channel(()).0,
        slots: tokio::sync::Semaphore::new(8),
        ai: crate::ai::Ai::load()?,
        reverse: crate::tunnel::Tunnel::load(home)?,
        quick: crate::quick::QuickTunnel::load(home)?,
        hardware: crate::hardware::info(),
    });
    app.ai.prune(&*app.db.lock().await)?;
    let retention = Arc::downgrade(&app);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            let Some(app) = retention.upgrade() else {
                break;
            };
            if app.ai.prune(&*app.db.lock().await).is_err() {
                eprintln!("Memory retention failed. Check database access.");
            }
        }
    });
    app.channels.start(&app).await?;
    crate::workflows::start(&app);
    crate::tunnel::start(&app).await;
    crate::quick::start(&app).await;
    let control = Router::new().route("/api/identity", get(identity)).merge(
        Router::new()
            .route("/api/{op}", post(admin))
            .route_layer(middleware::from_fn_with_state(app.clone(), guard_admin)),
    );
    let secure = axum::middleware::map_response(async |mut res: Response| {
        let h = res.headers_mut();
        h.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
        h.insert("content-security-policy","default-src 'self'; img-src 'self' data:; font-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'".parse().unwrap());
        h.insert("x-content-type-options", "nosniff".parse().unwrap());
        res
    });
    let control = control
        .layer(secure.clone())
        .layer(DefaultBodyLimit::max(262144))
        .with_state(app.clone());
    let gateway = Router::new()
        .route("/.well-known/oauth-protected-resource/mcp", get(metadata))
        .route(
            "/.well-known/oauth-protected-resource/mcp/{agent}",
            get(metadata),
        )
        .route("/.well-known/oauth-protected-resource", get(metadata))
        .merge(
            Router::new()
                .route("/mcp", post(endpoint))
                .route("/mcp/{agent}", post(endpoint))
                .route_layer(middleware::from_fn_with_state(app.clone(), guard_mcp)),
        )
        .layer(secure)
        .layer(DefaultBodyLimit::max(262144))
        .with_state(app);
    println!("MCP http://127.0.0.1:{mcp_port}/mcp");
    tokio::select! {
        r=axum::serve(api,control)=>r?,
        r=axum::serve(transport,gateway)=>r?,
        _=tokio::signal::ctrl_c()=>{}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn identity_proof_uses_owner_key_as_hmac_key() {
        let admin = "a".repeat(64);
        let challenge = "0123456789abcdef".repeat(4);
        assert!(valid_challenge(&challenge));
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, admin.as_bytes());
        let expected = hex::encode(ring::hmac::sign(&key, challenge.as_bytes()).as_ref());
        assert_eq!(identity_proof(&admin, &challenge), expected);
        assert_ne!(
            identity_proof(&admin, &challenge),
            identity_proof(&"b".repeat(64), &challenge)
        );
        assert!(!valid_challenge(""));
        assert!(!valid_challenge("short"));
        assert!(!valid_challenge(&"z".repeat(64)));
        assert!(!valid_challenge(&"a".repeat(129)));
    }

    #[test]
    fn rejects_duplicate_host_origin_and_authorization_headers() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1:8932"));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:8932"),
        );
        assert!(local(&h, 8932));

        let mut dup_origin = h.clone();
        dup_origin.append(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.test"),
        );
        assert!(!local(&dup_origin, 8932));

        let mut dup_host = h.clone();
        dup_host.append(header::HOST, HeaderValue::from_static("evil.test"));
        assert!(!local(&dup_host, 8932));
        assert_eq!(host(&dup_host), "");

        let hosts = vec!["mcp.example.org".to_owned()];
        let mut th = HeaderMap::new();
        th.insert(header::HOST, HeaderValue::from_static("mcp.example.org"));
        th.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://mcp.example.org"),
        );
        assert!(tunnel_allowed(&th, &hosts));
        th.append(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.test"),
        );
        assert!(!tunnel_allowed(&th, &hosts));

        let mut auth = HeaderMap::new();
        auth.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer abc"),
        );
        assert_eq!(bearer(&auth), "abc");
        auth.append(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer def"),
        );
        assert_eq!(bearer(&auth), "");
    }
}

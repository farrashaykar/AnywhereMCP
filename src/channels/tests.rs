//! Exercise the real HTTP adapters with two loopback providers. No provider
//! address or test key can be selected from production configuration.
use super::*;
use crate::{Config, Gateway, mcp};
use axum::{Json, Router, http::StatusCode, routing::post};
use ring::hmac;
use std::{path::Path, sync::Arc};
use tokio::{
    sync::{Mutex, Semaphore, mpsc},
    time::timeout,
};

async fn serve(router: Router) -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Ok(format!("http://{addr}"))
}

fn fixture(root: &Path, url: &str) -> Result<App> {
    let db = Store::open(Path::new(":memory:"), root)?;
    let channels = Channels {
        client: reqwest::Client::builder().no_proxy().build()?,
        telegram: Some(telegram::Bot::fixture(url.into())),
        whatsapp: Some(whatsapp::Business::fixture(format!("{url}/messages"))),
        chat: true,
        job_token: None,
        paths: false,
        wake: std::array::from_fn(|_| Notify::new()),
        webhook: None,
        ntfy: None,
    };
    for name in ["telegram", "whatsapp"] {
        channels.configure(&db, &json!({"channel":name,"enabled":true}))?;
    }
    let jobs = crate::harness::Jobs::new();
    Ok(Arc::new(Gateway {
        db: Mutex::new(db),
        channels,
        config: Config {
            workspace: root.into(),
            public_host: None,
            mcp_port: 0,
            admin_port: 0,
        },
        home: root.into(),
        files: Arc::new(Mutex::new(crate::Dir::open_ambient_dir(
            root,
            cap_std::ambient_authority(),
        )?)),
        admin: String::new(),
        tools: mcp::tools(&jobs),
        desktop: Default::default(),
        vault: Default::default(),
        oauth: std::sync::RwLock::new(None),
        jobs,
        sessions: Default::default(),
        stop: tokio::sync::watch::channel(()).0,
        slots: Semaphore::new(2),
        ai: crate::ai::Ai::load()?,
        reverse: crate::tunnel::Tunnel::load(root)?,
        quick: crate::quick::QuickTunnel::load(root)?,
        hardware: crate::hardware::info(),
    }))
}

#[tokio::test]
async fn two_providers_and_one_winning_decision() -> Result<()> {
    let (tx, mut cards) = mpsc::channel(2);
    let wa = tx.clone();
    let (click, callbacks) = mpsc::channel::<String>(1);
    let callbacks = Arc::new(Mutex::new(callbacks));
    let answered = Arc::new(Notify::new());
    let ack = answered.clone();
    let provider = Router::new()
        .route(
            "/messages",
            post(move |Json(body): Json<Value>| async move {
                wa.send(body).await.unwrap();
                Json(json!({"messages":[{"id":"wa1"}]}))
            }),
        )
        .route(
            "/sendMessage",
            post(move |Json(body): Json<Value>| async move {
                tx.send(body).await.unwrap();
                Json(json!({"ok":true,"result":{"message_id":7}}))
            }),
        )
        .route(
            "/getUpdates",
            post(move || async move {
                let Some(data) = callbacks.lock().await.recv().await else {
                    return Json(json!({"ok":true,"result":[]}));
                };
                Json(json!({"ok":true,"result":[{"update_id":1,"callback_query":{
                    "from":{"id":42,"is_bot":false},"data":data,"id":"mock",
                    "message":{"chat":{"type":"private","id":42},"message_id":7}
                }}]}))
            }),
        )
        .route(
            "/answerCallbackQuery",
            post(async move || {
                ack.notify_one();
                Json(json!({"ok":true,"result":true}))
            }),
        );
    let url = serve(provider).await?;
    let temp = tempfile::tempdir()?;
    let app = fixture(temp.path(), &url)?;
    let hook = format!(
        "{}/webhooks/whatsapp",
        serve(whatsapp::router(app.clone())).await?
    );
    let token = app
        .db
        .lock()
        .await
        .admin("issue", &json!({"name":"Demo"}))?;
    let request = json!({"id":1,"jsonrpc":"2.0","method":"tools/call","params":{"name":"git_status","arguments":{}}});
    let agent = app
        .db
        .lock()
        .await
        .authenticate(token["token"].as_str().unwrap())?;
    let response = mcp::rpc(&app, token["token"].as_str().unwrap(), &agent, request)
        .await
        .unwrap();
    let id = &response["result"]["structuredContent"]["id"];
    for i in 0..2 {
        tokio::spawn(deliver(app.clone(), i));
    }
    tokio::spawn(telegram::poll(app.clone()));
    let mut telegram = Value::Null;
    let mut whatsapp = Value::Null;
    for _ in 0..2 {
        let body = timeout(Duration::from_secs(3), cards.recv())
            .await?
            .unwrap();
        assert!(!body.to_string().contains(id.as_str().unwrap()));
        if body["chat_id"] == 42 {
            telegram = body;
        } else {
            whatsapp = body;
        }
    }
    timeout(Duration::from_secs(3), async {
        loop {
            if app
                .db
                .lock()
                .await
                .0
                .query_row(
                    "SELECT count(*) FROM deliveries WHERE state='sent'",
                    [],
                    |r| r.get::<_, u32>(0),
                )
                .unwrap()
                == 2
            {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await?;
    let telegram_button = telegram["reply_markup"]["inline_keyboard"][0][0]["callback_data"]
        .as_str()
        .unwrap();
    let wa_button = &whatsapp["interactive"]["action"]["buttons"][1]["reply"]["id"];
    assert!(wa_button.as_str().unwrap().starts_with("reject:"));
    assert!(telegram_button.starts_with("approve:"));
    let client = &app.channels.client;
    let challenge = client
        .get(format!(
            "{hook}?hub.mode=subscribe&hub.verify_token=local&hub.challenge=123"
        ))
        .send()
        .await?;
    assert_eq!(challenge.text().await?, "123");
    for sender in ["55", "42"] {
        let body=json!({"object":"whatsapp_business_account","entry":[{"changes":[{"field":"messages",
            "value":{"metadata":{"phone_number_id":"99"},"messages":[{"from":sender,"type":"interactive","context":{"id":"wa1"},
            "interactive":{"type":"button_reply","button_reply":{"id":wa_button}}}]}
        }]}]}).to_string();
        assert_eq!(
            client.post(&hook).body(body.clone()).send().await?.status(),
            StatusCode::FORBIDDEN
        );
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"local-test-only");
        let sig = format!(
            "sha256={}",
            hex::encode(hmac::sign(&key, body.as_bytes()).as_ref())
        );
        let signed = client
            .post(&hook)
            .header("x-hub-signature-256", sig)
            .body(body);
        if sender == "42" {
            click.send(telegram_button.into()).await?;
        }
        assert_eq!(
            signed.try_clone().unwrap().send().await?.status(),
            StatusCode::OK
        );
        if sender == "55" {
            assert_eq!(
                app.db.lock().await.dashboard()?["approvals"][0]["state"],
                "pending"
            );
        } else {
            signed.send().await?.error_for_status()?;
        }
    }
    timeout(Duration::from_secs(3), answered.notified()).await?;
    let mut db = app.db.lock().await;
    assert!(db.admin("approve", &json!({"id":id})).is_err());
    let dashboard = db.dashboard()?;
    let decisions = dashboard["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["operation"] == format!("decision {}", id.as_str().unwrap()))
        .count();
    assert_eq!(decisions, 1);
    Ok(())
}

#[tokio::test]
async fn private_chat_filters_and_deduplicates_messages() -> Result<()> {
    let (tx, mut sent) = mpsc::channel(8);
    let telegram = tx.clone();
    let now = crate::store::now();
    let first = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let provider=Router::new()
        .route("/api/chat",post(|Json(body):Json<Value>|async move{
            assert!(body.get("tools").is_none());
            assert_eq!(body["messages"].as_array().unwrap().last().unwrap()["content"],"hello");
            Json(json!({"message":{"content":"Hi from the fixture"}}))
        }))
        .route("/messages",post(move|Json(body):Json<Value>|async move{
            tx.send(body["text"]["body"].clone()).await.unwrap();
            Json(json!({}))
        }))
        .route("/sendMessage",post(move|Json(body):Json<Value>|async move{
            telegram.send(body["text"].clone()).await.unwrap();
            Json(json!({"ok":true,"result":{"message_id":4}}))
        }))
        .route("/getUpdates",post(move || {
            let first=first.clone();
            async move{
                if !first.swap(false,std::sync::atomic::Ordering::SeqCst){sleep(Duration::from_secs(10)).await;}
                let update=|user,mid,time|json!({"update_id":mid,"message":{"date":time,"message_id":mid,"text":"/ask hello","from":{"id":user,"is_bot":false},"chat":{"id":user,"type":"private"}}});
                Json(json!({"ok":true,"result":[update(33,1,now),update(42,2,now-300),update(42,3,now),update(42,3,now)]}))
            }
        }));
    let url = serve(provider).await?;
    let temp = tempfile::tempdir()?;
    let mut app = fixture(temp.path(), &url)?;
    Arc::get_mut(&mut app).unwrap().ai.use_fixture(&url);
    tokio::spawn(telegram::poll(app.clone()));
    assert_eq!(
        timeout(Duration::from_secs(3), sent.recv()).await?.unwrap(),
        "Hi from the fixture"
    );
    let hook = format!(
        "{}/webhooks/whatsapp",
        serve(whatsapp::router(app.clone())).await?
    );
    for (sender, id) in [("36", "wrong"), ("42", "ok"), ("42", "ok")] {
        let body=json!({"object":"whatsapp_business_account","entry":[{"changes":[{"field":"messages",
           "value":{"metadata":{"phone_number_id":"99"},"messages":[{"from":sender,"type":"text","id":id,"timestamp":now.to_string(),"text":{"body":"/ask hello"}}]}
        }]}]}).to_string();
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"local-test-only");
        let sig = format!(
            "sha256={}",
            hex::encode(hmac::sign(&key, body.as_bytes()).as_ref())
        );
        app.channels
            .client
            .post(&hook)
            .header("x-hub-signature-256", sig)
            .body(body)
            .send()
            .await?
            .error_for_status()?;
    }
    assert_eq!(
        timeout(Duration::from_secs(3), sent.recv()).await?.unwrap(),
        "Hi from the fixture"
    );
    assert!(
        timeout(Duration::from_millis(150), sent.recv())
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
#[cfg(unix)]
async fn job_chat_requires_a_scoped_grant_and_never_echoes_output() -> Result<()> {
    let (tx, mut sent) = mpsc::channel(4);
    let provider = Router::new().route(
        "/sendMessage",
        post(move |Json(body): Json<Value>| async move {
            tx.send(body["text"].clone()).await.unwrap();
            Json(json!({"ok":true,"result":{}}))
        }),
    );
    let url = serve(provider).await?;
    let temp = tempfile::tempdir()?;
    let mut app = fixture(temp.path(), &url)?;
    let gateway = Arc::get_mut(&mut app).unwrap();
    let db = gateway.db.get_mut();
    let now = crate::store::now();
    std::fs::write(
        temp.path().join("jobs.toml"),
        r#"
[check]
tool="run_task"
program="/bin/echo"
args=["private job output"]
seconds=5
"#,
    )?;
    gateway.jobs = crate::harness::load(temp.path())?;
    gateway.tools = mcp::tools(&gateway.jobs);
    let mut policy = db.policy()?;
    policy
        .rules
        .insert("run_task".into(), crate::policy::Rule::Ask);
    db.admin("policy", &serde_json::to_value(policy)?)?;
    let grant = crate::access::issue(
        db,
        &json!({"name":"Remote","readonly":false,"scope":{"jobs":["check"],"tools":[]}}),
        &gateway.jobs,
    )?;
    gateway.channels.job_token = Some(grant["token"].as_str().unwrap().into());
    chat::receive(&app, "telegram", "1", now, "/run check");
    let msg = timeout(Duration::from_secs(3), sent.recv()).await?.unwrap();
    let id = msg
        .as_str()
        .unwrap()
        .strip_prefix("Review locally, then send /resume ")
        .unwrap();
    app.db.lock().await.decide(id, true, "Owner")?;
    chat::receive(&app, "telegram", "2", now, &format!("/resume {id}"));
    assert_eq!(
        timeout(Duration::from_secs(3), sent.recv()).await?.unwrap(),
        "Job completed."
    );
    chat::receive(&app, "telegram", "3", now, &format!("/resume {id}"));
    assert_eq!(
        timeout(Duration::from_secs(3), sent.recv()).await?.unwrap(),
        "Check the request in the console."
    );
    Ok(())
}

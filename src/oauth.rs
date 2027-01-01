//! Resource server for a pre-registered OAuth client. Code exchange, PKCE,
//! consent and token revocation belong to the configured authorization server.
use crate::{App, remote, secret, store::now};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::env;
use url::Url;

pub const SETTINGS: [&str; 8] = [
    "AMCP_OAUTH_HOST",
    "AMCP_OAUTH_ISSUER",
    "AMCP_OAUTH_INTROSPECTION",
    "AMCP_OAUTH_USER",
    "AMCP_OAUTH_PASSWORD",
    "AMCP_OAUTH_SUBJECT",
    "AMCP_OAUTH_CLIENT_ID",
    "AMCP_OAUTH_AGENT_TOKEN",
];

#[derive(Clone)]
pub struct Resource {
    host: String,
    issuer: String,
    introspect: String,
    user: String,
    password: String,
    subject: String,
    client_id: String,
    agent: String,
    client: reqwest::Client,
}

fn setting(key: &str) -> Result<String> {
    env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("Set {key}"))
}

pub fn endpoint(value: &str) -> Result<Url> {
    let url = Url::parse(value)?;
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.query().is_none()
            && (url.scheme() == "https"
                || (url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))),
        "Require HTTPS or loopback without credentials, query or fragment"
    );
    Ok(url)
}

impl Resource {
    pub fn load() -> Result<Option<Self>> {
        if env::var_os("AMCP_OAUTH_HOST").is_none() {
            return Ok(None);
        }
        let host = setting("AMCP_OAUTH_HOST")?;
        ensure!(
            endpoint(&format!("https://{host}/"))?.host_str() == Some(host.as_str()),
            "Use a DNS name for AMCP_OAUTH_HOST"
        );
        let issuer = setting("AMCP_OAUTH_ISSUER")?;
        let introspect = setting("AMCP_OAUTH_INTROSPECTION")?;
        ensure!(
            endpoint(&issuer)?.origin() == endpoint(&introspect)?.origin(),
            "Issuer and introspection must have the same origin"
        );
        Ok(Some(Self {
            host,
            issuer,
            introspect,
            client: remote::client()?,
            user: setting("AMCP_OAUTH_USER")?,
            password: setting("AMCP_OAUTH_PASSWORD")?,
            subject: setting("AMCP_OAUTH_SUBJECT")?,
            client_id: setting("AMCP_OAUTH_CLIENT_ID")?,
            agent: setting("AMCP_OAUTH_AGENT_TOKEN")?,
        }))
    }
    pub fn matches(&self, host: &str) -> bool {
        self.host == host
    }
    pub fn status(&self) -> Value {
        json!({
            "configured": true,
            "host": &self.host,
            "issuer": &self.issuer,
            "subject": &self.subject,
            "client_id": &self.client_id,
        })
    }
    pub fn challenge(&self, path: &str) -> String {
        let metadata_path = if path == "/mcp" {
            "/.well-known/oauth-protected-resource/mcp".to_owned()
        } else {
            format!("/.well-known/oauth-protected-resource{path}")
        };
        format!(
            "Bearer resource_metadata=\"https://{}{}\", scope=\"mcp\"",
            self.host, metadata_path
        )
    }
    pub fn metadata(&self, path: &str) -> Value {
        json!({"resource":format!("https://{}{}", self.host, path),"authorization_servers":[self.issuer],"scopes_supported":["mcp"],"bearer_methods_supported":["header"]})
    }
    pub async fn authenticate(&self, token: &str) -> Result<&str> {
        // Never forward a local agent or owner credential to the issuer.
        ensure!(
            !token.is_empty()
                && token.len() <= 4096
                && !(token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
        );
        let mut response = self
            .client
            .post(&self.introspect)
            .basic_auth(&self.user, Some(&self.password))
            .form(&[("token", token), ("token_type_hint", "access_token")])
            .send()
            .await?;
        let data = remote::read_json(&mut response).await?;
        let base = format!("https://{}/mcp", self.host);
        let audience_match = |value: &Value| {
            let matches_one = |text: &str| {
                if text == base {
                    return true;
                }
                text.strip_prefix(&base).is_some_and(|suffix| {
                    crate::mcp::path_agent(&format!("/mcp{suffix}")).is_some()
                })
            };
            match value {
                Value::String(text) => matches_one(text),
                Value::Array(items) => items
                    .iter()
                    .any(|item| item.as_str().is_some_and(matches_one)),
                _ => false,
            }
        };
        let current = now();
        ensure!(
            data["active"] == true
                && data["iss"] == self.issuer
                && data["sub"] == self.subject
                && data["client_id"] == self.client_id
                && data["token_type"]
                    .as_str()
                    .is_some_and(|t| t.eq_ignore_ascii_case("bearer"))
                && audience_match(&data["aud"])
                && data["scope"]
                    .as_str()
                    .is_some_and(|s| s.split_ascii_whitespace().any(|part| part == "mcp"))
                && data["exp"].as_i64().is_some_and(|t| t > current)
                && data
                    .get("nbf")
                    .is_none_or(|n| n.as_i64().is_some_and(|t| t <= current))
        );
        Ok(&self.agent)
    }
}

fn text<'a>(object: &'a serde_json::Map<String, Value>, key: &str, label: &str) -> Result<&'a str> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .with_context(|| format!("Enter {label}"))
}

pub async fn configure(app: &App, args: &Value) -> Result<Value> {
    let object = args
        .as_object()
        .context("Expected OAuth configuration settings")?;
    ensure!(
        object.keys().all(|key| matches!(
            key.as_str(),
            "host"
                | "issuer"
                | "introspection"
                | "user"
                | "password"
                | "subject"
                | "client_id"
                | "agent_token"
                | "clear"
        )),
        "Unknown OAuth setting"
    );
    let clear = match object.get("clear") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => bail!("Expected clear to be true or false"),
    };
    if clear {
        ensure!(object.len() == 1, "Use clear on its own");
        secret::remove_many(&app.home, &SETTINGS[..])?;
        *app.oauth.write().unwrap_or_else(|e| e.into_inner()) = None;
        app.db
            .lock()
            .await
            .audit("Owner", "oauth_config", "cleared")?;
        return Ok(json!({
            "saved": true,
            "cleared": true,
            "restart_required": false,
            "oauth": {"configured": false},
        }));
    }

    let host = crate::access::parse_host_name(text(object, "host", "the public hostname")?)?;
    let hosts = app.db.lock().await.hosts(&app.config)?;
    ensure!(
        hosts.iter().any(|saved| saved == &host),
        "Register the public hostname in Connections first"
    );
    let issuer = text(object, "issuer", "the OAuth issuer URL")?.to_owned();
    let introspection = text(object, "introspection", "the OAuth introspection URL")?.to_owned();
    ensure!(
        endpoint(&issuer)?.origin() == endpoint(&introspection)?.origin(),
        "Issuer and introspection must have the same origin"
    );
    let user = text(object, "user", "the OAuth introspection user")?.to_owned();
    let password = object
        .get("password")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .context("Enter the OAuth client secret")?
        .to_owned();
    let subject = text(object, "subject", "the OAuth subject")?.to_owned();
    let client_id = text(object, "client_id", "the OAuth client ID")?.to_owned();
    let agent = text(object, "agent_token", "the local agent token")?.to_owned();
    for (label, value) in [
        ("OAuth issuer URL", issuer.as_str()),
        ("OAuth introspection URL", introspection.as_str()),
        ("OAuth user", user.as_str()),
        ("OAuth subject", subject.as_str()),
        ("OAuth client ID", client_id.as_str()),
        ("OAuth client secret", password.as_str()),
        ("local agent token", agent.as_str()),
    ] {
        ensure!(value.len() <= 4096, "{label} is too long");
    }
    app.db.lock().await.authenticate(&agent)?;
    let resource = Resource {
        host: host.clone(),
        issuer: issuer.clone(),
        introspect: introspection.clone(),
        user: user.clone(),
        password: password.clone(),
        subject: subject.clone(),
        client_id: client_id.clone(),
        agent: agent.clone(),
        client: remote::client()?,
    };
    secret::set_many(
        &app.home,
        &[
            ("AMCP_OAUTH_HOST".to_owned(), host.clone()),
            ("AMCP_OAUTH_ISSUER".to_owned(), issuer),
            ("AMCP_OAUTH_INTROSPECTION".to_owned(), introspection),
            ("AMCP_OAUTH_USER".to_owned(), user),
            ("AMCP_OAUTH_PASSWORD".to_owned(), password),
            ("AMCP_OAUTH_SUBJECT".to_owned(), subject),
            ("AMCP_OAUTH_CLIENT_ID".to_owned(), client_id),
            ("AMCP_OAUTH_AGENT_TOKEN".to_owned(), agent),
        ],
    )?;
    *app.oauth.write().unwrap_or_else(|e| e.into_inner()) = Some(resource.clone());
    app.db
        .lock()
        .await
        .audit("Owner", "oauth_config", "saved")?;
    Ok(json!({
        "saved": true,
        "cleared": false,
        "restart_required": false,
        "oauth": resource.status(),
    }))
}

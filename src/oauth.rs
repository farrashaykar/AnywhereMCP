//! Resource server for a pre-registered OAuth client. Code exchange, PKCE,
//! consent and token revocation belong to the configured authorization server.
use crate::{remote, store::now};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::env;
use url::Url;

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
    pub fn challenge(&self) -> String {
        format!(
            "Bearer resource_metadata=\"https://{}/.well-known/oauth-protected-resource/mcp\", scope=\"mcp\"",
            self.host
        )
    }
    pub fn metadata(&self) -> Value {
        json!({"resource":format!("https://{}/mcp",self.host),"authorization_servers":[self.issuer],"scopes_supported":["mcp"],"bearer_methods_supported":["header"]})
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
        let audience = format!("https://{}/mcp", self.host);
        let current = now();
        ensure!(
            data["active"] == true
                && data["iss"] == self.issuer
                && data["sub"] == self.subject
                && data["client_id"] == self.client_id
                && data["token_type"]
                    .as_str()
                    .is_some_and(|t| t.eq_ignore_ascii_case("bearer"))
                && (data["aud"] == audience
                    || data["aud"]
                        .as_array()
                        .is_some_and(|v| v.iter().any(|a| a == &audience)))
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

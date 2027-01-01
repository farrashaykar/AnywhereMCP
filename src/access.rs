//! Optional grants narrow what a token can do. They never override policy.
use crate::{
    Config,
    harness::Jobs,
    policy::{Policy, Rule},
    store::Store,
};
use anyhow::{Context, Result, ensure};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::{Host, Url};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub tools: Vec<String>,
    pub jobs: Vec<String>,
}

impl Scope {
    pub fn permits(&self, tool: &str, args: &Value) -> bool {
        match tool {
            "approval_status" | "approval_resume" => true,
            "run_task" | "browser_snapshot" | "connector_call" => args["name"]
                .as_str()
                .is_some_and(|name| self.jobs.iter().any(|n| n == name)),
            _ => self.tools.iter().any(|name| name == tool),
        }
    }

    pub fn advertised(&self, tools: &[Value]) -> Vec<Value> {
        tools
            .iter()
            .filter_map(|spec| {
                let mut tool = spec.clone();
                if let Some(names) = tool
                    .pointer_mut("/inputSchema/properties/name/enum")
                    .and_then(Value::as_array_mut)
                {
                    names.retain(|name| self.jobs.iter().any(|id| id == name));
                    if names.is_empty() {
                        return None;
                    }
                } else if !self.permits(tool["name"].as_str()?, &Value::Null) {
                    return None;
                }
                Some(tool)
            })
            .collect()
    }
}

fn normalize_scope(scope: &Value, jobs: &Jobs) -> Result<Scope> {
    let mut scope: Scope = serde_json::from_value(scope.clone())?;
    let policy = Policy::default();
    ensure!(
        !scope.tools.is_empty() || !scope.jobs.is_empty(),
        "Select at least one tool or job"
    );
    ensure!(
        scope.tools.iter().all(|t| policy.rules.contains_key(t)
            && !matches!(
                t.as_str(),
                "run_task" | "browser_snapshot" | "connector_call"
            )),
        "Choose individual jobs by name"
    );
    ensure!(
        scope
            .jobs
            .iter()
            .all(|id| jobs.get(id).is_some_and(|job| !job.workflow_only)),
        "Unknown job"
    );
    scope.tools.sort();
    scope.tools.dedup();
    scope.jobs.sort();
    scope.jobs.dedup();
    Ok(scope)
}

pub fn issue(db: &mut Store, args: &Value, jobs: &Jobs) -> Result<Value> {
    let Some(scope) = args.get("scope").filter(|s| !s.is_null()) else {
        return db.admin("issue", args);
    };
    let mut args = args.clone();
    args["scope"] = json!(normalize_scope(scope, jobs)?);
    db.admin("issue", &args)
}

pub fn update(db: &mut Store, args: &Value, jobs: &Jobs) -> Result<Value> {
    let object = args.as_object().context("Expected connection settings")?;
    ensure!(
        object.get("id").is_some_and(Value::is_i64),
        "Choose a connection"
    );
    ensure!(
        object.keys().all(|key| matches!(
            key.as_str(),
            "id" | "name" | "readonly" | "no_lease" | "minutes" | "scope"
        )),
        "Unknown connection setting"
    );
    let mut args = args.clone();
    if let Some(scope) = args.get("scope").filter(|value| !value.is_null()) {
        args["scope"] = json!(normalize_scope(scope, jobs)?);
    }
    db.admin("connection_update", &args)
}

pub fn test(db: &Store, args: &Value) -> Result<Value> {
    let token = args["token"]
        .as_str()
        .context("Provide a connection token")?;
    let agent = match db.authenticate(token) {
        Ok(agent) => agent,
        Err(error) => {
            let _ = db.audit("Unknown", "connection_test", "unauthorized");
            return Err(error);
        }
    };
    let policy = db.policy()?;
    ensure!(
        !policy.paused,
        "Access is paused. Resume access before testing."
    );
    let scope = db.scope(agent.id)?;
    let probe = json!({"path": ""});
    let tool = [
        "list_files",
        "read_file",
        "git_status",
        "git_diff",
        "memory_search",
        "handoff_read",
    ]
    .into_iter()
    .find(|tool| {
        scope
            .as_ref()
            .is_none_or(|saved| saved.permits(tool, &probe))
            && policy.resolve(tool, agent.readonly) != Rule::Deny
    });
    let Some(tool) = tool else {
        let _ = db.audit("Owner", "connection_test", "blocked");
        return Ok(json!({
            "ok": false,
            "id": agent.id,
            "name": agent.name,
            "message": "Token is valid, but no read tool is allowed by this connection's scope and rules."
        }));
    };
    let rule = policy.resolve(tool, agent.readonly);
    let outcome = match rule {
        Rule::Allow => "allow",
        Rule::Ask => "ask",
        Rule::Deny => unreachable!(),
    };
    let message = match rule {
        Rule::Allow => format!("Token is valid. {tool} is allowed for this connection."),
        Rule::Ask => {
            format!("Token is valid. {tool} will ask for approval when your client calls it.")
        }
        Rule::Deny => unreachable!(),
    };
    db.audit("Owner", "connection_test", "ok")?;
    Ok(json!({
        "ok": true,
        "id": agent.id,
        "name": agent.name,
        "tool": tool,
        "rule": outcome,
        "message": message
    }))
}

impl Store {
    pub fn scope(&self, agent: i64) -> Result<Option<Scope>> {
        let raw: Option<String> = self
            .0
            .query_row("SELECT grants FROM scopes WHERE agent=?", [agent], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw.map(|v| serde_json::from_str(&v)).transpose()?)
    }

    pub fn public_host(&self, config: &Config) -> Result<Option<String>> {
        let saved: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM settings WHERE key='public_host'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(saved
            .or_else(|| config.public_host.clone())
            .filter(|s| !s.is_empty()))
    }

    pub fn hosts(&self, config: &Config) -> Result<Vec<String>> {
        let raw: Option<String> = self
            .0
            .query_row("SELECT value FROM settings WHERE key='hosts'", [], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(text) = raw {
            return Ok(serde_json::from_str(&text)?);
        }
        Ok(self.public_host(config)?.into_iter().collect())
    }

    pub fn tunnel(&self, config: &Config, args: Value) -> Result<Value> {
        let address = args["url"].as_str().context("Provide an HTTPS URL")?.trim();
        let mut hosts = self.hosts(config)?;
        match args["mode"].as_str().unwrap_or("replace") {
            "replace" => {
                hosts.clear();
                if !address.is_empty() {
                    hosts.push(parse_host(address)?);
                }
            }
            "add" => {
                let host = parse_host(address)?;
                ensure!(!hosts.contains(&host), "Hostname already registered");
                ensure!(
                    hosts.len() < self.limits()?.tunnels,
                    "Raise the tunnel limit in Policies first"
                );
                hosts.push(host);
            }
            "remove" => {
                let host = parse_host(address)?;
                ensure!(hosts.contains(&host), "Unknown hostname");
                hosts.retain(|h| h != &host);
            }
            _ => anyhow::bail!("Unknown tunnel operation"),
        }
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES('hosts',?)",
            [serde_json::to_string(&hosts)?],
        )?;
        self.audit(
            "Owner",
            "tunnel",
            if hosts.is_empty() {
                "disabled"
            } else {
                "configured"
            },
        )?;
        tx.commit()?;
        Ok(json!({"hosts":hosts}))
    }
}

pub(crate) fn parse_host_name(host: &str) -> Result<String> {
    let error = "Use a public DNS hostname such as tunnel.example.org";
    let host = host.trim().to_ascii_lowercase();
    ensure!(
        host.contains('.')
            && host.len() <= 253
            && !host.ends_with(".localhost")
            && host
                .rsplit('.')
                .next()
                .is_some_and(|label| label.bytes().any(|byte| byte.is_ascii_alphabetic()))
            && host.split('.').all(|s| !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')),
        error
    );
    Ok(host)
}

fn parse_host(address: &str) -> Result<String> {
    let url = Url::parse(address).context("Enter a full HTTPS URL")?;
    let error = "Use https://host.example/mcp without a port, credentials, query or fragment";
    ensure!(
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && matches!(url.path(), "/" | "/mcp"),
        error
    );
    let Some(Host::Domain(host)) = url.host() else {
        anyhow::bail!(error)
    };
    parse_host_name(host).map_err(|_| anyhow::anyhow!(error))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tunnel_rejects_non_public_shapes() {
        for invalid in [
            "http://demo.example",
            "https://localhost",
            "https://127.0.0.1",
            "https://demo.example:8932",
            "https://x:pass@demo.example",
            "https://demo.example/api/state",
            "https://demo.example/mcp?token=bad",
        ] {
            assert!(parse_host(invalid).is_err(), "{invalid}");
        }
        assert_eq!(
            parse_host("https://Demo.Example/mcp").unwrap(),
            "demo.example"
        );
    }
}

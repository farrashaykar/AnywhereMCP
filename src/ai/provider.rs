use super::{Model, Provider, Task};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use std::{env, time::Duration};
use url::{Host, Url};

pub struct Endpoint {
    pub base: String,
    pub remote: bool,
    key: Option<String>,
    ollama: bool,
}

impl Endpoint {
    fn new(base: String, key: Option<String>, ollama: bool) -> Result<Self> {
        let url = Url::parse(&base).context("Invalid model server URL")?;
        let local = match url.host() {
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            Some(Host::Domain("localhost")) => true,
            _ => false,
        };
        ensure!(
            url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && url.host().is_some()
                && (url.scheme() == "https" || (local && url.scheme() == "http")),
            "Model server needs HTTPS or loopback HTTP, without credentials, query or fragment"
        );
        Ok(Self {
            base: url.to_string().trim_end_matches('/').to_owned(),
            remote: !local,
            key,
            ollama,
        })
    }

    fn compatible(task: &str) -> Result<Self> {
        let base = env::var(format!("AMCP_{task}_BASE_URL"))
            .unwrap_or_else(|_| "http://127.0.0.1:1234/v1".into());
        let key = env::var(format!("AMCP_{task}_API_KEY"))
            .ok()
            .filter(|s| !s.is_empty());
        Self::new(base, key, false)
    }

    fn request(&self, client: &Client, path: &str, body: Option<Value>) -> RequestBuilder {
        let url = format!("{}/{path}", self.base);
        let request = match body {
            Some(data) => client.post(url).json(&data),
            None => client.get(url),
        };
        match &self.key {
            Some(key) => request.bearer_auth(key),
            None => request,
        }
    }
}

pub struct Providers {
    client: Client,
    pub(super) ollama: Endpoint,
    embed: Endpoint,
    chat: Endpoint,
    permits: tokio::sync::Semaphore,
}

impl Providers {
    pub fn load() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(90))
                .build()?,
            ollama: Endpoint::new(
                env::var("AMCP_OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".into()),
                None,
                true,
            )?,
            chat: Endpoint::compatible("CHAT")?,
            embed: Endpoint::compatible("EMBED")?,
            permits: tokio::sync::Semaphore::new(2),
        })
    }

    pub fn endpoint(&self, task: Task, provider: Provider) -> &Endpoint {
        match (provider, task) {
            (Provider::Ollama, _) => &self.ollama,
            (_, Task::Chat) => &self.chat,
            (_, Task::Embedding) => &self.embed,
        }
    }

    pub fn checked(&self, task: Task, model: &Model) -> Result<&Endpoint> {
        let ep = self.endpoint(task, model.provider);
        ensure!(
            model.endpoint == ep.base,
            "Model endpoint changed. Review and save the model again"
        );
        ensure!(
            !model.name.trim().is_empty()
                && model.name.len() <= 180
                && !model.name.chars().any(char::is_control),
            "Invalid model name"
        );
        ensure!(
            !ep.remote || model.allow_remote,
            "Confirm sending data to this remote server"
        );
        Ok(ep)
    }

    async fn send(&self, request: RequestBuilder) -> Result<Value> {
        let _permit = self
            .permits
            .try_acquire()
            .context("Model server busy. Retry shortly")?;
        let mut response = request.send().await.map_err(|_| {
            anyhow::anyhow!("Cannot reach the model server. Check the address and timeout")
        })?;
        if !response.status().is_success() {
            bail!(
                "Model server returned HTTP {}. Check the model name, credentials and context limit",
                response.status().as_u16()
            );
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .context("Incomplete model response")?
        {
            ensure!(
                body.len() + chunk.len() <= 4 * 1024 * 1024,
                "Model response too large"
            );
            body.extend_from_slice(&chunk)
        }
        serde_json::from_slice(&body).context("Expected JSON from the model server")
    }

    pub async fn list(&self, task: Task, provider: Provider) -> Result<Value> {
        let ep = self.endpoint(task, provider);
        let (path, field, key) = if ep.ollama {
            ("api/tags", "models", "name")
        } else {
            ("models", "data", "id")
        };
        let reply = self.send(ep.request(&self.client, path, None)).await?;
        let mut names = reply[field]
            .as_array()
            .context("No model list returned")?
            .iter()
            .filter_map(|item| item[key].as_str())
            .filter(|s| s.len() <= 180)
            .take(512)
            .collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        Ok(json!({"names":names}))
    }

    pub async fn embed(&self, model: &Model, input: &str) -> Result<Vec<f32>> {
        let ep = self.checked(Task::Embedding, model)?;
        let path = if ep.ollama { "api/embed" } else { "embeddings" };
        let req = ep.request(
            &self.client,
            path,
            Some(json!({"model":model.name,"input":input})),
        );
        let mut response = self.send(req).await?;
        let vector = if ep.ollama {
            response["embeddings"][0].take()
        } else {
            response["data"][0]["embedding"].take()
        };
        normalize(serde_json::from_value(vector).context("Invalid embedding vector")?)
    }

    pub async fn chat(
        &self,
        model: &Model,
        messages: Vec<Value>,
        tools: &[Value],
    ) -> Result<Value> {
        let ep = self.checked(Task::Chat, model)?;
        let mut body = json!({"model":model.name,"stream":false,"messages":messages});
        if !tools.is_empty() {
            body["tools"] = json!(tools);
        }
        let path = if ep.ollama {
            body["options"] = json!({"num_predict":1024});
            "api/chat"
        } else {
            body["max_tokens"] = json!(1024);
            "chat/completions"
        };
        let mut reply = self
            .send(ep.request(&self.client, path, Some(body)))
            .await?;
        let message = if ep.ollama {
            reply["message"].take()
        } else {
            reply["choices"][0]["message"].take()
        };
        ensure!(message.is_object(), "Model returned no message");
        Ok(message)
    }
}

fn normalize(mut vector: Vec<f32>) -> Result<Vec<f32>> {
    ensure!(
        (1..=8192).contains(&vector.len()),
        "Unsupported vector dimensions"
    );
    let norm = vector
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        .sqrt();
    ensure!(norm.is_finite() && norm > 0.0, "Invalid vector magnitude");
    for v in &mut vector {
        *v = (f64::from(*v) / norm) as f32;
    }
    Ok(vector)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_destination() {
        for bad in [
            "http://example.org",
            "http://127.0.0.1@host.invalid",
            "https://user:pass@example.org",
            "https://example.org/?key=secret",
            "file:///tmp/file",
        ] {
            assert!(Endpoint::new(bad.into(), None, false).is_err());
        }
        assert!(
            !Endpoint::new("http://[::1]:1234/v1".into(), None, false)
                .unwrap()
                .remote
        );
        assert!(
            Endpoint::new("https://example.org/v1".into(), None, false)
                .unwrap()
                .remote
        );
    }
    #[test]
    fn unit_vectors_only() {
        assert_eq!(normalize(vec![3., 4.]).unwrap(), vec![0.6, 0.8]);
        for bad in [vec![], vec![0.], vec![f32::NAN], vec![1.; 8193]] {
            assert!(normalize(bad).is_err());
        }
    }
}
